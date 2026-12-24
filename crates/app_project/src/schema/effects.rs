//! Effects, each described once. The same line gives the effect on a layer, the node, the rows in Properties and the
//! timeline, and the entry in search. How it is drawn is in the engine, found by `key`.

use super::nodes::{GRAPH, GRAPH_EFFECT};
use super::transform::BLEND_MODES;
use super::{ItemSpec, ParamSpec, Shown, Unit};
use crate::ThingKind;

pub(super) const BLEND: ParamSpec = ParamSpec::choice("blend", BLEND_MODES, "normal");
pub(super) const AMOUNT: ParamSpec =
    ParamSpec::number("amount", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0);

/// Every effect has these, after its own: how it is laid on, and the mask it works inside.
pub static COMMON: &[ParamSpec] = &[
    BLEND,
    AMOUNT,
    MASK,
    MASK_FEATHER.when(MASKED),
    MASK_EXPAND.when(MASKED),
    MASK_INVERT.when(MASKED),
    MASK_OPACITY.when(MASKED),
];

/// These have only their own values.
pub static WITHOUT_COMMON: &[&str] = &["mask"];

/// The shape belongs to the mask and is shared; how it is used belongs to each that uses it. Sizes are in pixels of the
/// comp, so the edge is equally soft on all layers.
const MASK: ParamSpec = ParamSpec::picker("mask", ThingKind::Mask);
const MASK_FEATHER: ParamSpec =
    ParamSpec::number("mask_feather", 0.0).at_least(0.0).unit(Unit::Pixels).feel(1.0, 5.0, 1);
const MASK_EXPAND: ParamSpec = ParamSpec::number("mask_expand", 0.0).unit(Unit::Pixels).feel(1.0, 5.0, 1);
const MASK_INVERT: ParamSpec = ParamSpec::switch("mask_invert", false);
const MASK_OPACITY: ParamSpec =
    ParamSpec::number("mask_opacity", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0);
const MASKED: Shown = Shown::Points("mask");

pub static EFFECTS: &[ItemSpec] = &[
    // Cuts the layer where it stands in the list: effects after it see the cut layer.
    ItemSpec { key: "mask", category: "mask", params: &[MASK, MASK_FEATHER, MASK_EXPAND, MASK_INVERT, MASK_OPACITY] },
    // The panel and Properties draw the picker of the graph themselves, with its name and its users.
    ItemSpec { key: GRAPH_EFFECT, category: "utility", params: &[ParamSpec::picker(GRAPH, ThingKind::Graph).hidden()] },
    ItemSpec {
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
    },
];
