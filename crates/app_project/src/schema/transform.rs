use super::{DefaultValue, ParamSpec, Unit};

/// After Effects' blend modes in After Effects' order, one group per line. The ONE list for layers, effects and nodes.
#[rustfmt::skip]
pub const BLEND_MODES: &[&str] = &[
    "normal",
    "darken", "multiply", "color_burn", "linear_burn", "darker_color",
    "add", "lighten", "screen", "color_dodge", "lighter_color",
    "overlay", "soft_light", "hard_light", "linear_light", "vivid_light", "pin_light", "hard_mix",
    "difference", "exclusion", "subtract", "divide",
    "hue", "saturation", "color", "luminosity",
];

/// Blend mode and opacity first, then where the layer is (prototype: README "Values").
pub static TRANSFORM: &[ParamSpec] = &[
    ParamSpec::choice("blend", BLEND_MODES, "normal"),
    ParamSpec::number("opacity", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0),
    ParamSpec::new("anchor", DefaultValue::LayerCenter).unit(Unit::Pixels).linked_by("anchor_linked"),
    ParamSpec::switch("anchor_linked", false).hidden(),
    ParamSpec::new("position", DefaultValue::CompCenter).unit(Unit::Pixels).linked_by("position_linked"),
    ParamSpec::switch("position_linked", false).hidden(),
    ParamSpec::new("scale", DefaultValue::Pair(100.0, 100.0))
        .range(-1e4, 1e4)
        .unit(Unit::Percent)
        .feel(0.5, 5.0, 1)
        .linked_by("scale_linked"),
    ParamSpec::switch("scale_linked", true).hidden(),
    ParamSpec::number("rotation", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1),
];

/// So many of them say how the layer lies on what is under it: blend mode and opacity.
pub const FADE: usize = 2;

pub static VOLUME: &[ParamSpec] =
    &[ParamSpec::number("volume", 0.0).range(-60.0, 12.0).unit(Unit::Decibel).feel(0.1, 1.0, 1)];

pub static SOLID: &[ParamSpec] = &[
    ParamSpec::color("solid_color", [1.0, 1.0, 1.0, 1.0]),
    ParamSpec::new("solid_size", DefaultValue::CompSize)
        .range(1.0, 32768.0)
        .unit(Unit::Pixels)
        .feel(1.0, 10.0, 0)
        .hidden(),
];
