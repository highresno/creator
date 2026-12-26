//! What parameters exist. One description per parameter, read by the fields in every panel, the timeline, Nodes,
//! search, the file and the engine. Give a value its true range here and it gets the right control everywhere.

mod effects;
mod flare;
mod grade;
mod nodes;
mod param;
mod shapes;
mod shown;
mod survey;
mod text;
mod trace;
mod transform;

use crate::{Family, LayerKind};

pub use flare::{FLARE_LIGHT, Glass, LENS_FLARE, REFLECTION, ReflectionKey, ReflectionValue};
pub(crate) use nodes::KEEP_SHAPE;
pub use nodes::{
    COMPARE, CROP_SHAPES, FILM_KINDS, FILM_RATES, GRAPH, GRAPH_EFFECT, LOGIC, MATH, categories, effect_nodes,
    makes_picture, place_in_category,
};
pub use param::{Choices, Control, DefaultValue, KNOWN_AXES, ParamSpec, Sizes, Tie, Unit, axis_spec};
pub(crate) use shapes::COMBINE_IN_A_MASK;
pub use shown::Shown;
pub use survey::{SURVEY_LENGTH, SURVEYED};
pub use text::{ANIMATOR_AXES_AFTER, AXIS, TEXT, TEXT_AXES_AFTER};
pub(crate) use trace::OF_AN_AREA;
pub use trace::{LEAVE_OUT, MOTION, SPOT, TRACED};
pub use transform::{
    BLEND_GROUPS, BLEND_MODES, CAMERA, DEPTH, FADE, FOCUS_ON, IN_SPACE, LOOK_AT, SOLID, TRANSFORM, VOLUME,
};

/// A kind of effect, shape, animator or node, described once.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemSpec {
    /// Code name: stable for ever, it is in the project files.
    pub key: &'static str,
    /// Where it stands in the lists it is added from. Of a node or an effect: one of `categories`.
    pub category: &'static str,
    pub params: &'static [ParamSpec],
}

/// The table of a family, and the parameters each of its kinds has after its own.
fn table(family: Family) -> (&'static [ItemSpec], &'static [ParamSpec]) {
    match family {
        Family::Effect => (effects::EFFECTS, effects::COMMON),
        Family::Shape => (shapes::SHAPES, &[]),
        Family::Animator => (text::ANIMATORS, text::ANIMATOR_COMMON),
        Family::Node => (nodes::NODES, &[]),
    }
}

/// The kinds of a family. Effects are nodes too: those are in `effect_nodes`.
pub fn items(family: Family) -> &'static [ItemSpec] {
    table(family).0
}

pub fn item(family: Family, kind: &str) -> Option<&'static ItemSpec> {
    if family == Family::Node { nodes::find(kind) } else { items(family).iter().find(|i| i.key == kind) }
}

/// The parameters of a part: its own, then the ones all of its family have. (A few effects have only their own.) Values
/// that are made while the app runs (the inputs of a graph) are not here: ask `Project::specs`.
pub fn item_params(family: Family, spec: &'static ItemSpec) -> impl Iterator<Item = &'static ParamSpec> {
    let extra = if family == Family::Node { nodes::extra(spec.key) } else { &[] };
    let as_node = family == Family::Node && !nodes::is_own(spec.key);
    let common = match family {
        Family::Effect | Family::Node if effects::WITHOUT_COMMON.contains(&spec.key) => &[],
        Family::Node if as_node => effects::COMMON,
        _ => table(family).1,
    };
    // An effect is the same in a graph, but a mask lies in a comp and a graph does not.
    let fits = move |s: &&ParamSpec| !as_node || !s.key.starts_with("mask");
    extra.iter().chain(spec.params).chain(common.iter().filter(fits))
}

/// Where the word for a kind is in `app_labels`: `effect.gaussian_blur` also when it is a node.
pub fn label_key(family: Family, kind: &str) -> String {
    let as_effect = family == Family::Node && !nodes::NODES.iter().any(|n| n.key == kind);
    format!("{}.{kind}", if as_effect { Family::Effect } else { family }.code())
}

pub use grade::{GRADE, MIXED, MIXER, SECTIONS, WHEELS, section};

pub use effects::{CINE_BARS, CLEAN_MATTE, DENOISE, FIRST, ON_FILMS, PIN_TRACE, VIGNETTE, main_value};

/// The parameters of a layer itself, in the order Properties shows them.
pub fn layer_params(kind: &LayerKind) -> impl Iterator<Item = &'static ParamSpec> + use<> {
    let (transform, sound, own): (&[_], &[_], &[_]) = match kind {
        LayerKind::Audio { .. } => (&[], VOLUME, &[]),
        LayerKind::Video { .. } | LayerKind::Comp { .. } => (TRANSFORM, VOLUME, &[]),
        LayerKind::Solid => (TRANSFORM, &[], SOLID),
        LayerKind::Text => (TRANSFORM, &[], text::TEXT),
        LayerKind::Image { .. } | LayerKind::Empty | LayerKind::Adjustment | LayerKind::Vector | LayerKind::Paint => {
            (TRANSFORM, &[], &[])
        }
        LayerKind::Camera => (&[], &[], CAMERA),
        LayerKind::Trace => (&[], &[], trace::TRACE),
        LayerKind::Survey => (&[], &[], survey::SURVEY),
    };
    let is_flat = *kind == LayerKind::Adjustment;
    // What a solid is made of stands right under its opacity.
    let first = if *kind == LayerKind::Solid { FADE } else { 0 };
    let (fade, place) = transform.split_at(first);
    let (early, late) = if first == 0 { (&[][..], own) } else { (own, &[][..]) };
    let place = place.iter().filter(move |s| !is_flat || !DEPTH.contains(&&*s.key));
    fade.iter().chain(early).chain(place).chain(sound).chain(late)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_description_accepts_its_own_default_and_no_key_is_used_twice() {
        let sizes = Sizes { layer: [100.0, 50.0], ..Sizes::of_comp([1920.0, 1080.0]) };
        let mut groups: Vec<Vec<_>> = LayerKind::plain().iter().map(|k| layer_params(k).collect()).collect();
        groups.push(layer_params(&LayerKind::Trace).collect());
        groups.push(layer_params(&LayerKind::Survey).collect());
        groups.push(TRANSFORM.iter().chain(VOLUME).collect());
        for family in Family::ALL {
            groups.extend(items(family).iter().map(|i| item_params(family, i).collect()));
        }
        groups.extend(effect_nodes().map(|i| item_params(Family::Node, i).collect()));
        for group in groups {
            let mut seen = std::collections::BTreeSet::new();
            for spec in &group {
                for (key, wanted) in spec.shown.asks().into_iter().chain(spec.counts.asks()) {
                    let asked = group.iter().find(|s| s.key == key);
                    let asked = asked.unwrap_or_else(|| panic!("{} is shown by {key}, which is not there", spec.key));
                    assert!(wanted.iter().all(|w| asked.choices.has(w)), "{} waits for a choice {key} lacks", spec.key);
                }
                assert!(seen.insert(&spec.key), "{} is used twice", spec.key);
                if spec.control() == Control::NumberPair && !spec.hidden {
                    let (link, _) = spec.linked_by.unwrap_or_else(|| panic!("{} has no link button", spec.key));
                    let switch = group.iter().find(|s| s.key == link);
                    assert!(switch.is_some_and(|s| s.hidden && s.control() == Control::Switch), "{link}");
                }
                let default = spec.default_value(sizes);
                assert_eq!(spec.accept(&default), Some(default), "{}", spec.key);
            }
        }
    }
}
