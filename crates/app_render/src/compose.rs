//! A comp at a moment: its layers laid over each other, from the bottom up.

use crate::blend;
use crate::passes::{Onto, Passes, shader};
use crate::picture::Picture;
use crate::pool::{SHOWN, Texture};
use crate::{Gpu, RenderError, effects};
use app_geom::Mat3;
use app_project::{Comp, CompId, Eval, Expressions, Family, Layer, LayerKind, MediaId, Moment, Thing, Value};
use std::sync::Arc;

/// Comps in comps in comps. The project refuses rings; this is only so that a fault can not hang the card.
const DEEPEST: usize = 32;

/// Which picture is wanted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub comp: CompId,
    /// In frames of the comp. Between two frames is allowed: motion blur needs it.
    pub frame: f64,
    /// 1 = every pixel, 2 = half the size, 4 = a quarter ... for when he looks from afar.
    pub divide: u32,
}

/// Where pictures of files come from. A picture that is not ready is left out, and asked for again later.
pub trait MediaPictures {
    fn picture(&self, media: MediaId, seconds: f64) -> Option<Picture>;
}

pub struct NoMedia;

impl MediaPictures for NoMedia {
    fn picture(&self, _: MediaId, _: f64) -> Option<Picture> {
        None
    }
}

/// Makes pictures. Keep it: it remembers shaders and textures from one picture to the next.
pub struct Renderer {
    pub(crate) passes: Passes,
}

impl Renderer {
    pub fn new(gpu: Gpu) -> Self {
        Self { passes: Passes::new(gpu) }
    }

    /// The comp in linear light, for the export.
    pub fn light(
        &mut self,
        project: &app_project::Project,
        shot: Shot,
        media: &dyn MediaPictures,
        expressions: Option<&dyn Expressions>,
    ) -> Result<Picture, RenderError> {
        let eval = Eval::new(project);
        let eval = expressions.map_or_else(|| Eval::new(project), |e| eval.with_expressions(e));
        let detail = 1.0 / f64::from(shot.divide.max(1));
        self.passes.watched(|passes| Stage { passes, eval: &eval, media, depth: 0 }.comp(shot.comp, shot.frame, detail))
    }

    /// The comp as the screen shows it.
    pub fn shown(
        &mut self,
        project: &app_project::Project,
        shot: Shot,
        media: &dyn MediaPictures,
        expressions: Option<&dyn Expressions>,
    ) -> Result<Arc<Texture>, RenderError> {
        let light = self.light(project, shot, media, expressions)?;
        self.passes.watched(|passes| {
            let target = passes.room_for(light.texture.size(), SHOWN);
            passes.draw(shader!("show"), &[], &[&light.texture], Onto::Nothing, &target);
            Ok(target)
        })
    }
}

/// One picture being made.
struct Stage<'a> {
    passes: &'a mut Passes,
    eval: &'a Eval<'a>,
    media: &'a dyn MediaPictures,
    depth: usize,
}

/// What a layer has to show, before its effects.
enum Content {
    Color([f64; 4]),
    Picture(Picture),
}

/// A layer on its way into its comp.
struct Placed<'a> {
    layer: &'a Layer,
    moment: Moment,
    /// From texels of the comp's picture to pixels of the layer.
    to_layer: Mat3,
    /// The texels of the comp it can touch: left, top, width, height.
    touches: [u32; 4],
    opacity: f64,
    blend: usize,
    size: [f64; 2],
}

impl Stage<'_> {
    fn comp(&mut self, id: CompId, frame: f64, detail: f64) -> Result<Picture, RenderError> {
        let project = self.eval.project();
        let comp = project.comp(id).ok_or(RenderError::NoComp)?;
        let (size, detail) = self.passes.fit(comp.size.map(f64::from), detail);
        let texture = self.passes.room(size);
        self.passes.clear(&texture);
        let moment = Moment { comp: id, frame };
        for layer in comp.draw_order() {
            if !is_seen(comp, layer, frame) {
                continue;
            }
            let Some(placed) = self.place(comp, layer, moment, (detail, texture.size())) else { continue };
            if layer.kind == LayerKind::Adjustment {
                self.adjust(&placed, &texture, detail);
            } else {
                self.lay(&placed, comp, &texture, detail);
            }
        }
        Ok(Picture { texture, origin: [0.0; 2], detail })
    }

    /// `None` = nothing of it can be seen.
    fn place<'l>(
        &self,
        comp: &Comp,
        layer: &'l Layer,
        moment: Moment,
        (detail, room): (f64, [u32; 2]),
    ) -> Option<Placed<'l>> {
        let owner = Thing::Layer(layer.id);
        let opacity = self.eval.number(owner, "opacity", moment) / 100.0;
        if opacity <= 0.0 {
            return None;
        }
        let size = match (&layer.kind, self.eval.pair(owner, "solid_size", moment)) {
            (LayerKind::Solid, size) => size,
            _ => self.eval.project().layer_size(comp, layer),
        };
        let to_comp = Mat3::scaled([detail; 2]).after(&self.eval.layer_matrix(layer.id, moment));
        let to_layer = to_comp.inverse()?;
        let mode = self.eval.value(&app_project::Address::new(owner, "blend"), moment);
        let blend = if let Some(Value::Choice(code)) = &mode { blend::number(code) } else { blend::NORMAL };
        // Effects may reach outside the layer, so with effects on it anything can be touched.
        let grows = layer.items.of(Family::Effect).iter().any(|i| i.enabled);
        let whole = [0, 0, room[0], room[1]];
        let touches = if grows { whole } else { touched(to_comp.corners(size), room)? };
        Some(Placed { layer, moment, to_layer, touches, opacity, blend, size })
    }

    fn lay(&mut self, placed: &Placed<'_>, comp: &Comp, target: &Texture, detail: f64) {
        let Some(content) = self.content(placed, comp, detail) else { return };
        let items = placed.layer.items.of(Family::Effect);
        let has_effects = items.iter().any(|i| i.enabled);
        let [w, h] = placed.size;
        let mut area = [0.0, 0.0, w, h];
        let content = if has_effects {
            let start = self.as_picture(content, placed, detail);
            let made = effects::draw_all(self.passes, self.eval, items, placed.moment, start, (area, false));
            let ([x, y], [across, down]) = (made.origin, made.covers());
            // With room added, the edge is where the effect ends. Without it, the layer's own edge stays sharp.
            if x < 0.0 || y < 0.0 {
                area = [x.min(0.0), y.min(0.0), (x + across).max(w), (y + down).max(h)];
            }
            Content::Picture(made)
        } else {
            content
        };
        self.over(placed, &content, area, target);
    }

    fn over(&mut self, placed: &Placed<'_>, content: &Content, area: [f64; 4], target: &Texture) {
        let (picture, color) = match content {
            Content::Color(color) => (None, *color),
            Content::Picture(picture) => (Some(picture), [0.0; 4]),
        };
        let from = picture.map_or([0.0; 4], covered);
        // Normal can be laid straight on; the other modes must read what is below.
        let below = (placed.blend != blend::NORMAL).then(|| self.below(target, placed.touches));
        let flag = |on: bool| f64::from(u8::from(on));
        let how = [placed.opacity, placed.blend as f64, flag(picture.is_some()), flag(below.is_some())];
        let [a, b, c] = matrix_rows(&placed.to_layer);
        let rows = [a, b, c, area, from, how, color];
        let empty = below.is_none().then(|| self.passes.room([1, 1]));
        let under = below.as_ref().or(empty.as_ref());
        let pictures: Vec<&Texture> = match (picture, under) {
            (Some(p), Some(u)) => vec![&p.texture, u],
            (Some(p), None) => vec![&p.texture],
            (None, Some(u)) => vec![u, u],
            (None, None) => Vec::new(),
        };
        let onto = if below.is_some() { Onto::Inside(placed.touches) } else { Onto::Over(placed.touches) };
        self.passes.draw(shader!("layer"), &rows, &pictures, onto, target);
    }

    /// An adjustment layer: its effects on everything below it, inside its own shape.
    fn adjust(&mut self, placed: &Placed<'_>, target: &Texture, detail: f64) {
        let items = placed.layer.items.of(Family::Effect);
        if !items.iter().any(|i| i.enabled) {
            return;
        }
        let size = target.size();
        let whole = [0, 0, size[0], size[1]];
        let below = self.below(target, whole);
        let start = Picture { texture: below.clone(), origin: [0.0; 2], detail };
        let [w, h] = start.covers();
        let made = effects::draw_all(self.passes, self.eval, items, placed.moment, start, ([0.0, 0.0, w, h], true));
        let [a, b, c] = matrix_rows(&placed.to_layer);
        let area = [0.0, 0.0, placed.size[0], placed.size[1]];
        let rows = [a, b, c, area, [0.0; 4], [placed.opacity, placed.blend as f64, 0.0, 0.0]];
        self.passes.draw(shader!("adjust"), &rows, &[&made.texture, &below], Onto::Inside(placed.touches), target);
    }

    fn below(&mut self, target: &Texture, area: [u32; 4]) -> Arc<Texture> {
        let copy = self.passes.room(target.size());
        self.passes.copy_area(target, &copy, area);
        copy
    }

    fn content(&mut self, placed: &Placed<'_>, comp: &Comp, detail: f64) -> Option<Content> {
        let Placed { layer, moment, .. } = placed;
        match &layer.kind {
            LayerKind::Solid => {
                let at = app_project::Address::layer(layer.id, "solid_color");
                let Some(Value::Color(color)) = self.eval.value(&at, *moment) else { return None };
                Some(Content::Color(to_light(color)))
            }
            LayerKind::Image { media } | LayerKind::Video { media } => {
                self.media.picture(*media, layer.source_time(moment.frame, comp.fps)).map(Content::Picture)
            }
            LayerKind::Comp { comp: inner } => {
                if self.depth >= DEEPEST {
                    return None;
                }
                let shown = self.eval.project().comp(*inner)?;
                let frame = shown.frame_inside(layer.source_time(moment.frame, comp.fps));
                if !shown.range.holds(frame) {
                    return None;
                }
                // Whole frames, unless motion blur asks for what is between them.
                let frame = (frame + 1e-6).floor();
                self.depth += 1;
                let made = self.comp(*inner, frame, self.wanted_detail(placed, detail));
                self.depth -= 1;
                made.ok().map(Content::Picture)
            }
            LayerKind::Text | LayerKind::Vector | LayerKind::Paint => None,
            LayerKind::Empty | LayerKind::Adjustment | LayerKind::Audio { .. } => None,
        }
    }

    /// How finely the inside of a layer must be drawn to look right in this comp: never more than its own size.
    fn wanted_detail(&self, placed: &Placed<'_>, detail: f64) -> f64 {
        let (_, scale) = self.eval.layer_matrix(placed.layer.id, placed.moment).turn_and_scale();
        let wanted = scale.iter().map(|s| s.abs()).fold(0.0, f64::max) * detail;
        // In halves, so it does not change on every frame while the layer is scaled.
        let halvings = (1.0 / wanted.clamp(1e-3, 1.0)).log2().floor();
        2f64.powf(-halvings)
    }

    /// Effects need a picture, also of a plain colour.
    fn as_picture(&mut self, content: Content, placed: &Placed<'_>, detail: f64) -> Picture {
        let color = match content {
            Content::Picture(picture) => return picture,
            Content::Color(color) => color,
        };
        let (size, detail) = self.passes.fit(placed.size, self.wanted_detail(placed, detail));
        let texture = self.passes.room(size);
        let area = [0.0, 0.0, 1e9, 1e9];
        let plain = [1.0, 0.0, 0.0, 0.0];
        let rows = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], area, [0.0; 4], plain, color];
        self.passes.draw(shader!("layer"), &rows, &[], Onto::Nothing, &texture);
        Picture { texture, origin: [0.0; 2], detail }
    }
}

fn is_seen(comp: &Comp, layer: &Layer, frame: f64) -> bool {
    let muted = comp.is_muted(layer);
    !muted && layer.span.holds(frame)
}

/// Display values he picked, in linear light and premultiplied.
fn to_light([r, g, b, a]: [f64; 4]) -> [f64; 4] {
    let light = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    [light(r) * a, light(g) * a, light(b) * a, a]
}

fn covered(picture: &Picture) -> [f64; 4] {
    let ([x, y], [w, h]) = (picture.origin, picture.covers());
    [x, y, w, h]
}

fn matrix_rows(m: &Mat3) -> [[f64; 4]; 3] {
    m.0.map(|[x, y, z]| [x, y, z, 0.0])
}

/// The texels around these corners, with one more for the smooth edge.
fn touched(corners: [app_geom::Point; 4], [w, h]: [u32; 2]) -> Option<[u32; 4]> {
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
