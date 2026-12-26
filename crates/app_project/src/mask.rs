//! What is drawn once in a comp and shared by effects: a mask, and a painting, which is a mask that is laid on in its
//! colours.

use crate::{Family, Item, Items, LayerId, MaskId, Name, ParamSet, Project, Thing, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// A part of a mask that is found and followed in a film.
pub const CUTOUT: &str = "cutout";
/// What he has put right by hand in what was found, frame by frame. It lies over the cutouts.
pub const FIXES: &str = "fixes";

/// A shape in the comp's own space that cuts or limits things. It is shared: effects point at it with a
/// `Value::Ref`, and feather, invert and the like belong to who uses it, not to the mask.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    pub id: MaskId,
    pub name: Name,
    /// Moves with this layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<LayerId>,
    /// See `Layer::tied_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tied_at: Option<i64>,
    #[serde(default)]
    pub params: ParamSet,
    /// Its shapes, from the bottom up.
    #[serde(default)]
    pub items: Items,
    /// It is a painting: what is in it is laid over a layer in its colours, by a Paint effect. In all else it is as
    /// every other mask.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paints: bool,
}

/// The layer whose film a cutout is found in.
fn film_of(cutout: &Item) -> Option<Thing> {
    if let Some(Value::Ref(film)) = cutout.params.get("layer").map(|p| &p.base) { *film } else { None }
}

impl Mask {
    /// The code name of what it is, which its number is counted by.
    pub fn code(&self) -> &'static str {
        if self.paints { "painting" } else { "mask" }
    }

    /// It is nothing else but one cutout of each film. Then he sees the mask as one thing, and never the list of parts.
    /// After a cut there is one for each half of the clip.
    fn is_only_cutouts(&self) -> bool {
        let is_fixes = |i: &&Item| i.kind.as_str() == FIXES;
        let (fixes, cutouts): (Vec<_>, Vec<_>) = self.items.all().map(|(_, item)| item).partition(is_fixes);
        let films: BTreeSet<_> = cutouts.iter().filter_map(|i| film_of(i)).collect();
        cutouts.iter().all(|i| i.kind.as_str() == CUTOUT) && films.len() == cutouts.len() && fixes.len() < 2
    }

    /// The part he puts right by hand in.
    pub fn fixes(&self) -> Option<&Item> {
        self.items.all().map(|(_, item)| item).find(|i| i.kind.as_str() == FIXES)
    }

    /// Every set of values in it: its own and those of its shapes.
    pub(crate) fn param_sets_mut(&mut self) -> impl Iterator<Item = &mut ParamSet> {
        std::iter::once(&mut self.params).chain(self.items.all_mut().map(|(_, i)| &mut i.params))
    }
}

impl Project {
    /// What a part is to him, by family and kind: an effect with a mask that is only a cutout is the cutout.
    pub fn shown_as<'a>(&'a self, family: Family, item: &'a Item) -> (Family, &'a str) {
        let is_cutout = family == Family::Effect && item.kind.as_str() == "mask" && self.cutout_of(item).is_some();
        if is_cutout { (Family::Shape, CUTOUT) } else { (family, item.kind.as_str()) }
    }

    /// The cutout an effect uses, when its mask is nothing else: that of the layer it is on, if there are more.
    pub fn cutout_of(&self, effect: &Item) -> Option<&Item> {
        self.mask_of(effect).filter(|mask| mask.is_only_cutouts()).and_then(|_| self.cutout_in(effect))
    }

    /// The same, also when there is more in the mask.
    pub fn cutout_in(&self, effect: &Item) -> Option<&Item> {
        let cutouts = || {
            let all = self.mask_of(effect).into_iter().flat_map(|mask| mask.items.all());
            all.map(|(_, item)| item).filter(|i| i.kind.as_str() == CUTOUT)
        };
        let on = self.holder(effect.id);
        cutouts().find(|i| film_of(i) == on).or_else(|| cutouts().next())
    }

    /// The mask an effect uses.
    pub fn mask_of(&self, item: &Item) -> Option<&Arc<Mask>> {
        self.mask_in(item, "mask")
    }

    /// The painting a Paint effect shows.
    pub fn painting_of(&self, item: &Item) -> Option<&Arc<Mask>> {
        self.mask_in(item, "painting")
    }

    fn mask_in(&self, item: &Item, param: &str) -> Option<&Arc<Mask>> {
        match item.params.get(param).map(|p| &p.base) {
            Some(Value::Ref(Some(Thing::Mask(id)))) => self.mask(*id),
            _ => None,
        }
    }
}
