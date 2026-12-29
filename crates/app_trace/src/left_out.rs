//! What he has said must not be looked at: the parts of a mask, as they lie on the film in each of its frames. The mask may
//! move by itself, or hang on another trace.

use crate::gray::{Film, Gray};
use app_geom::Mat3;
use app_paint::{drawing_in_mask, is_ever_painted};
use app_path::{Combine, vector_picture};
use app_project::content::BrushStroke;
use app_project::{
    Eval, Expressions, Family, Item, Layer, LayerId, LayerKind, Mask, MaskId, MediaItem, Moment, Project, Thing, Value,
};
use app_render::{CoverAsk, MediaPictures};
use app_time::Frame;
use kurbo::{BezPath, PathEl};
use std::sync::Arc;

/// The longest side of what is drawn here. It only has to be about right.
const LONGEST: f64 = 640.0;
/// So much is looked at around a frame of the film when the comp has another rate.
const MIDDLE: f64 = 0.5;

pub struct LeftOut {
    pub project: Arc<Project>,
    pub code: Option<Arc<dyn Expressions + Send + Sync>>,
    pub mask: MaskId,
    /// The film that is followed, as a layer.
    pub film: LayerId,
    /// Where cutouts come from. They are waited for.
    pub covers: Arc<dyn MediaPictures>,
}

impl LeftOut {
    /// In a frame of the film. `None` = nothing is left out there.
    pub fn at(&self, frame: i64) -> Option<Film> {
        let eval = Eval::new(&self.project);
        let eval = match &self.code {
            Some(code) => eval.with_expressions(code.as_ref()),
            None => eval,
        };
        let film = Thing::Layer(self.film);
        let (comp, layer) = (self.project.comp_of(film)?, self.project.layer(self.film)?);
        let mask = self.project.mask(self.mask)?;
        let media = media_of(&self.project, layer)?;
        let fps = media.facts.fps?.per_second();
        let shown = layer.frame_showing((frame as f64 + MIDDLE) / fps, comp.fps);
        let last = (layer.span.end.0 - 1).max(layer.span.start.0) as f64;
        let moment = Moment { comp: comp.id, frame: shown.clamp(layer.span.start.0 as f64, last) };
        let to_film = eval.layer_matrix(layer.id, moment).inverse()?;
        let size = media.facts.size.map(f64::from);
        let scale = (LONGEST / size[0].max(size[1])).min(1.0);
        let small = size.map(|n| (n * scale).ceil().max(1.0) as usize);
        let from_comp = Mat3::scaled([scale; 2]).after(&to_film);
        let mut sheet = Sheet { size: small, covers: vec![false; small[0] * small[1]] };
        self.draw(&eval, mask, moment, &from_comp, &mut sheet)?;
        let gray = Gray { size: small, data: sheet.covers.into_iter().map(|c| f32::from(u8::from(c))).collect() };
        Some(Film::new(gray, size))
    }

    /// `None` = there is nothing in it.
    fn draw(&self, eval: &Eval<'_>, mask: &Mask, moment: Moment, from_comp: &Mat3, sheet: &mut Sheet) -> Option<()> {
        let place = from_comp.after(&eval.mask_matrix(mask, moment));
        let outlines = vector_picture(eval, Thing::Mask(mask.id), moment, 0.5);
        let mut is_first = true;
        for item in mask.items.of(Family::Shape).iter().filter(|i| i.enabled) {
            let values = eval.values(Thing::Item(item.id), moment);
            let how = Combine::from_code(&values.choice("combine"));
            let mut is_whole = false;
            let mut own = Sheet { size: sheet.size, covers: vec![false; sheet.covers.len()] };
            match item.kind.as_str() {
                "outline" => {
                    let Some(shape) = outlines.shapes.iter().find(|s| s.shape.item == item.id) else { continue };
                    if !shape.shape.path.contours.iter().any(|c| c.closed && c.points.len() > 1) {
                        continue;
                    }
                    shape.copies.iter().for_each(|copy| own.fill(&(copy.place * &*shape.outline), &place));
                }
                "strokes" => {
                    let Some(prop) = item.params.get("drawing").filter(|p| is_ever_painted(p)) else { continue };
                    let ([x, y], [across, down]) = (values.pair("position"), values.pair("scale"));
                    let place = place
                        .after(&Mat3::moved([x, y]))
                        .after(&Mat3::rotated(values.number("rotation")))
                        .after(&Mat3::scaled([across / 100.0, down / 100.0]));
                    // The eraser reaches what lies below too.
                    if matches!(how, Combine::Own | Combine::Add) {
                        own.covers.clone_from(&sheet.covers);
                        is_whole = true;
                    }
                    let drawing = drawing_in_mask(prop, Frame(moment.frame.floor() as i64)).unwrap_or_default();
                    drawing.strokes.iter().for_each(|stroke| own.stroke(stroke, &place));
                }
                "cutout" => self.cut_out(eval, item, moment, from_comp, &mut own),
                _ => continue,
            }
            if values.share("opacity") < 0.5 {
                continue;
            }
            // One that takes away has something to take from.
            if std::mem::take(&mut is_first) && matches!(how, Combine::Subtract | Combine::Intersect) {
                sheet.covers.fill(true);
            }
            for (to, own) in sheet.covers.iter_mut().zip(own.covers) {
                *to = match how {
                    _ if is_whole => own,
                    Combine::Own | Combine::Add => *to || own,
                    Combine::Subtract => *to && !own,
                    Combine::Intersect => *to && own,
                    Combine::Exclude => *to != own,
                };
            }
        }
        (!is_first).then_some(())
    }

    fn cut_out(&self, eval: &Eval<'_>, item: &Item, moment: Moment, from_comp: &Mat3, sheet: &mut Sheet) {
        let covers = || {
            let value = |param| item.params.get(param).map(|p| &p.base);
            let Some(Value::Ref(Some(Thing::Layer(id)))) = value("layer") else { return None };
            let Some(Value::Hints(hints)) = value("hints") else { return None };
            let edge = if let Some(Value::Choice(edge)) = value("cutout_edge") { edge } else { "" };
            let comp = self.project.comp(moment.comp)?;
            let layer = comp.layer(*id).filter(|l| l.span.holds(moment.frame))?;
            let media = media_of(&self.project, layer)?;
            let frame = media.frame_at(layer.picture_time(moment.frame, comp.fps))?;
            let cover = self.covers.cover(&CoverAsk { item: media, hints, edge, frame })?;
            let cover = cover.map_err(|why| log::warn!("a cutout is not left out: {why}")).ok()?;
            let ([w, h], [across, down]) = (media.facts.size.map(f64::from), cover.size.map(f64::from));
            let to_film = Mat3::scaled([w / across, h / down]);
            let back = from_comp.after(&eval.layer_matrix(*id, moment)).after(&to_film).inverse()?;
            Some((cover, back))
        };
        let Some((cover, back)) = covers() else { return };
        let [w, h] = cover.size.map(f64::from);
        sheet.each(|at| {
            let [x, y] = back.point(at);
            let is_there = x >= 0.0 && y >= 0.0 && x < w && y < h;
            let alpha = cover.alpha.get(y.max(0.0) as usize * cover.size[0] as usize + x.max(0.0) as usize);
            is_there && alpha.is_some_and(|a| *a > 127)
        });
    }
}

fn media_of<'p>(project: &'p Project, layer: &Layer) -> Option<&'p MediaItem> {
    let LayerKind::Video { media } = layer.kind else { return None };
    project.media_item(media).map(|m| &**m)
}

struct Sheet {
    size: [usize; 2],
    covers: Vec<bool>,
}

impl Sheet {
    /// What is in it already stays.
    fn each(&mut self, is_in: impl Fn([f64; 2]) -> bool) {
        let across = self.size[0].max(1);
        for (y, line) in self.covers.chunks_mut(across).enumerate() {
            for (x, to) in line.iter_mut().enumerate() {
                *to = *to || is_in([x as f64 + 0.5, y as f64 + 0.5]);
            }
        }
    }

    /// Everything inside of it, also where it goes over itself.
    fn fill(&mut self, path: &BezPath, place: &Mat3) {
        let mut sides: Vec<[[f64; 2]; 2]> = Vec::new();
        let (mut first, mut last) = ([0.0; 2], [0.0; 2]);
        kurbo::flatten(path.iter(), 0.5, |part| {
            let to = match part {
                PathEl::MoveTo(p) => {
                    sides.push([last, first]);
                    first = place.point([p.x, p.y]);
                    last = first;
                    return;
                }
                PathEl::LineTo(p) => place.point([p.x, p.y]),
                _ => first,
            };
            sides.push([last, to]);
            last = to;
        });
        sides.push([last, first]);
        let across = self.size[0].max(1);
        for (y, line) in self.covers.chunks_mut(across).enumerate() {
            let y = y as f64 + 0.5;
            let mut crosses: Vec<(f64, i32)> = sides
                .iter()
                .filter(|[a, b]| (a[1] > y) != (b[1] > y))
                .map(|[a, b]| (a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]), if a[1] > y { -1 } else { 1 }))
                .collect();
            crosses.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut turns = 0;
            for (here, next) in crosses.iter().zip(crosses.iter().skip(1)) {
                turns += here.1;
                if turns != 0 {
                    let [from, to] = [here.0, next.0].map(|x| (x - 0.5).ceil().clamp(0.0, across as f64) as usize);
                    line.iter_mut().take(to).skip(from).for_each(|c| *c = true);
                }
            }
        }
    }

    fn stroke(&mut self, stroke: &BrushStroke, place: &Mat3) {
        let Some(back) = place.inverse() else { return };
        let points: Vec<[f64; 2]> = stroke.points.iter().map(|[x, y, _]| [*x, *y]).collect();
        let half = stroke.size / 2.0;
        let is_near = |[x, y]: [f64; 2]| {
            let far = |[a, b]: [[f64; 2]; 2]| {
                let (u, v) = (b[0] - a[0], b[1] - a[1]);
                let part = (((x - a[0]) * u + (y - a[1]) * v) / (u * u + v * v).max(1e-9)).clamp(0.0, 1.0);
                (x - a[0] - u * part).hypot(y - a[1] - v * part)
            };
            let next = points.iter().skip(1).chain(points.last());
            points.iter().zip(next).any(|(a, b)| far([*a, *b]) <= half)
        };
        let across = self.size[0].max(1);
        for (y, line) in self.covers.chunks_mut(across).enumerate() {
            for (x, to) in line.iter_mut().enumerate() {
                if *to == stroke.erase && is_near(back.point([x as f64 + 0.5, y as f64 + 0.5])) {
                    *to = !stroke.erase;
                }
            }
        }
    }
}
