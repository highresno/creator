//! What parameters exist. One description per parameter, read by the fields in every panel, the timeline, Nodes,
//! search, the file and the engine. Give a value its true range here and it gets the right control everywhere.

mod effects;
mod param;
mod transform;

use crate::{Family, LayerKind};

pub use param::{Choices, Control, DefaultValue, ParamSpec, Sizes, Unit};
pub use transform::{BLEND_MODES, SOLID, TRANSFORM, VOLUME};

/// A kind of effect, shape, animator or node, described once.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemSpec {
    /// Code name: stable for ever, it is in the project files.
    pub key: &'static str,
    pub category: &'static str,
    pub params: &'static [ParamSpec],
}

/// The table of a family, and the parameters each of its kinds has after its own.
fn table(family: Family) -> (&'static [ItemSpec], &'static [ParamSpec]) {
    match family {
        Family::Effect => (effects::EFFECTS, effects::COMMON),
        Family::Shape | Family::Animator | Family::Node => (&[], &[]),
    }
}

pub fn items(family: Family) -> &'static [ItemSpec] {
    table(family).0
}

pub fn item(family: Family, kind: &str) -> Option<&'static ItemSpec> {
    items(family).iter().find(|i| i.key == kind)
}

/// The parameters of a part: its own, then the ones all of its family have.
pub fn item_params(family: Family, spec: &'static ItemSpec) -> impl Iterator<Item = &'static ParamSpec> {
    spec.params.iter().chain(table(family).1)
}

/// The parameters of a layer itself, in the order Properties shows them.
pub fn layer_params(kind: &LayerKind) -> impl Iterator<Item = &'static ParamSpec> + use<> {
    let (transform, sound, own): (&[_], &[_], &[_]) = match kind {
        LayerKind::Audio { .. } => (&[], VOLUME, &[]),
        LayerKind::Video { .. } | LayerKind::Comp { .. } => (TRANSFORM, VOLUME, &[]),
        LayerKind::Solid => (TRANSFORM, &[], SOLID),
        LayerKind::Image { .. } | LayerKind::Empty | LayerKind::Adjustment => (TRANSFORM, &[], &[]),
    };
    transform.iter().chain(sound).chain(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_description_accepts_its_own_default_and_no_key_is_used_twice() {
        let sizes = Sizes { comp: [1920.0, 1080.0], layer: [100.0, 50.0] };
        let layer: Vec<_> = TRANSFORM.iter().chain(VOLUME).chain(SOLID).collect();
        let mut groups = vec![layer];
        for family in Family::ALL {
            groups.extend(items(family).iter().map(|i| item_params(family, i).collect()));
        }
        for group in groups {
            let mut seen = std::collections::BTreeSet::new();
            for spec in group {
                assert!(seen.insert(&spec.key), "{} is used twice", spec.key);
                let default = spec.default_value(sizes);
                assert_eq!(spec.accept(&default), Some(default), "{}", spec.key);
            }
        }
    }
}
