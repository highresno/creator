//! What is drawn once in a comp and shared by effects: a mask, and a painting, which is a mask that is laid on in its
//! colours.

use crate::{Item, Items, LayerId, MaskId, Name, ParamSet, Project, Thing, Value};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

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

impl Mask {
    /// The code name of what it is, which its number is counted by.
    pub fn code(&self) -> &'static str {
        if self.paints { "painting" } else { "mask" }
    }

    /// Every set of values in it: its own and those of its shapes.
    pub(crate) fn param_sets_mut(&mut self) -> impl Iterator<Item = &mut ParamSet> {
        std::iter::once(&mut self.params).chain(self.items.all_mut().map(|(_, i)| &mut i.params))
    }
}

impl Project {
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
