//! Effects, each described once. The same line gives the effect on a layer, the node, the rows in Properties and the
//! timeline, and the entry in search. How it is drawn is in the engine, found by `key`.

use super::transform::BLEND_MODES;
use super::{ItemSpec, ParamSpec, Unit};

/// Every effect has these, after its own.
pub static COMMON: &[ParamSpec] = &[
    ParamSpec::choice("blend", BLEND_MODES, "normal"),
    ParamSpec::number("amount", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0),
];

pub static EFFECTS: &[ItemSpec] = &[ItemSpec {
    key: "gaussian_blur",
    category: "blur",
    params: &[
        ParamSpec::number("radius", 10.0).range(0.0, 2000.0).unit(Unit::Pixels).feel(0.5, 10.0, 1),
        ParamSpec::choice("dimensions", &["both", "horizontal", "vertical"], "both"),
        ParamSpec::choice("edges", &["extend", "mirror", "transparent"], "extend"),
        ParamSpec::switch("clip", true),
        ParamSpec::switch("blur_alpha", true),
        ParamSpec::switch("linear_light", true),
    ],
}];
