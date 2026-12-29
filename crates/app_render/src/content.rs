//! What a layer has to show by itself, before its effects.

use crate::blend;
use crate::compose::{Board, Laying, Stage};
use crate::marks::Marks;
use crate::passes::to_light;
use crate::picture::Picture;
use app_geom::Mat3;
use app_geom::draw::Drawn;
use app_paint::{PaintedStroke, around, drawing_at, drawing_in_mask, painted};
use app_path::vector_picture;
use app_project::content::Drawing;
use app_project::schema::GRAPH_EFFECT;
use app_project::{Address, Comp, Layer, LayerKind, MediaItem, Moment, Prop, Thing, Value};
use app_text::text_picture;
use app_time::Frame;
use kurbo::{Affine, Rect};
use std::ops::Range;
use std::sync::Arc;

/// Comps in comps in comps. The project refuses rings; this is only so that a fault can not hang the card.
const DEEPEST: usize = 32;
/// How exact outlines are worked out, in texels.
const TOLERANCE: f64 = 0.1;
/// How much is seen of the drawings before and after.
const FAINT: f64 = 0.25;
/// What the drawing before and the one after are tinted with, so he sees which way it goes.
const TINTS: [[f64; 3]; 2] = [[1.0, 0.3, 0.25], [0.25, 0.65, 1.0]];
/// How much of the colour is the tint.
const TINTED: f64 = 0.75;

pub(crate) enum Content {
    /// One colour all over the layer. In light, premultiplied.
    Color([f64; 4]),
    Picture(Picture),
    /// Drawn at the size it is needed, so it is sharp at any scale.
    Outlines(Outlines),
}

pub(crate) struct Outlines {
    pieces: Pieces,
    /// Around everything that has ink, in pixels of the layer.
    pub ink: Rect,
    /// The layer's own box: what an effect sees as its edges, unless the ink goes further.
    pub own: Rect,
}

pub(crate) enum Pieces {
    Drawn(Vec<Drawn>),
    /// Each with its place on the layer.
    Strokes(Vec<(PaintedStroke, Affine)>),
}

impl Outlines {
    pub fn draw(&self, marks: &mut Marks, to_texels: Affine) {
        match &self.pieces {
            Pieces::Drawn(all) => all.iter().for_each(|d| marks.draw(d, to_texels)),
            Pieces::Strokes(all) => all.iter().for_each(|(s, place)| marks.stroke(s, to_texels * *place)),
        }
    }

    /// Nothing in it takes away what is below, so it can go straight onto the comp.
    pub fn only_adds(&self) -> bool {
        match &self.pieces {
            Pieces::Drawn(_) => true,
            Pieces::Strokes(all) => !all.iter().any(|(s, _)| s.erase),
        }
    }
}

impl Stage<'_> {
    /// `None` = nothing to see. `scale` = texels for each pixel of the layer. `is_open` = its light is not softened: the
    /// effects come next, and one of them will (`opens`).
    pub(crate) fn content(
        &mut self,
        layer: &Layer,
        comp: &Comp,
        moment: Moment,
        scale: f64,
        is_open: bool,
    ) -> Option<Content> {
        let size = self.eval.project().layer_size(comp, layer);
        match &layer.kind {
            LayerKind::Solid => {
                let color = self.eval.value(&Address::layer(layer.id, "solid_color"), moment)?;
                if let Value::Color(color) = color { Some(Content::Color(to_light(color))) } else { None }
            }
            LayerKind::Image { .. } | LayerKind::Video { .. } => {
                let item = self.eval.project().media_item(self.eval.media_of(layer)?)?;
                let fitted = Fitted::of(item, size);
                let seconds = layer.picture_time(moment.frame, comp.fps);
                let step = layer.picture_time(moment.frame + 1.0, comp.fps) - seconds;
                // A graph works with the numbers themselves.
                let to_look_at = !self.look.effects(layer).any(|e| e.kind.as_str() == GRAPH_EFFECT);
                let detail = detail_for(scale * fitted.scale);
                let closely = self.is_still;
                let ask =
                    crate::films::Ask { layer: layer.id, item, seconds, step, detail, to_look_at, is_open, closely };
                let picture = self.films.picture(self.passes, self.sources.media.as_ref(), &ask)?;
                Some(Content::Picture(fitted.put(picture)))
            }
            LayerKind::Comp { comp: inner } => {
                if self.depth >= DEEPEST {
                    return None;
                }
                let shown = self.eval.project().comp(*inner)?;
                let frame = shown.frame_inside(layer.picture_time(moment.frame, comp.fps));
                if !shown.range.holds(frame) {
                    return None;
                }
                // Whole frames, unless motion blur asks for what is between them.
                let frame = (frame + 1e-6).floor();
                self.depth += 1;
                let outside = self.eval.enter(layer.id);
                let made = self.comp(*inner, frame, detail_for(scale));
                self.eval.leave(outside);
                self.depth -= 1;
                made.ok().map(Content::Picture)
            }
            LayerKind::Text => {
                let is_still = self.at_work == Some(layer.id);
                let text = text_picture(self.eval, &self.sources.fonts, layer.id, moment, is_still)?;
                let ink = text.ink_bounds()?;
                Some(Content::Outlines(Outlines { ink, own: text.bounds(), pieces: Pieces::Drawn(text.drawn) }))
            }
            LayerKind::Vector => {
                let vector = vector_picture(self.eval, Thing::Layer(layer.id), moment, TOLERANCE / scale.max(1e-6));
                let ink = vector.ink_bounds()?;
                Some(Content::Outlines(Outlines { ink, own: whole(size), pieces: Pieces::Drawn(vector.drawn()) }))
            }
            LayerKind::Paint => {
                let (pieces, ink) = self.lowest_strokes(layer, moment, scale)?;
                Some(Content::Outlines(Outlines { ink, own: whole(size), pieces }))
            }
            LayerKind::Empty
            | LayerKind::Adjustment
            | LayerKind::Camera
            | LayerKind::Trace
            | LayerKind::Survey
            | LayerKind::Audio { .. } => None,
        }
    }

    /// The drawing that shows, in a part of a painting, or what is put right in a mask. `None` = nothing is painted.
    pub(crate) fn drawing(&self, owner: Thing, moment: Moment) -> Option<Arc<Drawing>> {
        self.drawing_by(drawing_at, owner, moment)
    }

    /// The same in the painted part of a mask.
    pub(crate) fn drawing_in_mask(&self, owner: Thing, moment: Moment) -> Option<Arc<Drawing>> {
        self.drawing_by(drawing_in_mask, owner, moment)
    }

    fn drawing_by(
        &self,
        find: fn(&Prop, Frame) -> Option<Arc<Drawing>>,
        owner: Thing,
        moment: Moment,
    ) -> Option<Arc<Drawing>> {
        let at = Address::new(owner, "drawing");
        let frame = self.eval.own_frame(owner, moment)?;
        let drawing = find(self.eval.project().prop(&at)?, Frame((frame + 1e-6).floor() as i64))?;
        (!drawing.strokes.is_empty()).then_some(drawing)
    }

    /// The drawings before and after the one of this part that shows, faintly over everything.
    pub(crate) fn drawings_around(&mut self, owner: Thing, moment: Moment, board: &Board<'_>) {
        let to_texels = board.from_comp.after(&self.painted_place(owner, moment));
        let (Some(prop), Some(frame)) =
            (self.eval.project().prop(&Address::new(owner, "drawing")), self.eval.own_frame(owner, moment))
        else {
            return;
        };
        let laying = Laying { to_texels, opacity: FAINT, blend: blend::NORMAL };
        let whole = Rect::new(0.0, 0.0, 0.0, 0.0);
        for (drawing, tint) in around(prop, Frame((frame + 1e-6).floor() as i64)).into_iter().zip(TINTS) {
            let Some(drawing) = drawing else { continue };
            let mut strokes = self.strokes(&drawing, 0.0..1.0, 1.0);
            strokes.iter_mut().for_each(|stroke| put_tint(stroke, tint));
            let strokes: Vec<_> = strokes.into_iter().map(|s| (s, Affine::IDENTITY)).collect();
            if let Some(ink) = bounds(strokes.iter().map(|(s, place)| (s, *place))) {
                let outlines = Outlines { ink, own: whole, pieces: Pieces::Strokes(strokes) };
                self.outlines(&outlines, &laying, board.target);
            }
        }
    }

    pub(crate) fn painted_part(&self, owner: Thing, moment: Moment) -> Range<f64> {
        if self.is_at_work_on(owner) {
            return 0.0..1.0;
        }
        let values = self.eval.values(owner, moment);
        let (a, b) = (values.share("start"), values.share("end"));
        a.min(b)..a.max(b)
    }

    pub(crate) fn strokes(&mut self, drawing: &Drawing, part: Range<f64>, scale: f64) -> Vec<PaintedStroke> {
        painted(drawing, part, self.stroke_shapes, TOLERANCE / scale.max(1e-6))
    }
}

/// A file in the place of another one: as large as there is room for, in the middle, and nothing of it is cut away.
struct Fitted {
    /// Pixels of the layer for each of its own.
    scale: f64,
    origin: [f64; 2],
    is_whole: bool,
}

impl Fitted {
    fn of(item: &MediaItem, [wide, high]: [f64; 2]) -> Self {
        let own = item.facts.size.map(|n| f64::from(n.max(1)));
        let scale = (wide / own[0]).min(high / own[1]);
        let origin = [(wide - own[0] * scale) / 2.0, (high - own[1] * scale) / 2.0];
        let is_whole = own == [wide, high] || !scale.is_finite() || scale <= 0.0;
        if is_whole { Self { scale: 1.0, origin: [0.0; 2], is_whole } } else { Self { scale, origin, is_whole } }
    }

    fn put(&self, picture: Picture) -> Picture {
        if self.is_whole {
            return picture;
        }
        let [x, y] = picture.origin.map(|n| n * self.scale);
        let origin = [self.origin[0] + x, self.origin[1] + y];
        Picture { origin, detail: picture.detail / self.scale, loose: true, ..picture }
    }
}

fn put_tint(stroke: &mut PaintedStroke, tint: [f64; 3]) {
    let color = match &mut stroke.mark {
        app_paint::Mark::Outline(Drawn { ink: app_geom::draw::Ink::Color(color), .. })
        | app_paint::Mark::Dabs { color, .. } => color,
        app_paint::Mark::Outline(_) => return,
    };
    for (part, tint) in color.iter_mut().zip(tint) {
        *part += (tint - *part) * TINTED;
    }
}

fn whole([w, h]: [f64; 2]) -> Rect {
    Rect::new(0.0, 0.0, w, h)
}

pub(crate) fn bounds<'s>(strokes: impl Iterator<Item = (&'s PaintedStroke, Affine)>) -> Option<Rect> {
    let inked = strokes.filter(|(s, _)| !s.erase);
    inked.map(|(s, place)| place.transform_rect_bbox(s.bounds)).reduce(|a, b| a.union(b))
}

/// How finely something with pixels of its own is drawn: never more than those. In halves, so it does not change on every
/// frame while the layer is scaled.
pub(crate) fn detail_for(scale: f64) -> f64 {
    let halvings = (1.0 / scale.clamp(1e-3, 1.0)).log2().floor();
    2f64.powf(-halvings)
}

/// Without perspective a matrix is six numbers.
pub(crate) fn flat(m: &Mat3) -> Option<Affine> {
    let [[a, b, c], [d, e, f], [g, h, i]] = m.0;
    // Out and back again through a camera leaves a hair, far less than anybody can see.
    let is_flat = i > 1e-12 && g.abs().max(h.abs()) <= i * 1e-10;
    is_flat.then(|| Affine::new([a / i, d / i, b / i, e / i, c / i, f / i]))
}
