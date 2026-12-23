//! What parameters exist. One description per parameter, read by the fields in every panel, the timeline, Nodes,
//! search, the file and the engine. Give a value its true range here and it gets the right control everywhere.

mod effects;
mod transform;

use crate::{LayerKind, Value};

pub use effects::{COMMON as EFFECT_COMMON, EFFECTS, EffectSpec, effect};
pub use transform::{BLEND_MODES, SOLID, TRANSFORM, VOLUME};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    None,
    Pixels,
    Percent,
    Degrees,
    Decibel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefaultValue {
    Bool(bool),
    Number(f64),
    Pair(f64, f64),
    Color([f64; 4]),
    Choice(&'static str),
    Text(&'static str),
    /// The middle of the comp.
    CompCenter,
    /// The size of the comp.
    CompSize,
    /// The middle of the layer's own picture.
    LayerCenter,
}

/// The sizes a default may depend on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    pub comp: [f64; 2],
    pub layer: [f64; 2],
}

/// The control a value gets. Never chosen per value: it follows from the range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Switch,
    Slider,
    NumberField,
    NumberPair,
    Color,
    Dropdown,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    /// Code name: stable for ever, it is in the project files. What Magnus sees is in `app_labels`.
    pub key: &'static str,
    pub default: DefaultValue,
    pub unit: Unit,
    /// The true range: where the value stops having an effect. `None` = no end.
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// How much one pixel of dragging changes it.
    pub drag: f64,
    /// Ctrl while dragging goes in these steps.
    pub snap: f64,
    pub decimals: u8,
    /// The choices, by code name, for `DefaultValue::Choice`.
    pub choices: &'static [&'static str],
    pub keyable: bool,
    /// Has a link button between its two numbers, stored in the switch with this key.
    pub linked_by: Option<&'static str>,
    /// Belongs to another value (such as the link switch), so it gets no row of its own.
    pub hidden: bool,
}

impl ParamSpec {
    const fn new(key: &'static str, default: DefaultValue) -> Self {
        Self {
            key,
            default,
            unit: Unit::None,
            min: None,
            max: None,
            drag: 1.0,
            snap: 10.0,
            decimals: 1,
            choices: &[],
            keyable: true,
            linked_by: None,
            hidden: false,
        }
    }

    pub const fn number(key: &'static str, default: f64) -> Self {
        Self::new(key, DefaultValue::Number(default))
    }

    pub const fn pair(key: &'static str, default: DefaultValue) -> Self {
        Self::new(key, default)
    }

    pub const fn color(key: &'static str, default: [f64; 4]) -> Self {
        Self::new(key, DefaultValue::Color(default))
    }

    pub const fn switch(key: &'static str, default: bool) -> Self {
        Self { keyable: false, ..Self::new(key, DefaultValue::Bool(default)) }
    }

    pub const fn choice(key: &'static str, choices: &'static [&'static str], default: &'static str) -> Self {
        Self { choices, keyable: false, ..Self::new(key, DefaultValue::Choice(default)) }
    }

    pub const fn text(key: &'static str) -> Self {
        Self { keyable: false, ..Self::new(key, DefaultValue::Text("")) }
    }

    pub const fn unit(self, unit: Unit) -> Self {
        Self { unit, ..self }
    }

    pub const fn range(self, min: f64, max: f64) -> Self {
        Self { min: Some(min), max: Some(max), ..self }
    }

    pub const fn at_least(self, min: f64) -> Self {
        Self { min: Some(min), ..self }
    }

    pub const fn feel(self, drag: f64, snap: f64, decimals: u8) -> Self {
        Self { drag, snap, decimals, ..self }
    }

    pub const fn linked_by(self, key: &'static str) -> Self {
        Self { linked_by: Some(key), ..self }
    }

    pub const fn hidden(self) -> Self {
        Self { hidden: true, ..self }
    }

    pub fn default_value(&self, sizes: Sizes) -> Value {
        let half = |[w, h]: [f64; 2]| Value::Pair([w / 2.0, h / 2.0]);
        match self.default {
            DefaultValue::Bool(b) => Value::Bool(b),
            DefaultValue::Number(n) => Value::Number(n),
            DefaultValue::Pair(x, y) => Value::Pair([x, y]),
            DefaultValue::Color(c) => Value::Color(c),
            DefaultValue::Choice(c) => Value::choice(c),
            DefaultValue::Text(t) => Value::Text(t.into()),
            DefaultValue::CompCenter => half(sizes.comp),
            DefaultValue::CompSize => Value::Pair(sizes.comp),
            DefaultValue::LayerCenter => half(sizes.layer),
        }
    }

    pub fn control(&self) -> Control {
        match self.default {
            DefaultValue::Bool(_) => Control::Switch,
            DefaultValue::Color(_) => Control::Color,
            DefaultValue::Choice(_) => Control::Dropdown,
            DefaultValue::Text(_) => Control::Text,
            DefaultValue::Pair(..) | DefaultValue::CompCenter | DefaultValue::CompSize | DefaultValue::LayerCenter => {
                Control::NumberPair
            }
            DefaultValue::Number(_) => match (self.min, self.max) {
                (Some(min), Some(max)) if max - min <= 256.0 => Control::Slider,
                _ => Control::NumberField,
            },
        }
    }

    /// The nearest value this parameter can really have. `None` when it is of the wrong kind, not a real number,
    /// or a choice that does not exist.
    pub fn accept(&self, value: &Value) -> Option<Value> {
        let sizes = Sizes { comp: [0.0; 2], layer: [0.0; 2] };
        if !value.same_kind(&self.default_value(sizes)) || !value.is_finite() {
            return None;
        }
        if let Value::Choice(c) = value {
            return self.choices.contains(&c.as_ref()).then(|| value.clone());
        }
        let low = self.min.unwrap_or(f64::MIN);
        let high = self.max.unwrap_or(f64::MAX);
        Some(value.map(|_, n| n.max(low).min(high)))
    }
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

/// The parameters of an effect: its own, then the ones every effect has.
pub fn effect_params(spec: &'static EffectSpec) -> impl Iterator<Item = &'static ParamSpec> {
    spec.params.iter().chain(EFFECT_COMMON)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_decides_the_control() {
        assert_eq!(ParamSpec::number("a", 0.0).range(0.0, 100.0).control(), Control::Slider);
        assert_eq!(ParamSpec::number("a", 0.0).range(-1e4, 1e4).control(), Control::NumberField);
        assert_eq!(ParamSpec::number("a", 0.0).at_least(0.0).control(), Control::NumberField);
    }

    #[test]
    fn values_are_kept_inside_the_range_and_of_the_right_kind() {
        let opacity = ParamSpec::number("opacity", 100.0).range(0.0, 100.0);
        assert_eq!(opacity.accept(&Value::Number(140.0)), Some(Value::Number(100.0)));
        assert_eq!(opacity.accept(&Value::Number(f64::NAN)), None);
        assert_eq!(opacity.accept(&Value::Bool(true)), None);
        let blend = ParamSpec::choice("blend", &["normal", "add"], "normal");
        assert_eq!(blend.accept(&Value::choice("nope")), None);
    }

    #[test]
    fn every_description_accepts_its_own_default_and_no_key_is_used_twice() {
        let sizes = Sizes { comp: [1920.0, 1080.0], layer: [100.0, 50.0] };
        let layer: Vec<_> = TRANSFORM.iter().chain(VOLUME).chain(SOLID).collect();
        let mut groups = vec![layer];
        groups.extend(EFFECTS.iter().map(|e| effect_params(e).collect()));
        for group in groups {
            let mut seen = std::collections::BTreeSet::new();
            for spec in group {
                assert!(seen.insert(spec.key), "{} is used twice", spec.key);
                let default = spec.default_value(sizes);
                assert_eq!(spec.accept(&default), Some(default), "{}", spec.key);
            }
        }
    }
}
