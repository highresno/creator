use super::{DefaultValue, ParamSpec, Shown, Unit};
use crate::ThingKind;
use app_geom::space::USUAL_FOCAL;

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

/// The first of each group, which has a line over it in the list.
pub const BLEND_GROUPS: &[&str] = &["darken", "add", "overlay", "difference", "hue"];

/// Blend mode and opacity first, then where the layer is (prototype: README "Values").
pub static TRANSFORM: &[ParamSpec] = &[
    ParamSpec::choice("blend", BLEND_MODES, "normal"),
    ParamSpec::number("opacity", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0),
    ParamSpec::switch(IN_SPACE, false),
    ParamSpec::new("anchor", DefaultValue::LayerCenter).unit(Unit::Pixels).linked_by("anchor_linked"),
    ParamSpec::switch("anchor_linked", false).hidden(),
    ParamSpec::number("anchor_z", 0.0).unit(Unit::Pixels).when(IS_IN_SPACE),
    ParamSpec::new("position", DefaultValue::CompCenter).unit(Unit::Pixels).linked_by("position_linked"),
    ParamSpec::switch("position_linked", false).hidden(),
    ParamSpec::number("position_z", 0.0).unit(Unit::Pixels).when(IS_IN_SPACE),
    ParamSpec::new("scale", DefaultValue::Pair(100.0, 100.0))
        .range(-1e4, 1e4)
        .unit(Unit::Percent)
        .feel(0.5, 5.0, 1)
        .linked_by("scale_linked"),
    ParamSpec::switch("scale_linked", true).hidden(),
    ParamSpec::number("scale_z", 100.0)
        .range(-1e4, 1e4)
        .unit(Unit::Percent)
        .feel(0.5, 5.0, 1)
        .when(Shown::Spreads(IN_SPACE)),
    ParamSpec::number("rotation", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1),
    ParamSpec::number("rotation_x", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(IS_IN_SPACE),
    ParamSpec::number("rotation_y", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(IS_IN_SPACE),
];

/// The switch that makes a layer stand in space. Off keeps the values below.
pub const IN_SPACE: &str = "three_d";
const IS_IN_SPACE: Shown = Shown::Used(IN_SPACE);

/// What only counts in space. An adjustment layer is always flat and has none of them.
pub const DEPTH: &[&str] = &[IN_SPACE, "anchor_z", "position_z", "scale_z", "rotation_x", "rotation_y"];

/// A camera. It turns by itself, or it looks at a layer and only rolls.
pub static CAMERA: &[ParamSpec] = &[
    ParamSpec::new("position", DefaultValue::CompCenter).unit(Unit::Pixels).linked_by("position_linked"),
    ParamSpec::switch("position_linked", false).hidden(),
    ParamSpec::new("position_z", DefaultValue::ViewDistance(-1.0)).unit(Unit::Pixels),
    ParamSpec::number("rotation_x", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(Shown::PointsNowhere(LOOK_AT)),
    ParamSpec::number("rotation_y", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(Shown::PointsNowhere(LOOK_AT)),
    ParamSpec::number("rotation", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1),
    ParamSpec::number("focal", USUAL_FOCAL).range(1.0, 2000.0).unit(Unit::Millimeters).feel(0.2, 5.0, 1),
    ParamSpec::picker(LOOK_AT, ThingKind::Layer),
    ParamSpec::switch("dof", false),
    ParamSpec::picker(FOCUS_ON, ThingKind::Layer).when(IS_FOCUSED),
    ParamSpec::new("focus", DefaultValue::ViewDistance(1.0))
        .range(1.0, 1e6)
        .unit(Unit::Pixels)
        .feel(2.0, 50.0, 0)
        .when(Shown::All(&[IS_FOCUSED, Shown::PointsNowhere(FOCUS_ON)])),
    ParamSpec::number("dof_amount", 30.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0).when(IS_FOCUSED),
];

/// The layer a camera always faces, and the one that is always sharp.
pub const LOOK_AT: &str = "look_at";
pub const FOCUS_ON: &str = "focus_on";
const IS_FOCUSED: Shown = Shown::Used("dof");

/// So many of them say how the layer lies on what is under it: blend mode and opacity.
pub const FADE: usize = 2;

pub static VOLUME: &[ParamSpec] =
    &[ParamSpec::number("volume", 0.0).range(-60.0, 12.0).unit(Unit::Decibel).feel(0.1, 1.0, 1).when(Shown::Heard)];

pub static SOLID: &[ParamSpec] = &[
    ParamSpec::color("solid_color", [1.0, 1.0, 1.0, 1.0]),
    ParamSpec::new("solid_size", DefaultValue::CompSize)
        .range(1.0, 32768.0)
        .unit(Unit::Pixels)
        .feel(1.0, 10.0, 0)
        .hidden(),
];
