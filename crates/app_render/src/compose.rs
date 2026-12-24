//! A comp at a moment: its layers laid over each other, from the bottom up.

use crate::content::{Content, Outlines, flat};
use crate::films::{AHEAD, Films};
use crate::graph::{Kept, Look};
use crate::marks::Marks;
use crate::passes::{Onto, Passes, shader};
use crate::picture::Picture;
use crate::pool::Texture;
use crate::stack::Around;
use crate::{RenderError, Shot, Sources, blend};
use app_geom::Mat3;
use app_paint::StrokeShapes;
use app_project::{Comp, CompId, Eval, Family, Layer, LayerId, LayerKind, Moment, Thing};
use kurbo::{Affine, Rect};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Drawn for an effect, a layer that is scaled up gets no more texels than this many times those of its comp.
const MOST_FOR_EFFECTS: f64 = 4.0;

/// One picture being made.
pub(crate) struct Stage<'a> {
    pub passes: &'a mut Passes,
    pub eval: &'a Eval<'a>,
    pub sources: &'a Sources,
    pub films: &'a mut Films,
    pub stroke_shapes: &'a mut StrokeShapes,
    /// What the nodes of graphs have drawn.
    pub graphs: &'a mut Kept,
    pub look: &'a Look,
    pub at_work: Option<LayerId>,
    solo: Option<&'a BTreeSet<LayerId>>,
    pub depth: usize,
    /// Layers whose effects are being drawn, each needed by the one before. One that needs itself is shown without them.
    pub busy: Vec<LayerId>,
}

/// What layers are laid on.
#[derive(Clone, Copy)]
pub(crate) struct Board<'a> {
    pub target: &'a Texture,
    /// From pixels of the comp to texels.
    pub from_comp: Mat3,
}

/// How a layer is laid on.
pub(crate) struct Laying {
    /// From pixels of the layer to texels.
    pub to_texels: Mat3,
    pub opacity: f64,
    pub blend: usize,
}

impl<'a> Stage<'a> {
    pub fn new(
        passes: &'a mut Passes,
        eval: &'a Eval<'a>,
        sources: &'a Sources,
        (films, stroke_shapes, graphs): (&'a mut Films, &'a mut StrokeShapes, &'a mut Kept),
        shot: &'a Shot,
    ) -> Self {
        let (at_work, solo, look) = (shot.at_work, shot.solo.as_ref(), &shot.look);
        let (depth, busy) = (0, Vec::new());
        Self { passes, eval, sources, films, stroke_shapes, graphs, look, at_work, solo, depth, busy }
    }

    pub fn comp(&mut self, id: CompId, frame: f64, detail: f64) -> Result<Picture, RenderError> {
        let comp = self.eval.project().comp(id).ok_or(RenderError::NoComp)?;
        let (size, detail) = self.passes.fit(comp.size.map(f64::from), detail);
        let texture = self.passes.room(size);
        self.passes.clear(&texture);
        let board = Board { target: &texture, from_comp: Mat3::scaled([detail; 2]) };
        let moment = Moment { comp: id, frame };
        let solo = self.solo.filter(|_| self.depth == 0);
        for layer in comp.draw_order() {
            self.expect(comp, layer, moment);
            if !is_seen(comp, layer, frame) || solo.is_some_and(|s| !s.contains(&layer.id)) {
                continue;
            }
            let opacity = self.eval.number(Thing::Layer(layer.id), "opacity", moment) / 100.0;
            if opacity <= 0.0 {
                continue;
            }
            let laying = Laying {
                to_texels: board.from_comp.after(&self.eval.layer_matrix(layer.id, moment)),
                opacity,
                blend: blend::number(&self.eval.values(Thing::Layer(layer.id), moment).choice("blend")),
            };
            if layer.kind == LayerKind::Adjustment {
                self.adjust((comp, layer, moment), &laying, &texture, detail);
            } else {
                self.lay((comp, layer, moment), &laying, &texture);
            }
        }
        Ok(Picture::new(texture, [0.0; 2], detail))
    }

    /// A film that begins soon is fetched now, so there is no hole at the cut.
    fn expect(&mut self, comp: &Comp, layer: &Layer, moment: Moment) {
        let start = layer.span.start.0 as f64;
        let after = start - moment.frame;
        let (LayerKind::Video { media } | LayerKind::Image { media }) = &layer.kind else { return };
        if after <= 0.0 || after > f64::from(AHEAD) || comp.is_muted(layer) {
            return;
        }
        let Some(item) = self.eval.project().media_item(*media) else { return };
        let seconds = layer.source_time(start, comp.fps);
        self.films.expect(item, after.ceil() as u32, seconds, layer.source_time(start + 1.0, comp.fps) - seconds);
    }

    /// A layer by itself, as its effects leave it, without its own opacity and blend mode: as a source for others.
    pub fn alone(&mut self, layer: &Layer, moment: Moment, board: Board<'_>) {
        let Some(comp) = self.eval.project().comp(moment.comp) else { return };
        let to_texels = board.from_comp.after(&self.eval.layer_matrix(layer.id, moment));
        self.lay((comp, layer, moment), &Laying { to_texels, opacity: 1.0, blend: blend::NORMAL }, board.target);
    }

    /// A layer as a picture, without its effects, and the area that counts as the layer.
    pub fn plain(&mut self, layer: &Layer, moment: Moment, detail: f64) -> Option<(Picture, [f64; 4])> {
        let comp = self.eval.project().comp(moment.comp)?;
        let content = self.content(layer, comp, moment, detail)?;
        let [w, h] = self.layer_size(comp, layer, moment);
        Some(self.as_picture(content, [0.0, 0.0, w, h], detail, f64::INFINITY))
    }

    fn lay(&mut self, (comp, layer, moment): (&Comp, &Layer, Moment), laying: &Laying, target: &Texture) {
        let (_, scales) = laying.to_texels.turn_and_scale();
        let scale = scales.iter().map(|s| s.abs()).fold(0.0, f64::max);
        if scale <= 0.0 || !scale.is_finite() {
            return;
        }
        let Some(content) = self.content(layer, comp, moment, scale) else { return };
        let [w, h] = self.layer_size(comp, layer, moment);
        let own = [0.0, 0.0, w, h];
        let has_effects = layer.items.of(Family::Effect).iter().any(|i| i.enabled) && !self.busy.contains(&layer.id);
        if !has_effects {
            return match content {
                Content::Outlines(outlines) => self.outlines(&outlines, laying, target),
                content => self.over(laying, &content, own, target),
            };
        }
        let most = target.size().iter().map(|n| f64::from(*n)).product::<f64>() * MOST_FOR_EFFECTS;
        let (start, own) = self.as_picture(content, own, scale, most);
        self.busy.push(layer.id);
        let to_comp = self.eval.layer_matrix(layer.id, moment);
        let around = Around { area: own, seen: seen_of(laying, target), to_comp };
        let made = self.effects(layer, moment, start, around, None);
        self.busy.pop();
        // Where an effect has added room, the edge is where it ends. Without it, the layer's own edge stays sharp.
        let edges = made.edges();
        let [x, y, right, bottom] = edges;
        // The last texel may lie partly outside.
        let texel = 1.0 / made.detail;
        let has_room = made.loose || x < own[0] || y < own[1] || right > own[2] + texel || bottom > own[3] + texel;
        let area = if has_room { edges } else { own };
        self.over(laying, &Content::Picture(made), area, target);
    }

    pub(crate) fn layer_size(&self, comp: &Comp, layer: &Layer, moment: Moment) -> [f64; 2] {
        if layer.kind == LayerKind::Solid {
            return self.eval.pair(Thing::Layer(layer.id), "solid_size", moment);
        }
        self.eval.project().layer_size(comp, layer)
    }

    /// Outlines are drawn right where they end up, texel by texel, so turning and scaling never makes them soft.
    pub(crate) fn outlines(&mut self, outlines: &Outlines, laying: &Laying, target: &Texture) {
        let Some(place) = flat(&laying.to_texels) else {
            // Seen in perspective: drawn flat first, and larger than it is seen.
            let (_, scales) = laying.to_texels.turn_and_scale();
            let scale = scales.iter().map(|s| s.abs()).fold(0.0, f64::max) * 2.0;
            let ink = outlines.ink.inflate(2.0 / scale, 2.0 / scale);
            let picture = self.drawn_flat(outlines, ink, scale);
            let area = picture.edges();
            return self.over(laying, &Content::Picture(picture), area, target);
        };
        if laying.blend == blend::NORMAL && laying.opacity >= 1.0 && outlines.only_adds() {
            let mut marks = Marks::new(target.size());
            outlines.draw(&mut marks, place);
            return self.passes.lay_marks(&marks, target);
        }
        let around = place.transform_rect_bbox(outlines.ink);
        let corners = [[around.x0, around.y0], [around.x1, around.y1]];
        let Some([left, top, width, height]) = touched(&corners, target.size()) else { return };
        let corner = [f64::from(left), f64::from(top)];
        let mut marks = Marks::new([width, height]);
        outlines.draw(&mut marks, place.then_translate(-kurbo::Vec2::from((corner[0], corner[1]))));
        let texture = self.passes.room([width, height]);
        self.passes.clear(&texture);
        self.passes.lay_marks(&marks, &texture);
        let picture = Picture::new(texture, corner, 1.0);
        let area = picture.edges();
        let right_on = Laying { to_texels: Mat3::IDENTITY, ..*laying };
        self.over(&right_on, &Content::Picture(picture), area, target);
    }

    fn drawn_flat(&mut self, outlines: &Outlines, area: Rect, scale: f64) -> Picture {
        let (size, detail) = self.passes.fit([area.width(), area.height()], scale);
        let mut marks = Marks::new(size);
        outlines.draw(&mut marks, Affine::scale(detail) * Affine::translate(-area.origin().to_vec2()));
        let texture = self.passes.room(size);
        self.passes.clear(&texture);
        self.passes.lay_marks(&marks, &texture);
        Picture::new(texture, [area.x0, area.y0], detail)
    }

    /// Effects need a picture, also of a plain colour or of outlines. Gives the area too that counts as the layer.
    fn as_picture(&mut self, content: Content, own: [f64; 4], scale: f64, most: f64) -> (Picture, [f64; 4]) {
        match content {
            Content::Picture(picture) => (picture, own),
            Content::Color(color) => {
                // An effect may draw something fine on it, so it is as fine as it is seen.
                let [_, _, w, h] = own;
                let detail = if scale > 1.0 { in_steps(scale) } else { crate::content::detail_for(scale) };
                let detail = detail.min((most / (w * h).max(1.0)).sqrt().max(1.0));
                let (size, detail) = self.passes.fit([w, h], detail);
                let texture = self.passes.room(size);
                self.passes.fill(&texture, color);
                (Picture::new(texture, [0.0; 2], detail), own)
            }
            Content::Outlines(outlines) => {
                let area = outlines.own.union(outlines.ink).expand();
                let detail = in_steps(scale).min((most / area.area().max(1.0)).sqrt());
                let picture = self.drawn_flat(&outlines, area, detail);
                (picture, [area.x0, area.y0, area.x1, area.y1])
            }
        }
    }

    /// `area` = the part of the layer that is shown, in its own pixels.
    pub(crate) fn over(&mut self, laying: &Laying, content: &Content, area: [f64; 4], target: &Texture) {
        let (picture, color) = match content {
            Content::Color(color) => (None, *color),
            Content::Picture(picture) => (Some(picture), [0.0; 4]),
            Content::Outlines(_) => return,
        };
        let Some(to_layer) = laying.to_texels.inverse() else { return };
        let [left, top, right, bottom] = area;
        let corners = [[left, top], [right, top], [right, bottom], [left, bottom]].map(|p| laying.to_texels.point(p));
        let Some(touches) = touched(&corners, target.size()) else { return };
        let from = picture.map_or([0.0; 4], |p| {
            let ([x, y], [w, h]) = (p.origin, p.covers());
            [x, y, w, h]
        });
        // Normal can be laid straight on; the other modes must read what is below.
        let below = (laying.blend != blend::NORMAL).then(|| self.below(target, touches));
        let flag = |on: bool| f64::from(u8::from(on));
        let how = [laying.opacity, laying.blend as f64, flag(picture.is_some()), flag(below.is_some())];
        let [a, b, c] = matrix_rows(&to_layer);
        let rows = [a, b, c, area, from, how, color];
        let nothing = self.passes.room([1, 1]);
        let pictures = [picture.map_or(&*nothing, |p| &*p.texture), below.as_deref().unwrap_or(&nothing)];
        let onto = if below.is_some() { Onto::Inside(touches) } else { Onto::Over(touches) };
        self.passes.draw(shader!("layer"), &rows, &pictures, onto, target);
    }

    /// An adjustment layer: its effects on everything below it, inside its own shape.
    fn adjust(
        &mut self,
        (comp, layer, moment): (&Comp, &Layer, Moment),
        laying: &Laying,
        target: &Texture,
        detail: f64,
    ) {
        if !layer.items.of(Family::Effect).iter().any(|i| i.enabled && i.kind.as_str() != "mask") {
            return;
        }
        let Some(to_layer) = laying.to_texels.inverse() else { return };
        let [width, height] = target.size();
        let whole = [0, 0, width, height];
        let size = self.layer_size(comp, layer, moment);
        let shape = [0.0, 0.0, size[0], size[1]];
        let [a, b, c] = matrix_rows(&to_layer);
        let frame = Picture::new(self.below(target, whole), [0.0; 2], detail);
        let cover = self.soft_shape(layer, moment, &frame, [a, b, c, shape]);
        let is_soft = cover.is_some();
        let cover = self.masks_together(layer, moment, &frame, cover);
        let touches = if is_soft { Some(whole) } else { touched(&laying.to_texels.corners(size), target.size()) };
        let Some(touches) = touches else { return };
        let around = Around { area: frame.edges(), seen: None, to_comp: Mat3::IDENTITY };
        let made = self.effects(layer, moment, frame.clone(), around, None);
        let flag = |on: bool| f64::from(u8::from(on));
        let how = [laying.opacity, laying.blend as f64, 0.0, 0.0];
        let rows = [a, b, c, shape, [0.0; 4], how, [flag(!is_soft), flag(cover.is_some()), 0.0, 0.0]];
        let mut pictures: Vec<&Texture> = vec![&made.texture, &frame.texture];
        pictures.extend(cover.as_deref());
        self.passes.draw(shader!("adjust"), &rows, &pictures, Onto::Inside(touches), target);
    }

    fn below(&mut self, target: &Texture, area: [u32; 4]) -> Arc<Texture> {
        let copy = self.passes.room(target.size());
        self.passes.copy_area(target, &copy, area);
        copy
    }
}

/// So the detail does not change on every frame while the layer is scaled.
fn in_steps(scale: f64) -> f64 {
    2f64.powf((scale.log2() * 2.0 - 1e-6).ceil() / 2.0)
}

/// What of the layer's plane ends up on the target, in pixels of the layer. `None` = it goes past the horizon.
fn seen_of(laying: &Laying, target: &Texture) -> Option<[f64; 4]> {
    let [w, h] = target.size().map(f64::from);
    // With two texels more, for smooth edges.
    crate::effects::moved_sides(&laying.to_texels.inverse()?, [-2.0, -2.0, w + 2.0, h + 2.0])
}

fn is_seen(comp: &Comp, layer: &Layer, frame: f64) -> bool {
    !comp.is_muted(layer) && layer.span.holds(frame)
}

pub(crate) fn matrix_rows(m: &Mat3) -> [[f64; 4]; 3] {
    m.0.map(|[x, y, z]| [x, y, z, 0.0])
}

/// The texels around these corners, with one more for the smooth edge.
fn touched(corners: &[app_geom::Point], [w, h]: [u32; 2]) -> Option<[u32; 4]> {
    let ends = |side: usize, end: u32| {
        let all = corners.iter().filter_map(|c| c.get(side).copied());
        let low = all.clone().fold(f64::MAX, f64::min) - 1.0;
        let high = all.fold(f64::MIN, f64::max) + 1.0;
        let inside = |n: f64| n.clamp(0.0, f64::from(end)) as u32;
        (inside(low.floor()), inside(high.ceil()))
    };
    let ((left, right), (top, bottom)) = (ends(0, w), ends(1, h));
    (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
}
