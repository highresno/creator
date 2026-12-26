//! Is there something to see at a point of a layer, or only its empty box? What can not be known here counts as
//! something: effects are not worked out, and a picture that is not read yet is not waited for.

use crate::App;
use crate::drawing::place_of_strokes;
use crate::places::TOLERANCE;
use app_geom::Point;
use app_media::SmallWant;
use app_path::{Combine, vector_picture};
use app_project::{Address, Comp, Eval, Family, Layer, LayerKind, MediaId, Moment, Thing, Value};
use app_time::Frame;
use std::path::Path;

/// Comps in comps in comps: deeper than this it is not asked.
const DEEPEST: usize = 8;
/// The longest side of the picture that is looked in.
const LOOK: u32 = 256;
/// Less alpha than this is nothing to see, of 255.
const FAINT: u8 = 8;

/// Where it is asked: the point in the picture of the layer, and how close is close enough.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub at: Point,
    pub reach: f64,
}

impl App {
    /// `at` is inside the box of the layer.
    pub(crate) fn has_ink(&self, layer: &Layer, spot: Spot, now: Moment) -> bool {
        self.has_ink_in(&self.eval(), layer, spot, (now, 0))
    }

    fn has_ink_in(&self, eval: &Eval<'_>, layer: &Layer, spot: Spot, (now, depth): (Moment, usize)) -> bool {
        let owner = Thing::Layer(layer.id);
        let is_gone = eval.value(&Address::layer(layer.id, "opacity"), now).and_then(|v| v.number()) == Some(0.0);
        if is_gone || self.is_masked_away(eval, layer, spot.at, now) {
            return false;
        }
        self.has_paint(eval, layer, spot, now)
            || match layer.kind {
                LayerKind::Adjustment | LayerKind::Paint => false,
                LayerKind::Vector => vector_picture(eval, owner, now, TOLERANCE).ink_at(spot.at, spot.reach).is_some(),
                LayerKind::Image { media } | LayerKind::Video { media } => {
                    // Another file in its place is not looked into.
                    eval.media_of(layer) != Some(media) || self.has_picture(layer, media, spot.at, now)
                }
                LayerKind::Comp { comp } => {
                    let Some(inner) = self.store.project().comp(comp).filter(|_| depth < DEEPEST) else { return true };
                    eval.inside(layer.id, || self.has_ink_inside(eval, (inner, layer), spot, (now, depth + 1)))
                }
                LayerKind::Solid
                | LayerKind::Text
                | LayerKind::Empty
                | LayerKind::Camera
                | LayerKind::Trace
                | LayerKind::Survey
                | LayerKind::Audio { .. } => true,
            }
    }

    /// The layers of a comp are asked, one by one.
    fn has_ink_inside(
        &self,
        eval: &Eval<'_>,
        (inner, layer): (&Comp, &Layer),
        spot: Spot,
        (now, depth): (Moment, usize),
    ) -> bool {
        let project = self.store.project();
        let Some(outer) = project.comp(now.comp) else { return true };
        let frame = inner.frame_inside(layer.picture_time(now.frame, outer.fps));
        if !inner.range.holds(frame) {
            return false;
        }
        let then = Moment { comp: inner.id, frame: (frame + 1e-6).floor() };
        inner.layers().filter(|l| l.span.holds(then.frame) && !inner.is_muted(l)).any(|layer| {
            match layer.kind {
                LayerKind::Empty
                | LayerKind::Camera
                | LayerKind::Trace
                | LayerKind::Survey
                | LayerKind::Audio { .. } => return false,
                _ => {}
            }
            let matrix = eval.layer_matrix(layer.id, then);
            let Some(at) = matrix.inverse().map(|m| m.point(spot.at)) else { return false };
            let [sx, sy] = matrix.scale_at(at);
            let reach = spot.reach / sx.max(sy).max(f64::MIN_POSITIVE);
            let [x0, y0, x1, y1] = self.box_of(inner, layer, then);
            (x0..x1).contains(&at[0])
                && (y0..y1).contains(&at[1])
                && self.has_ink_in(eval, layer, Spot { at, reach }, (then, depth))
        })
    }

    /// Something is painted there, by one of its Paint effects.
    fn has_paint(&self, eval: &Eval<'_>, layer: &Layer, spot: Spot, now: Moment) -> bool {
        let project = self.store.project();
        let in_comp = eval.layer_matrix(layer.id, now);
        let effects = layer.items.of(Family::Effect).iter().filter(|e| e.enabled);
        let parts = effects.filter_map(|e| project.painting_of(e)).flat_map(|p| p.items.of(Family::Shape));
        parts.filter(|part| part.enabled).any(|part| {
            let owner = Thing::Item(part.id);
            let frame = eval.own_frame(owner, now).map(|f| Frame((f + 1e-6).floor() as i64));
            let prop = project.prop(&Address::new(owner, "drawing"));
            let drawing = prop.zip(frame).and_then(|(prop, frame)| app_paint::drawing_at(prop, frame));
            let to_part = place_of_strokes(eval, part.id, now).inverse().map(|m| m.after(&in_comp));
            let Some((drawing, to_part)) = drawing.zip(to_part) else { return false };
            let reach = spot.reach * to_part.grows_at(spot.at);
            app_paint::is_painted(&drawing, to_part.point(spot.at), reach, &mut self.stroke_shapes.borrow_mut())
        })
    }

    /// Its small picture is looked in; the first time it is asked for it is not made yet.
    fn has_picture(&self, layer: &Layer, media: MediaId, [x, y]: Point, now: Moment) -> bool {
        let project = self.store.project();
        let found = project.media_item(media).filter(|m| m.scene.is_none()).zip(self.files.small());
        let Some(((item, small), comp)) = found.zip(project.comp(now.comp)) else { return true };
        if !item.about.alpha {
            return true;
        }
        // Before the film begins there is nothing.
        let Some(frame) = item.frame_at(layer.picture_time(now.frame, comp.fps)) else { return false };
        let (profile, soft) = item.color();
        let path = Path::new(&item.path).into();
        let Some(Ok(picture)) = small.peek(&SmallWant { path, frame, longest: LOOK, profile: profile.code, soft })
        else {
            return true;
        };
        let [wide, high] = picture.size;
        let texel = |at: f64, whole: u32, texels: u32| {
            let to = (at / f64::from(whole.max(1)) * f64::from(texels)).max(0.0) as u32;
            to.min(texels.saturating_sub(1))
        };
        let (column, row) = (texel(x, item.facts.size[0], wide), texel(y, item.facts.size[1], high));
        picture.pixels.get((row * wide + column) as usize).is_none_or(|p| p[3] >= FAINT)
    }

    /// A Mask effect on it keeps only what is inside plain shapes, and the point is outside all of them.
    fn is_masked_away(&self, eval: &Eval<'_>, layer: &Layer, at: Point, now: Moment) -> bool {
        let project = self.store.project();
        let is_outside = |effect: &app_project::Item| {
            let Some(Value::Ref(Some(Thing::Mask(id)))) = effect.params.get("mask").map(|p| &p.base) else {
                return Some(false);
            };
            let (mask, how) = (project.mask(*id)?, eval.values(Thing::Item(effect.id), now));
            let is_plain = |part: &app_project::Item| {
                let combine = Combine::from_code(&eval.values(Thing::Item(part.id), now).choice("combine"));
                part.kind.as_str() == "outline" && matches!(combine, Combine::Own | Combine::Add)
            };
            let mut parts = mask.items.of(Family::Shape).iter().filter(|p| p.enabled).peekable();
            let is_simple = parts.peek().is_some() && parts.all(is_plain);
            if !is_simple
                || how.is_on("mask_invert")
                || how.number("mask_expand") > 0.0
                || how.share("mask_opacity") < 1.0
            {
                return Some(false);
            }
            let in_comp = eval.layer_matrix(layer.id, now).point(at);
            let own = eval.mask_matrix(mask, now).inverse()?.point(in_comp);
            let picture = vector_picture(eval, Thing::Mask(mask.id), now, TOLERANCE);
            // One without a closed shape limits nothing.
            let cuts = picture.shapes.iter().any(|s| s.shape.path.contours.iter().any(|c| c.closed));
            Some(cuts && picture.ink_at(own, 0.0).is_none())
        };
        let cuts = layer.items.of(Family::Effect).iter().filter(|e| e.enabled && e.kind.as_str() == "mask");
        cuts.filter_map(is_outside).any(|gone| gone)
    }
}
