//! The two things that are drawn once and shared by effects: a mask, which cuts, and a painting, which is laid on in its
//! colours. They are made, linked, copied and moved by the same code; here is all that tells them apart.

use crate::App;
use app_geom::Mat3;
use app_project::{
    Address, CompId, Edit, EditError, Eval, Family, Item, ItemId, Key, Layer, LayerId, LayerKind, Mask, MaskId, Moment,
    Name, Project, Thing, Value,
};
use app_time::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawnKind {
    Mask,
    Painting,
}

impl DrawnKind {
    pub fn of(mask: &Mask) -> Self {
        if mask.paints { Self::Painting } else { Self::Mask }
    }

    /// The effect that is about nothing else.
    pub fn effect(self) -> &'static str {
        match self {
            Self::Mask => "mask",
            Self::Painting => "paint",
        }
    }

    /// The value of an effect that points at one.
    pub fn param(self) -> &'static str {
        match self {
            Self::Mask => "mask",
            Self::Painting => "painting",
        }
    }

    pub fn from_param(param: &str) -> Option<Self> {
        [Self::Mask, Self::Painting].into_iter().find(|kind| kind.param() == param)
    }

    /// The one an effect uses.
    pub fn used_by(self, project: &Project, effect: &Item) -> Option<MaskId> {
        let used = if self == Self::Mask { project.mask_of(effect) } else { project.painting_of(effect) };
        Some(used?.id)
    }

    pub fn all_in(self, project: &Project, comp: CompId) -> impl Iterator<Item = &Mask> {
        let masks = project.comp(comp).into_iter().flat_map(|c| c.masks());
        masks.map(|m| &**m).filter(move |m| Self::of(m) == self)
    }
}

impl App {
    /// The picked effect of this kind on a layer that uses none yet: a drawing goes into that one.
    pub(crate) fn empty_effect(&self, kind: DrawnKind, layer: LayerId) -> Option<ItemId> {
        let project = self.store.project();
        let effects = project.items(Thing::Layer(layer)).map_or(&[][..], |i| i.of(Family::Effect));
        let mut picked = effects.iter().filter(|e| self.session.parts.contains(&e.id));
        picked.find(|e| e.kind.as_str() == kind.effect() && kind.used_by(project, e).is_none()).map(|e| e.id)
    }

    /// The effect that gets a mask from what he draws now: the picked one, when it can have one and has none yet.
    pub(crate) fn unmasked_effect(&self, layer: LayerId) -> Option<ItemId> {
        let project = self.store.project();
        let effects = project.items(Thing::Layer(layer))?.of(Family::Effect);
        let effect = effects.iter().find(|e| self.session.parts.contains(&e.id))?;
        let can_have = project.spec(&Address::new(Thing::Item(effect.id), DrawnKind::Mask.param())).is_some();
        (can_have && DrawnKind::Mask.used_by(project, effect).is_none()).then_some(effect.id)
    }
}

/// A new mask or painting on a layer, which it follows, and an effect there that uses it: `effect` if it has none yet,
/// else a new one at the end.
pub(crate) fn add_drawn_on(
    e: &mut Edit<'_>,
    kind: DrawnKind,
    layer: LayerId,
    effect: Option<ItemId>,
) -> Result<(MaskId, ItemId), EditError> {
    let comp = e.project().comp_of(Thing::Layer(layer)).ok_or(EditError::Missing("the comp"))?.id;
    let drawn = match kind {
        DrawnKind::Mask => e.add_mask(comp, next_name(e.project(), kind, comp), Some(layer))?,
        DrawnKind::Painting => e.add_painting(comp, next_name(e.project(), kind, comp), Some(layer))?,
    };
    let effect = match effect {
        Some(effect) => effect,
        None => e.add_item(Thing::Layer(layer), Family::Effect, kind.effect())?,
    };
    use_drawn(e, kind, effect, Some(drawn))?;
    Ok((drawn, effect))
}

fn next_name(project: &Project, kind: DrawnKind, comp: CompId) -> Name {
    Name::next(kind.param(), kind.all_in(project, comp).map(|m| &m.name))
}

pub(crate) fn use_drawn(
    e: &mut Edit<'_>,
    kind: DrawnKind,
    effect: ItemId,
    drawn: Option<MaskId>,
) -> Result<(), EditError> {
    let at = Address::new(Thing::Item(effect), kind.param());
    e.change_value(&at, Frame(0), &Value::Ref(drawn.map(Thing::Mask)), false)
}

/// From where strokes are counted, in a mask or a painting, to the comp.
pub(crate) fn place_of_strokes(eval: &Eval<'_>, part: ItemId, now: Moment) -> Mat3 {
    let (owner, project) = (Thing::Item(part), eval.project());
    let holder = if let Some(Thing::Mask(id)) = project.holder(part) { project.mask(id) } else { None };
    let follows = holder.map_or(Mat3::IDENTITY, |h| eval.mask_matrix(h, now));
    let [across, down] = eval.pair(owner, "scale", now);
    follows
        .after(&Mat3::moved(eval.pair(owner, "position", now)))
        .after(&Mat3::rotated(eval.number(owner, "rotation", now)))
        .after(&Mat3::scaled([across / 100.0, down / 100.0]))
}

/// The drawings of a paint layer in time: those that the brush paints when nothing else is picked. They stand on the clip
/// itself, as they are what it shows.
pub fn drawings_on<'p>(project: &'p Project, layer: &Layer) -> &'p [Key] {
    let effects = layer.items.of(Family::Effect).iter().rev().filter(|e| e.enabled && layer.kind == LayerKind::Paint);
    let part = effects.filter_map(|e| project.painting_of(e)).next();
    let part = part.and_then(|p| p.items.of(Family::Shape).iter().rev().find(|i| i.enabled));
    part.and_then(|p| p.params.get("drawing")).map_or(&[], |prop| &prop.keys)
}

/// What a new layer of this kind has from the start: a paint layer is an empty layer with a painting on it.
pub(crate) fn fill_new_layer(e: &mut Edit<'_>, layer: LayerId, kind: &LayerKind) -> Result<(), EditError> {
    if *kind == LayerKind::Paint {
        add_drawn_on(e, DrawnKind::Painting, layer, None)?;
    }
    Ok(())
}
