//! The values of Lens Flare, and those he gives to one of its reflections.

use super::{DefaultValue, ItemSpec, ParamSpec, Shown, Unit};
use crate::{Name, ThingKind, Value};
pub use app_lens::Glass;
use app_lens::{Lens, Pair};

pub const LENS_FLARE: &str = "lens_flare";
/// The place of the lamp in its layer.
pub const FLARE_LIGHT: &str = "flare_light";

const GLASS: &[&str] = &["gauss", "sonnar", "heliar"];
const FOLLOWS: Shown = Shown::Points("flare_follow");

const fn percent(key: &'static str, default: f64) -> ParamSpec {
    ParamSpec::number(key, default).unit(Unit::Percent).feel(0.5, 5.0, 0)
}

/// 100 % = as in a real lens.
const fn much(key: &'static str) -> ParamSpec {
    percent(key, 100.0).at_least(0.0)
}

const fn share(key: &'static str, default: f64) -> ParamSpec {
    percent(key, default).range(0.0, 100.0)
}

pub(super) const SPEC: ItemSpec = ItemSpec {
    key: LENS_FLARE,
    category: "generate",
    params: &[
        // Up to the left, as far out as the sun often stands.
        ParamSpec::new(FLARE_LIGHT, DefaultValue::OfLayer(-0.2, -0.25))
            .unit(Unit::Pixels)
            .feel(0.5, 10.0, 1)
            .moves_by("flare_light_linked")
            .when(Shown::PointsNowhere("flare_follow")),
        ParamSpec::link("flare_light_linked", false),
        ParamSpec::picker("flare_follow", ThingKind::Layer),
        ParamSpec::switch("flare_far", false).when(FOLLOWS),
        much("flare_strength"),
        much("flare_size").at_least(1.0),
        ParamSpec::color("flare_color", [1.0, 0.95, 0.88, 1.0]),
        share("flare_flicker", 0.0),
        ParamSpec::switch("flare_behind", true).apart(),
        ParamSpec::switch("flare_by_film", false),
        share("flare_film_level", 80.0).range(1.0, 100.0).when(Shown::Used("flare_by_film")),
        ParamSpec::choice("flare_glass", GLASS, "gauss").apart(),
        ParamSpec::switch("flare_anamorphic", false),
        ParamSpec::number("flare_stop", 8.0).range(1.4, 22.0).feel(0.05, 1.0, 1),
        ParamSpec::number("flare_blades", 9.0).range(5.0, 12.0).feel(0.03, 1.0, 0).counted(),
        share("flare_roundness", 20.0),
        share("flare_coating", 40.0),
        ParamSpec::number("flare_coating_color", 520.0).range(420.0, 640.0).unit(Unit::Nanometers).feel(0.5, 10.0, 0),
        much("flare_reflections").apart(),
        much("flare_star"),
        much("flare_haze"),
        share("flare_dust", 25.0),
    ],
};

/// The values of one reflection begin with this. They are made when he changes one, and belong to the lens it is in.
pub const REFLECTION: &str = "reflection.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReflectionValue {
    Strength,
    Color,
    Hidden,
}

impl ReflectionValue {
    pub const ALL: [Self; 3] = [Self::Strength, Self::Color, Self::Hidden];

    fn code(self) -> &'static str {
        match self {
            Self::Strength => "strength",
            Self::Color => "color",
            Self::Hidden => "hidden",
        }
    }
}

/// `reflection.gauss_wide.3-7.strength`: the lens, the two surfaces, and what is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReflectionKey {
    pub glass: Glass,
    pub is_squeezed: bool,
    pub pair: Pair,
    pub value: ReflectionValue,
}

const SQUEEZED: &str = "_wide";

impl ReflectionKey {
    /// `None` = there is no such reflection.
    pub fn read(key: &str) -> Option<Self> {
        let mut parts = key.strip_prefix(REFLECTION)?.split('.');
        let (lens, pair, value) = (parts.next()?, parts.next()?, parts.next()?);
        let (glass, is_squeezed) = lens.strip_suffix(SQUEEZED).map_or((lens, false), |glass| (glass, true));
        let glass = Glass::from_code(glass)?;
        let (front, behind) = pair.split_once('-')?;
        let pair = Pair(front.parse().ok()?, behind.parse().ok()?);
        let value = ReflectionValue::ALL.into_iter().find(|v| v.code() == value)?;
        let is_there = parts.next().is_none() && Lens::of(glass, is_squeezed).has(pair);
        let found = Self { glass, is_squeezed, pair, value };
        // Written in one way only.
        (is_there && found.key() == key).then_some(found)
    }

    pub fn key(&self) -> String {
        let (Pair(front, behind), squeezed) = (self.pair, if self.is_squeezed { SQUEEZED } else { "" });
        format!("{REFLECTION}{}{squeezed}.{front}-{behind}.{}", self.glass.code(), self.value.code())
    }

    pub fn spec(&self) -> ParamSpec {
        // Those of several can stand under each other in the timeline.
        let name = |kind: &str| Some(Name::Numbered { kind: kind.into(), number: self.pair.number() });
        let (spec, kind) = match self.value {
            ReflectionValue::Strength => (much(""), "reflection_strength"),
            ReflectionValue::Color => {
                (ParamSpec::new("", DefaultValue::Own(Value::Color([1.0; 4]))), "reflection_color")
            }
            ReflectionValue::Hidden => {
                (ParamSpec::new("", DefaultValue::Own(Value::Bool(false))).not_keyable(), "reflection_hidden")
            }
        };
        ParamSpec { key: self.key().into(), name: name(kind), apart: self.value == ReflectionValue::Strength, ..spec }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reflection_is_read_as_it_was_written_and_nothing_else_is_one() {
        for value in ReflectionValue::ALL {
            let key = ReflectionKey { glass: Glass::Sonnar, is_squeezed: true, pair: Pair(3, 9), value };
            assert_eq!(ReflectionKey::read(&key.key()), Some(key));
            assert_eq!(key.spec().key, key.key());
        }
        assert_eq!(GLASS, Glass::ALL.map(Glass::code));
        for wrong in ["reflection.gauss.3-99.strength", "reflection.gauss.4-3.color", "reflection.gauss.03-4.color"] {
            assert_eq!(ReflectionKey::read(wrong), None, "{wrong}");
        }
    }
}
