//! What a mask covers, as one user of it wants it: its shapes put together, then grown, softened and turned inside out.
//!
//! The shapes, how they are put together and their movement belong to the mask. Feather, expand, invert and opacity belong to
//! the effect that points at it. A mask is a picture whose alpha counts. A painting is one whose colours count too.

use crate::compose::{Board, Stage, matrix_rows};
use crate::content::flat;
use crate::cutouts::{CutoutPicture, is_begun};
use crate::effects::{LARGEST_SIGMA, Outside, SIGMAS};
use crate::marks::{Lay, Marks};
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use app_geom::Mat3;
use app_geom::draw::{Ink, InkStop};
use app_paint::{PaintedStroke, is_ever_painted};
use app_path::{Combine, ShapePicture, VectorPicture, vector_picture};
use app_project::{Address, CUTOUT, FIXES, Family, Item, Mask, Moment, Thing, Value, Values};
use kurbo::{Affine, Vec2};
use std::sync::Arc;

const FULL: [f64; 4] = [1.0; 4];

/// One part of a mask that covers something.
enum Source<'a> {
    Outline(&'a ShapePicture),
    /// From where to where it fades, and where it lies on the mask.
    Gradient(Ink, Affine),
    Strokes(Vec<PaintedStroke>, Affine),
    Matte(&'a app_project::Layer, bool),
    /// A part of a film that is found and followed. `None` = it is not made yet, and covers nothing.
    Cutout(Option<CutoutPicture>),
}

struct Part<'a> {
    source: Source<'a>,
    combine: Combine,
    opacity: f64,
}

/// The mask so far, and what is to be drawn on it next.
struct Sheet {
    texture: Arc<Texture>,
    marks: Marks,
    /// Its colours count, not only its alpha.
    in_color: bool,
}

/// In texels along its longest side: so large the sheet of a mask may always be.
const LARGEST_SHEET: f64 = 4096.0;

impl Stage<'_> {
    /// The mask of an effect, right over `picture`. `None` = it has none, or one without anything in it: no limit.
    pub(crate) fn mask(
        &mut self,
        user: &Item,
        moment: Moment,
        picture: &Picture,
        to_comp: &Mat3,
    ) -> Option<Arc<Texture>> {
        let Some(Value::Ref(Some(Thing::Mask(id)))) = user.params.get("mask").map(|p| &p.base) else { return None };
        let mask = self.eval.project().mask(*id)?;
        if user.kind.as_str() == "mask" && self.is_painted_on(mask) {
            return None;
        }
        let from_comp = to_comp.inverse()?;
        let [left, top, right, bottom] = picture.edges();
        let middle = [f64::midpoint(left, right), f64::midpoint(top, bottom)];
        let to_comp_scale = to_comp.grows_at(middle).max(1e-9);
        let values = self.eval.values(Thing::Item(user.id), moment);
        // Sizes are in pixels of the comp.
        let texels = picture.detail / to_comp_scale;
        let sigma = values.number("mask_feather").max(0.0) * texels / SIGMAS;
        // From here on everything is full, or empty: also of a shape far outside the comp.
        let comp = self.eval.project().comp(moment.comp)?.size.map(f64::from);
        let far = (right - left).hypot(bottom - top) * to_comp_scale + comp[0].hypot(comp[1]) * 4.0;
        let expand = values.number("mask_expand").clamp(-far, far) * texels;
        let (invert, opacity) = (values.is_on("mask_invert"), values.share("mask_opacity"));

        // Softer ones are worked out at half the size, or a quarter: nobody can see the difference.
        let halvings = (sigma / LARGEST_SIGMA).log2().ceil().max(0.0);
        let size = picture.texture.size().map(f64::from);
        let around = |part: f64| (sigma * part * SIGMAS + expand.abs() * part + 2.0).ceil();
        let longest = size[0].max(size[1]);
        // Growing far is rough work: a sheet not much larger than what is masked is enough for it.
        let most = f64::from(self.passes.gpu.longest_side()).min((longest * 2.0).max(LARGEST_SHEET));
        let mut part = 0.5_f64.powf(halvings);
        while longest * part + 2.0 * around(part) > most && part > 1e-3 {
            part /= 2.0;
        }
        let room = around(part);
        let sheet = size.map(|n| (n * part).ceil() + 2.0 * room);
        // From pixels of the comp to texels of the sheet.
        let onto = Mat3::moved([room; 2])
            .after(&Mat3::scaled([part * picture.detail; 2]))
            .after(&Mat3::moved(picture.origin.map(|n| -n)))
            .after(&from_comp);
        let made = self.parts(mask, moment, onto, sheet.map(|n| n as u32))?;
        let made = self.expanded(made, expand * part);
        let made = self.feathered(made, sigma * part);
        let uv = |n: f64, i: usize| n / sheet.get(i).copied().unwrap_or(1.0);
        let place = [uv(room, 0), uv(room, 1), uv(size[0] * part, 0), uv(size[1] * part, 1)];
        let rows = [place, [f64::from(u8::from(invert)), opacity, 0.0, 0.0]];
        let out = self.passes.room(picture.texture.size());
        self.passes.draw(shader!("mask_out"), &rows, &[&made], Onto::Nothing, &out);
        Some(out)
    }

    /// All parts put together, from the bottom up.
    pub(crate) fn parts(
        &mut self,
        mask: &Mask,
        moment: Moment,
        from_comp: Mat3,
        size: [u32; 2],
    ) -> Option<Arc<Texture>> {
        let to_comp = self.eval.mask_matrix(mask, moment);
        let place = from_comp.after(&to_comp);
        if let Some(place) = flat(&place) {
            return self.parts_flat(mask, moment, (from_comp, place), size).map(|(texture, _)| texture);
        }
        // It lies in another plane than what it is for: drawn flat in its own, and then laid as that one is seen.
        let [w, h] = size.map(f64::from);
        let [across, down] = self.eval.project().comp(moment.comp)?.size.map(f64::from);
        let far = across.max(down) * 4.0;
        let area = place.seen_in([-2.0, -2.0, w + 2.0, h + 2.0], [-far, -far, across + far, down + far]);
        // When none of it is seen, what it is outside of its shapes still counts.
        let area @ [left, top, right, bottom] = area.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let (own_size, scale) = self.passes.fit([right - left, bottom - top], place.most_scale(area).clamp(1e-3, 4.0));
        let own = Affine::scale(scale) * Affine::translate((-left, -top));
        let own_from_comp = Mat3::from(own).after(&to_comp.inverse()?);
        let (texture, is_full) = self.parts_flat(mask, moment, (own_from_comp, own), own_size)?;
        let [a, b, c] = matrix_rows(&place.inverse()?);
        let covers = own_size.map(|n| f64::from(n) / scale);
        let rows = [a, b, c, area, [left, top, covers[0], covers[1]], [f64::from(u8::from(is_full)), 0.0, 0.0, 0.0]];
        let sheet = self.passes.room(size);
        self.passes.draw(shader!("mask_lay"), &rows, &[&texture], Onto::Nothing, &sheet);
        Some(sheet)
    }

    /// The same where the mask is flat on what it is drawn on, and whether it is all full outside of its shapes.
    fn parts_flat(
        &mut self,
        mask: &Mask,
        moment: Moment,
        (from_comp, place): (Mat3, Affine),
        size: [u32; 2],
    ) -> Option<(Arc<Texture>, bool)> {
        let scale = place.determinant().abs().sqrt().max(1e-6);
        let vector = vector_picture(self.eval, Thing::Mask(mask.id), moment, 0.1 / scale);
        let items = mask.items.of(Family::Shape).iter().filter(|i| i.enabled);
        let parts: Vec<_> = items.filter_map(|item| self.part(item, moment, &vector, (scale, mask.paints))).collect();
        // One that takes away has something to take from. A painting begins with nothing.
        let is_full = !mask.paints && matches!(parts.first()?.combine, Combine::Subtract | Combine::Intersect);
        let texture = self.passes.room(size);
        self.passes.fill(&texture, if is_full { FULL } else { [0.0; 4] });
        let mut sheet = Sheet { texture, marks: Marks::new(size), in_color: mask.paints };
        for part in &parts {
            self.put(&mut sheet, part, place, (from_comp, moment));
        }
        self.finish(&mut sheet);
        Some((sheet.texture, is_full))
    }

    /// `None` = nothing in it yet.
    fn part<'s>(
        &mut self,
        item: &Item,
        moment: Moment,
        vector: &'s VectorPicture,
        (scale, in_color): (f64, bool),
    ) -> Option<Part<'s>>
    where
        Self: 's,
    {
        let owner = Thing::Item(item.id);
        let values = self.eval.values(owner, moment);
        let (combine, opacity) = (Combine::from_code(&values.choice("combine")), values.share("opacity"));
        let source = match item.kind.as_str() {
            "outline" => {
                let shape = vector.shapes.iter().find(|s| s.shape.item == item.id)?;
                // An open path does not cut yet.
                let is_area = |c: &app_project::content::Contour| c.closed && c.points.len() > 1;
                shape.shape.path.contours.iter().any(is_area).then_some(Source::Outline(shape))?
            }
            "gradient" => gradient(&values),
            "strokes" | FIXES => {
                let prop = self.eval.project().prop(&Address::new(owner, "drawing"))?;
                if !is_ever_painted(prop) {
                    return None;
                }
                // A frame without a stroke covers nothing.
                let is_whole = item.kind.as_str() == FIXES;
                let drawing = if is_whole || in_color {
                    self.drawing(owner, moment)
                } else {
                    self.drawing_in_mask(owner, moment)
                };
                let drawing = drawing.unwrap_or_default();
                let part = if is_whole { 0.0..1.0 } else { self.painted_part(owner, moment) };
                let own = placed(&values);
                Source::Strokes(self.strokes(&drawing, part, scale * own.determinant().abs().sqrt()), own)
            }
            "matte" => {
                let Some(Value::Ref(Some(Thing::Layer(id)))) = values.get("layer") else { return None };
                let layer = self.eval.project().layer(id)?;
                let is_here = self.eval.project().comp_of(Thing::Layer(id)).is_some_and(|c| c.id == moment.comp);
                is_here.then(|| Source::Matte(layer, &*values.choice("matte_from") == "brightness"))?
            }
            CUTOUT if is_begun(item) => Source::Cutout(self.cutout(item, moment)),
            _ => return None,
        };
        Some(Part { source, combine, opacity })
    }

    /// From the strokes of a mask to the comp.
    pub(crate) fn painted_place(&self, strokes: Thing, moment: Moment) -> Mat3 {
        let project = self.eval.project();
        let holder = if let Thing::Item(id) = strokes { project.holder(id) } else { None };
        let mask = if let Some(Thing::Mask(id)) = holder { project.mask(id) } else { None };
        let follows = mask.map_or(Mat3::IDENTITY, |m| self.eval.mask_matrix(m, moment));
        follows.after(&placed(&self.eval.values(strokes, moment)).into())
    }

    fn put(&mut self, sheet: &mut Sheet, part: &Part<'_>, place: Affine, (from_comp, moment): (Mat3, Moment)) {
        let adds = matches!(part.combine, Combine::Own | Combine::Add);
        let size = sheet.texture.size();
        match &part.source {
            // Laying it over is adding, erasing with it is taking away.
            Source::Outline(shape) if (adds || part.combine == Combine::Subtract) && is_one_piece(part, shape) => {
                let lay = if adds { Lay::Over } else { Lay::Erase };
                draw_shape(&mut sheet.marks, shape, place, (part.opacity, lay));
                return;
            }
            Source::Gradient(ink, own) if adds => {
                sheet.marks.everywhere(ink, place * *own, part.opacity);
                return;
            }
            // The eraser reaches what lies below too, as if the whole mask was painted.
            Source::Strokes(strokes, own) if adds => {
                if part.opacity >= 1.0 {
                    strokes.iter().for_each(|s| sheet.marks.stroke(s, place * *own));
                    return;
                }
                self.finish(sheet);
                let painted = self.passes.room(size);
                self.passes.copy_area(&sheet.texture, &painted, [0, 0, size[0], size[1]]);
                strokes.iter().for_each(|s| sheet.marks.stroke(s, place * *own));
                let painted = self.drawn(sheet, painted);
                self.join(sheet, &painted, shader!("mask_mix"), [part.opacity, 0.0, 0.0, 0.0]);
                return;
            }
            _ => {}
        }
        self.finish(sheet);
        let own = self.passes.room(size);
        self.passes.clear(&own);
        let mut by_brightness = false;
        match &part.source {
            Source::Outline(shape) => draw_shape(&mut sheet.marks, shape, place, (1.0, Lay::Over)),
            Source::Gradient(ink, own) => sheet.marks.everywhere(ink, place * *own, 1.0),
            Source::Strokes(strokes, own) => strokes.iter().for_each(|s| sheet.marks.stroke(s, place * *own)),
            Source::Matte(layer, brightness) => {
                by_brightness = *brightness;
                if layer.span.holds(moment.frame) {
                    self.alone(layer, moment, Board { target: &own, from_comp });
                }
            }
            Source::Cutout(picture) => {
                if let Some(picture) = picture {
                    self.lay_cutout(picture, &Board { target: &own, from_comp });
                }
            }
        }
        let own = self.drawn(sheet, own);
        let how = match part.combine {
            Combine::Own | Combine::Add => 0.0,
            Combine::Subtract => 1.0,
            Combine::Intersect => 2.0,
            Combine::Exclude => 3.0,
        };
        let rows = [how, part.opacity, f64::from(u8::from(by_brightness)), f64::from(u8::from(sheet.in_color))];
        self.join(sheet, &own, shader!("mask_join"), rows);
    }

    fn finish(&mut self, sheet: &mut Sheet) {
        let texture = sheet.texture.clone();
        self.drawn(sheet, texture);
    }

    /// The waiting marks onto `texture`.
    fn drawn(&mut self, sheet: &mut Sheet, texture: Arc<Texture>) -> Arc<Texture> {
        let marks = std::mem::replace(&mut sheet.marks, Marks::new(texture.size()));
        self.passes.lay_marks(&marks, &texture);
        texture
    }

    fn join(&mut self, sheet: &mut Sheet, with: &Texture, shader: crate::passes::Shader, row: [f64; 4]) {
        sheet.texture = self.mask_pass(&[&sheet.texture.clone(), with], shader, row);
    }

    fn mask_pass(&mut self, from: &[&Texture], shader: crate::passes::Shader, row: [f64; 4]) -> Arc<Texture> {
        let size = from.first().map_or([1, 1], |t| t.size());
        let target = self.passes.room(size);
        self.passes.draw(shader, &[row], from, Onto::Nothing, &target);
        target
    }

    fn expanded(&mut self, mut mask: Arc<Texture>, by: f64) -> Arc<Texture> {
        let [w, h] = mask.size().map(f64::from);
        let mut left = by.abs();
        for n in 0..16 {
            if left <= 0.05 {
                break;
            }
            // A ring only finds what is on it, so each is followed by one of half the size.
            let ring = if left < 1.5 { left } else { left / 2.0 };
            let turned = if n % 2 == 0 { 0.0 } else { 0.5 };
            mask = self.mask_pass(&[&mask], shader!("mask_grow"), [ring / w, ring / h, by.signum(), turned]);
            left -= ring;
        }
        mask
    }

    /// The same blur as all effects have. What lies outside the sheet is as its edge.
    fn feathered(&mut self, mask: Arc<Texture>, sigma: f64) -> Arc<Texture> {
        if sigma < 0.1 {
            return mask;
        }
        let size = mask.size();
        let [w, h] = size.map(f64::from);
        let edge = [[0.0, 0.0, 1.0, 1.0], [0.5 / w, 0.5 / h, f64::from(Outside::Extend as u8), 0.0]];
        let mut now = mask;
        for [x, y] in [[1.0 / w, 0.0], [0.0, 1.0 / h]] {
            let target = self.passes.room(size);
            let rows = [[x, y, sigma, 0.0], edge[0], edge[1]];
            self.passes.draw(shader!("effects/blur"), &rows, &[&now], Onto::Nothing, &target);
            now = target;
        }
        now
    }
}

/// Its opacity can be given to what it is drawn of. Copies, and the soft edge and the area inside it, lie over each other.
fn is_one_piece(part: &Part<'_>, shape: &ShapePicture) -> bool {
    part.opacity >= 1.0 || shape.copies.len() < 2 && shape.soft.is_empty()
}

fn draw_shape(marks: &mut Marks, shape: &ShapePicture, place: Affine, (opacity, lay): (f64, Lay)) {
    for copy in &shape.copies {
        let (place, opacity) = (place * copy.place, opacity * copy.opacity);
        marks.fill(&shape.outline, place, opacity, lay);
        shape.soft.iter().for_each(|edge| marks.soft_edge(edge, place, opacity, lay));
    }
}

/// White where it begins, nothing where it ends, and so on past both.
fn gradient(values: &Values<'_>) -> Source<'static> {
    let size = values.pair("size");
    let end = |param| {
        let [x, y] = values.pair(param);
        [x / 100.0 * size[0], y / 100.0 * size[1]]
    };
    let (from, to) = (end("gradient_start"), end("gradient_end"));
    let stops = [(0.0, 1.0), (1.0, 0.0)].map(|(at, alpha)| InkStop { at, color: [1.0, 1.0, 1.0, alpha] });
    let stops = Arc::from(stops);
    let ink = if &*values.choice("gradient_type") == "radial" {
        let radius = (to[0] - from[0]).hypot(to[1] - from[1]).max(1e-3);
        Ink::Radial { center: from, radius, stops }
    } else {
        Ink::Linear { from, to, stops }
    };
    Source::Gradient(ink, placed(values))
}

/// From a part's own pixels, around its middle, to the mask.
pub(crate) fn placed(values: &Values<'_>) -> Affine {
    let ([x, y], [across, down]) = (values.pair("position"), values.pair("scale"));
    Affine::translate(Vec2::new(x, y))
        * Affine::rotate(values.number("rotation").to_radians())
        * Affine::scale_non_uniform(across / 100.0, down / 100.0)
}
