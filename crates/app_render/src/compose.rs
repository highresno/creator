//! A comp at a moment: its layers laid over each other, from the bottom up.

use crate::content::{Content, Outlines, flat};
use crate::effects::{self, Setting};
use crate::films::{AHEAD, Films};
use crate::graph::{Kept, Look};
use crate::marks::Marks;
use crate::passes::{Onto, Passes, shader, to_open_light};
use crate::picture::Picture;
use crate::recorded::Texture;
use crate::stack::{Around, Part};
use crate::{FreeLook, RenderError, Shot, Sources, blend};
use app_geom::Mat3;
use app_paint::StrokeShapes;
use app_project::{Comp, CompId, Eval, Layer, LayerId, LayerKind, MaskId, Moment, Thing};
use kurbo::{Affine, Rect};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Drawn for an effect, a layer that is scaled up gets no more texels than this many times those of its comp.
const MOST_FOR_EFFECTS: f64 = 4.0;
const FULL_HD: f64 = 1920.0 * 1080.0;
/// A corner that nearly touches the camera is endlessly large. Nothing is drawn finer than this many texels to a pixel.
const MOST_SCALE: f64 = 16.0;
/// A picture is seen for a whole frame, so a fade is taken in the middle of it.
const IN_FRAME: f64 = 0.5;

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
    /// Nothing plays and nothing is moved: there is time for the films themselves.
    pub is_still: bool,
    onion: Option<Thing>,
    pub painting: Option<(MaskId, [f64; 3])>,
    pub solo: Option<&'a BTreeSet<LayerId>>,
    free: Option<&'a FreeLook>,
    pub depth: usize,
    /// Drawn to see what hides a lamp, and not to be looked at.
    pub is_for_lamp: bool,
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
#[derive(Clone, Copy)]
pub(crate) struct Laying {
    /// From pixels of the layer to texels.
    pub to_texels: Mat3,
    pub opacity: f64,
    pub blend: usize,
}

/// A layer that only has to be laid on.
pub(crate) struct Ready {
    pub laying: Laying,
    pub content: Content,
    /// What is shown of it, in its own pixels.
    pub area: [f64; 4],
}

impl<'a> Stage<'a> {
    pub fn new(
        passes: &'a mut Passes,
        eval: &'a Eval<'a>,
        sources: &'a Sources,
        (films, stroke_shapes, graphs): (&'a mut Films, &'a mut StrokeShapes, &'a mut Kept),
        shot: &'a Shot,
    ) -> Self {
        let (at_work, onion, solo) = (shot.at_work, shot.onion, shot.solo.as_ref());
        let painting = shot.painting.map(|(part, color)| (part, color.map(to_open_light)));
        let (look, free) = (&shot.look, shot.free.as_ref());
        let (depth, busy) = (0, Vec::new());
        Self {
            passes,
            eval,
            sources,
            films,
            stroke_shapes,
            graphs,
            look,
            at_work,
            is_still: shot.still,
            onion,
            painting,
            solo,
            free,
            depth,
            is_for_lamp: false,
            busy,
        }
    }

    pub fn comp(&mut self, id: CompId, frame: f64, detail: f64) -> Result<Picture, RenderError> {
        let comp = self.eval.project().comp(id).ok_or(RenderError::NoComp)?;
        let free = self.free_look();
        let [w, h] = comp.size.map(f64::from);
        let [left, top, right, bottom] = free.map_or([0.0, 0.0, w, h], |f| f.area);
        let (size, detail) = self.passes.fit([right - left, bottom - top], detail);
        let texture = self.passes.room(size);
        self.passes.clear(&texture);
        let from_comp = Mat3::scaled([detail; 2]).after(&Mat3::moved([-left, -top]));
        let board = Board { target: &texture, from_comp };
        let moment = Moment { comp: id, frame };
        let solo = self.solo.filter(|_| self.depth == 0);
        // Neighbours in space stand among each other; what is flat, or changes all below it, divides them.
        let mut in_space = Vec::new();
        // What lies under a clip that goes over into the next, and which clip that is.
        let mut under: Option<(LayerId, Arc<Texture>)> = None;
        for layer in comp.draw_order() {
            self.expect(comp, layer, moment);
            if !is_seen(comp, layer, frame) || solo.is_some_and(|s| !s.contains(&layer.id)) || !has_picture(layer) {
                continue;
            }
            if layer.is_in_space() {
                in_space.push(&**layer);
                continue;
            }
            if free.is_some() {
                continue;
            }
            self.stand((comp, &in_space, moment), &board);
            in_space.clear();
            let faded = comp.faded(layer, frame + IN_FRAME);
            let from = under.take().zip(faded.comes).filter(|((under, _), (from, _))| under == from);
            let from = from.filter(|_| layer.kind != LayerKind::Adjustment).map(|((_, under), (_, on))| (under, on));
            let opacity = self.own_opacity(layer, moment) * if from.is_some() { faded.own } else { faded.picture() };
            if faded.goes.is_some() && from.is_none() && layer.kind != LayerKind::Adjustment {
                under = Some((layer.id, self.below(&texture, whole_of(&texture))));
            }
            if let Some((alone, on)) = from {
                // One picture with the first clip, one with the second, and then from one to the other.
                let to_texels = board.from_comp.after(&self.eval.layer_matrix(layer.id, moment));
                self.lay(
                    (comp, layer, moment),
                    Laying { to_texels, opacity, blend: self.blend(layer, moment) },
                    &alone,
                );
                self.go_over(&alone, on, &texture);
                continue;
            }
            if opacity <= 0.0 {
                continue;
            }
            let laying = Laying {
                to_texels: board.from_comp.after(&self.eval.layer_matrix(layer.id, moment)),
                opacity,
                blend: self.blend(layer, moment),
            };
            if layer.kind == LayerKind::Adjustment {
                self.adjust((comp, layer, moment), &laying, &texture, detail);
            } else {
                self.lay((comp, layer, moment), laying, &texture);
            }
        }
        self.stand((comp, &in_space, moment), &board);
        if let Some(owner) = self.onion.filter(|_| self.depth == 0) {
            self.drawings_around(owner, moment, &board);
        }
        if let Some(painting) = self.painting.filter(|_| self.depth == 0) {
            self.painted_mask(painting, moment, &board);
        }
        Ok(Picture::new(texture, [left, top], detail))
    }

    /// Comps inside it are pictures like any other, with their own cameras.
    pub(crate) fn free_look(&self) -> Option<&'a FreeLook> {
        self.free.filter(|_| self.depth == 0)
    }

    /// With its fades.
    pub(crate) fn opacity(&self, comp: &Comp, layer: &Layer, moment: Moment) -> f64 {
        self.own_opacity(layer, moment) * comp.faded(layer, moment.frame + IN_FRAME).picture()
    }

    /// So much of `to` becomes what is in `from`, which is as large.
    fn go_over(&mut self, from: &Texture, on: f64, to: &Texture) {
        let [w, h] = to.size().map(f64::from);
        let before = self.below(to, whole_of(to));
        let [a, b, c] = matrix_rows(&Mat3::IDENTITY);
        let rows = [a, b, c, [0.0, 0.0, w, h], [0.0; 4], [on, blend::NORMAL as f64, 0.0, 0.0], [0.0; 4]];
        self.passes.draw(shader!("adjust"), &rows, &[from, &before], Onto::Inside(whole_of(to)), to);
    }

    fn own_opacity(&self, layer: &Layer, moment: Moment) -> f64 {
        self.eval.number(Thing::Layer(layer.id), "opacity", moment) / 100.0
    }

    pub(crate) fn blend(&self, layer: &Layer, moment: Moment) -> usize {
        blend::number(&self.eval.values(Thing::Layer(layer.id), moment).choice("blend"))
    }

    /// A film that begins soon is fetched now, so there is no hole at the cut.
    fn expect(&mut self, comp: &Comp, layer: &Layer, moment: Moment) {
        let start = layer.span.start.0 as f64;
        let after = start - moment.frame;
        let (LayerKind::Video { .. } | LayerKind::Image { .. }) = &layer.kind else { return };
        if after <= 0.0 || after > f64::from(AHEAD) || comp.is_muted(layer) {
            return;
        }
        let Some(item) = self.eval.media_of(layer).and_then(|m| self.eval.project().media_item(m)) else { return };
        let seconds = layer.picture_time(start, comp.fps);
        self.films.expect(item, after.ceil() as u32, seconds, layer.picture_time(start + 1.0, comp.fps) - seconds);
    }

    /// A layer by itself, as its effects leave it, without its own opacity and blend mode: as a source for others.
    pub fn alone(&mut self, layer: &Layer, moment: Moment, board: Board<'_>) {
        let Some(comp) = self.eval.project().comp(moment.comp) else { return };
        let to_texels = board.from_comp.after(&self.eval.layer_matrix(layer.id, moment));
        self.lay((comp, layer, moment), Laying { to_texels, opacity: 1.0, blend: blend::NORMAL }, board.target);
    }

    /// A layer as a picture, without its effects, and the area that counts as the layer. `is_before` = they come next.
    pub fn plain(
        &mut self,
        layer: &Layer,
        moment: Moment,
        detail: f64,
        is_before: bool,
    ) -> Option<(Picture, [f64; 4])> {
        let comp = self.eval.project().comp(moment.comp)?;
        let is_open = is_before && self.opens(layer, moment);
        let content = self.content(layer, comp, moment, detail, is_open)?;
        let [w, h] = self.layer_size(comp, layer, moment);
        Some(self.as_picture(content, [0.0, 0.0, w, h], detail, f64::INFINITY))
    }

    pub(crate) fn lay(&mut self, which: (&Comp, &Layer, Moment), laying: Laying, target: &Texture) {
        if let Some(ready) = self.ready(which, laying, 0.0, target) {
            self.lay_ready(&ready, &[], target);
        }
    }

    /// A layer with its effects, and at last out of focus by a blur this large in its own pixels.
    pub(crate) fn ready(
        &mut self,
        (comp, layer, moment): (&Comp, &Layer, Moment),
        laying: Laying,
        blur: f64,
        target: &Texture,
    ) -> Option<Ready> {
        let [w, h] = self.layer_size(comp, layer, moment);
        let own = [0.0, 0.0, w, h];
        let scale = laying.to_texels.most_scale(own).min(MOST_SCALE);
        if scale <= 0.0 || !scale.is_finite() {
            return None;
        }
        let has_effects = !self.effects_on(layer, moment).is_empty() && !self.busy.contains(&layer.id);
        let is_open = has_effects && self.opens(layer, moment);
        let content = self.content(layer, comp, moment, scale, is_open)?;
        // Another file in its place does not fill it out.
        let own = if let Content::Picture(picture) = &content
            && picture.loose
        {
            picture.edges()
        } else {
            own
        };
        if !has_effects && blur <= 0.0 {
            return Some(Ready { laying, content, area: own });
        }
        // A small piece of a large layer is still to be sharp.
        let shown = target.size().iter().map(|n| f64::from(*n)).product::<f64>();
        let most = if self.is_for_lamp { shown.max(FULL_HD) } else { shown } * MOST_FOR_EFFECTS;
        let (start, own) = self.as_picture(content, own, scale, most);
        let seen = seen_of(&laying, own, target);
        let mut made = start;
        if has_effects {
            self.busy.push(layer.id);
            let to_comp = self.eval.layer_matrix(layer.id, moment);
            let seen = seen.map(|[l, t, r, b]| [l - blur, t - blur, r + blur, b + blur]);
            let around = Around { area: own, seen, to_comp, comp: comp.size.map(f64::from) };
            made = self.effects(layer, moment, made, around, Part::All);
            self.busy.pop();
        }
        if blur > 0.0 {
            let setting = Setting {
                moment,
                area: own,
                seen,
                to_comp: Mat3::IDENTITY,
                comp: comp.size.map(f64::from),
                on_adjustment: false,
                on_shape: false,
                whole: false,
            };
            made = effects::out_of_focus(self.passes, &made, blur, setting);
        }
        // Where an effect has added room, the edge is where it ends. Without it, the layer's own edge stays sharp.
        let edges = made.edges();
        let [x, y, right, bottom] = edges;
        // The last texel may lie partly outside.
        let texel = 1.0 / made.detail;
        let has_room = made.loose || x < own[0] || y < own[1] || right > own[2] + texel || bottom > own[3] + texel;
        let area = if has_room { edges } else { own };
        Some(Ready { laying, content: Content::Picture(made), area })
    }

    /// `cuts` = lines it is cut along, for `layer.wgsl`.
    pub(crate) fn lay_ready(&mut self, ready: &Ready, cuts: &[[f64; 4]], target: &Texture) {
        let Ready { laying, content, area } = ready;
        match content {
            Content::Outlines(outlines) if cuts.is_empty() => self.outlines(outlines, laying, target),
            Content::Outlines(outlines) => {
                if let Some(drawn) = self.drawn_as_seen(outlines, laying, target) {
                    self.lay_ready(&drawn, cuts, target);
                }
            }
            _ => self.over(laying, content, *area, cuts, target),
        }
    }

    pub(crate) fn layer_size(&self, comp: &Comp, layer: &Layer, moment: Moment) -> [f64; 2] {
        if layer.kind == LayerKind::Solid {
            return self.eval.pair(Thing::Layer(layer.id), "solid_size", moment);
        }
        self.eval.project().layer_size(comp, layer)
    }

    /// Outlines are drawn right where they end up, texel by texel, so turning and scaling never makes them soft.
    pub(crate) fn outlines(&mut self, outlines: &Outlines, laying: &Laying, target: &Texture) {
        if let Some(place) = flat(&laying.to_texels)
            && laying.blend == blend::NORMAL
            && laying.opacity >= 1.0
            && outlines.only_adds()
        {
            let mut marks = Marks::new(target.size());
            outlines.draw(&mut marks, place);
            return self.passes.lay_marks(&marks, target);
        }
        if let Some(drawn) = self.drawn_as_seen(outlines, laying, target) {
            self.lay_ready(&drawn, &[], target);
        }
    }

    /// Outlines as a picture that only has to be laid on. `None` = nothing of them is seen.
    pub(crate) fn drawn_as_seen(&mut self, outlines: &Outlines, laying: &Laying, target: &Texture) -> Option<Ready> {
        let Some(place) = flat(&laying.to_texels) else {
            // Seen in perspective: drawn flat first, and larger than it is seen.
            let ink = outlines.ink;
            let [left, top, right, bottom] = seen_of(laying, [ink.x0, ink.y0, ink.x1, ink.y1], target)?;
            let ink = ink.intersect(Rect::new(left, top, right, bottom));
            let scale = laying.to_texels.most_scale([ink.x0, ink.y0, ink.x1, ink.y1]).min(MOST_SCALE) * 2.0;
            if scale <= 0.0 || !scale.is_finite() {
                return None;
            }
            let picture = self.drawn_flat(outlines, ink.inflate(2.0 / scale, 2.0 / scale), scale);
            let area = picture.edges();
            return Some(Ready { laying: *laying, content: Content::Picture(picture), area });
        };
        let around = place.transform_rect_bbox(outlines.ink);
        let corners = [[around.x0, around.y0], [around.x1, around.y1]];
        let [left, top, width, height] = touched(&corners, target.size())?;
        let corner = [f64::from(left), f64::from(top)];
        let mut marks = Marks::new([width, height]);
        outlines.draw(&mut marks, place.then_translate(-kurbo::Vec2::from((corner[0], corner[1]))));
        let texture = self.passes.room([width, height]);
        self.passes.clear(&texture);
        self.passes.lay_marks(&marks, &texture);
        let picture = Picture::new(texture, corner, 1.0);
        let area = picture.edges();
        let laying = Laying { to_texels: Mat3::IDENTITY, ..*laying };
        Some(Ready { laying, content: Content::Picture(picture), area })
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
    pub(crate) fn over(
        &mut self,
        laying: &Laying,
        content: &Content,
        area: [f64; 4],
        cuts: &[[f64; 4]],
        target: &Texture,
    ) {
        let (picture, color) = match content {
            Content::Color(color) => (None, *color),
            Content::Picture(picture) => (Some(picture), [0.0; 4]),
            Content::Outlines(_) => return,
        };
        let Some(to_layer) = laying.to_texels.inverse() else { return };
        let Some(touches) = touched(&laying.to_texels.outline(area), target.size()) else { return };
        let from = picture.map_or([0.0; 4], |p| {
            let ([x, y], [w, h]) = (p.origin, p.covers());
            [x, y, w, h]
        });
        // Normal can be laid straight on; the other modes must read what is below.
        let below = (laying.blend != blend::NORMAL).then(|| self.below(target, touches));
        let flag = |on: bool| f64::from(u8::from(on));
        let how = [laying.opacity, laying.blend as f64, flag(picture.is_some()), flag(below.is_some())];
        let [a, b, c] = matrix_rows(&to_layer);
        let rows = [&[a, b, c, area, from, how, color], cuts].concat();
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
        if self.look.effects(layer).all(|i| i.kind.as_str() == "mask") {
            return;
        }
        let Some(to_layer) = laying.to_texels.inverse() else { return };
        let whole = whole_of(target);
        let size = self.layer_size(comp, layer, moment);
        let shape = [0.0, 0.0, size[0], size[1]];
        let [a, b, c] = matrix_rows(&to_layer);
        let frame = Picture::new(self.below(target, whole), [0.0; 2], detail);
        let cover = self.soft_shape(layer, moment, &frame, [a, b, c, shape]);
        let is_soft = cover.is_some();
        let cover = self.masks_together(layer, moment, &frame, cover);
        let touches = if is_soft { Some(whole) } else { touched(&laying.to_texels.corners(size), target.size()) };
        let Some(touches) = touches else { return };
        let comp = comp.size.map(f64::from);
        let around = Around { area: frame.edges(), seen: None, to_comp: Mat3::IDENTITY, comp };
        let made = self.effects(layer, moment, frame.clone(), around, Part::All);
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

fn whole_of(texture: &Texture) -> [u32; 4] {
    let [w, h] = texture.size();
    [0, 0, w, h]
}

/// So the detail does not change on every frame while the layer is scaled.
fn in_steps(scale: f64) -> f64 {
    2f64.powf((scale.log2() * 2.0 - 1e-6).ceil() / 2.0)
}

/// What of the layer's plane ends up on the target, in pixels of the layer. In perspective the plane goes on for ever,
/// so there it is only looked for some sizes of the layer away. `None` = nothing.
fn seen_of(laying: &Laying, own: [f64; 4], target: &Texture) -> Option<[f64; 4]> {
    let [w, h] = target.size().map(f64::from);
    // With two texels more, for smooth edges.
    let around = [-2.0, -2.0, w + 2.0, h + 2.0];
    if flat(&laying.to_texels).is_some() {
        return crate::effects::moved_sides(&laying.to_texels.inverse()?, around);
    }
    let [left, top, right, bottom] = own;
    let more = (right - left).max(bottom - top) * 4.0;
    laying.to_texels.seen_in(around, [left - more, top - more, right + more, bottom + more])
}

/// Sound, a camera and an Empty are never in the picture, and so they are never between two others.
pub(crate) fn has_picture(layer: &Layer) -> bool {
    layer.kind.has_picture()
}

pub(crate) fn is_seen(comp: &Comp, layer: &Layer, frame: f64) -> bool {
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
