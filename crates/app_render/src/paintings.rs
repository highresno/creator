//! What a Paint effect lays over its layer: a painting. It is a mask that is seen in its own colours, so its parts are
//! put together in `crate::masks`.

use crate::blend;
use crate::compose::Stage;
use crate::content::{Pieces, bounds, flat};
use crate::effects::{self, Setting, Sides, moved_sides};
use crate::masks::placed;
use crate::picture::Picture;
use app_geom::Mat3;
use app_paint::PaintedStroke;
use app_path::Combine;
use app_project::{Family, Item, Layer, LayerKind, Mask, Moment, Thing};
use kurbo::{Affine, Rect};

pub(crate) const PAINT: &str = "paint";

pub(crate) fn is_paint(item: &Item) -> bool {
    item.kind.as_str() == PAINT
}

impl Stage<'_> {
    /// The painting of this effect on a clear sheet: as large as `picture`, and with room for what is painted beside it.
    /// `None` = nothing is painted.
    pub(crate) fn painting(
        &mut self,
        item: &Item,
        moment: Moment,
        (picture, to_comp): (&Picture, &Mat3),
        setting: Setting,
    ) -> Option<Picture> {
        let painting = self.eval.project().painting_of(item)?;
        if self.eval.number(Thing::Item(item.id), "amount", moment) <= 0.0 {
            return None;
        }
        let from_comp = to_comp.inverse()?;
        let ink = self.ink_of(painting, moment, &from_comp, picture.detail)?;
        let sheet = effects::with_room(self.passes, self.eval, item, (picture, ink), setting);
        let onto = Mat3::scaled([sheet.detail; 2]).after(&Mat3::moved(sheet.origin.map(|n| -n))).after(&from_comp);
        let texture = self.parts(painting, moment, onto, sheet.texture.size())?;
        Some(Picture { texture, ..sheet })
    }

    /// Around all that is painted, as it lies on the layer. What reaches behind the camera has no end.
    fn ink_of(&mut self, painting: &Mask, moment: Moment, from_comp: &Mat3, detail: f64) -> Option<Sides> {
        let mut around: Option<Sides> = None;
        for part in painting.items.of(Family::Shape).iter().filter(|i| i.enabled) {
            let owner = Thing::Item(part.id);
            let Some(drawing) = self.drawing(owner, moment) else { continue };
            let strokes = self.strokes(&drawing, 0.0..1.0, detail);
            let Some(ink) = bounds(strokes.iter().map(|s| (s, Affine::IDENTITY))) else { continue };
            let place = from_comp.after(&self.painted_place(owner, moment));
            let ink = moved_sides(&place, [ink.x0, ink.y0, ink.x1, ink.y1]);
            let [l, t, r, b] = ink.unwrap_or([f64::MIN, f64::MIN, f64::MAX, f64::MAX]);
            around = Some(around.map_or([l, t, r, b], |a| [a[0].min(l), a[1].min(t), a[2].max(r), a[3].max(b)]));
        }
        around
    }

    /// The effects of a layer that are laid on its picture. The first painting of a paint layer is not one of them when it
    /// is the picture, see `lowest_paint`.
    pub(crate) fn effects_on<'l>(&self, layer: &'l Layer, moment: Moment) -> Vec<&'l Item> {
        let lowest = self.lowest_paint(layer, moment).map(|i| i.id);
        self.look.effects(layer).filter(|i| Some(i.id) != lowest).collect()
    }

    /// The Paint effect that nothing lies below, on a paint layer. When it is laid on as it is, it is drawn as text and
    /// shapes are: right where it is seen, so it stays sharp however the layer is scaled and turned.
    fn lowest_paint<'l>(&self, layer: &'l Layer, moment: Moment) -> Option<&'l Item> {
        let item = self.look.effects(layer).next().filter(|i| layer.kind == LayerKind::Paint && is_paint(i))?;
        let values = self.eval.values(Thing::Item(item.id), moment);
        let is_plain = values.number("amount") >= 100.0
            && blend::number(&values.choice("blend")) == blend::NORMAL
            && self.eval.project().mask_of(item).is_none();
        let painting = self.eval.project().painting_of(item)?;
        let lies_flat = |part: &Item| {
            let values = self.eval.values(Thing::Item(part.id), moment);
            let adds = matches!(Combine::from_code(&values.choice("combine")), Combine::Own | Combine::Add);
            let place = self.place_on(layer, painting, part, moment);
            adds && values.share("opacity") >= 1.0 && place.is_some()
        };
        let parts = painting.items.of(Family::Shape);
        (is_plain && parts.iter().filter(|i| i.enabled).all(lies_flat)).then_some(item)
    }

    /// From a part of a painting to the pixels of the layer. `None` = seen from here it lies in another plane.
    fn place_on(&self, layer: &Layer, painting: &Mask, part: &Item, moment: Moment) -> Option<Affine> {
        let part = Thing::Item(part.id);
        if painting.follows == Some(layer.id) {
            return Some(placed(&self.eval.values(part, moment)));
        }
        let from_comp = self.eval.layer_matrix(layer.id, moment).inverse()?;
        flat(&from_comp.after(&self.painted_place(part, moment)))
    }

    /// What a paint layer is before its effects. `None` = nothing is painted on it.
    pub(crate) fn lowest_strokes(&mut self, layer: &Layer, moment: Moment, scale: f64) -> Option<(Pieces, Rect)> {
        let lowest = self.lowest_paint(layer, moment);
        let mut all: Vec<(PaintedStroke, Affine)> = Vec::new();
        let painting = lowest.and_then(|i| self.eval.project().painting_of(i));
        let parts = painting.iter().flat_map(|p| p.items.of(Family::Shape).iter().map(move |part| (p, part)));
        for (painting, part) in parts.filter(|(_, part)| part.enabled) {
            let owner = Thing::Item(part.id);
            let (place, drawing) = (self.place_on(layer, painting, part, moment), self.drawing(owner, moment));
            let Some((place, drawing)) = place.zip(drawing) else { continue };
            let shown = self.painted_part(owner, moment);
            let strokes = self.strokes(&drawing, shown, scale * place.determinant().abs().sqrt());
            all.extend(strokes.into_iter().map(|s| (s, place)));
        }
        let ink = bounds(all.iter().map(|(s, place)| (s, *place)));
        // Another painting on the layer needs something to lie on.
        let has_more = || self.effects_on(layer, moment).into_iter().any(is_paint).then_some(Rect::ZERO);
        Some((Pieces::Strokes(all), ink.or_else(has_more)?))
    }

    /// While he paints on this layer, all of the drawing is seen.
    pub(crate) fn is_at_work_on(&self, strokes: Thing) -> bool {
        let project = self.eval.project();
        let holder = if let Thing::Item(id) = strokes { project.holder(id) } else { None };
        let layer = self.at_work.and_then(|id| project.layer(id));
        let paints = |i: &Item| project.painting_of(i).is_some_and(|p| Some(Thing::Mask(p.id)) == holder);
        layer.is_some_and(|l| l.items.of(Family::Effect).iter().any(paints))
    }
}
