//! What a vector layer and a mask are made of. All sizes are in pixels of the layer. How an outline is worked out from
//! these is in `app_path`.

use super::{DefaultValue, ItemSpec, ParamSpec, Shown, Unit};
use Shown::{All, Any, Is, Used};

const INKS: &[&str] = &["none", "color", "linear", "radial"];
pub const JOINS: &[&str] = &["miter", "round", "bevel"];
/// `own` = a picture of its own; the others work on the nearest `own` shape below it. In a mask `own` is as `add`.
const COMBINE: ParamSpec = ParamSpec::choice("combine", &["own", "add", "subtract", "intersect", "exclude"], "own");

/// A shape in a mask always works together with the others, so there it can not stand alone.
pub(crate) static COMBINE_IN_A_MASK: ParamSpec =
    ParamSpec::choice("combine", &["add", "subtract", "intersect", "exclude"], "add");

const OWN: Shown = Is("combine", &["own"]);
const FILLED: Shown = All(&[OWN, Is("fill", &["color", "linear", "radial"])]);
const STROKED: Shown = All(&[OWN, Is("stroke", &["color", "linear", "radial"])]);
const GRADED: Shown = Any(&[Is("fill", &["linear", "radial"]), Is("stroke", &["linear", "radial"])]);

const fn number(key: &'static str, default: f64) -> ParamSpec {
    ParamSpec::number(key, default).feel(0.5, 5.0, 1)
}
const fn pixels(key: &'static str, default: f64) -> ParamSpec {
    number(key, default).unit(Unit::Pixels).feel(1.0, 10.0, 1)
}
const fn percent(key: &'static str, default: f64) -> ParamSpec {
    number(key, default).unit(Unit::Percent).range(0.0, 100.0).feel(0.5, 5.0, 0)
}
const fn place(key: &'static str, [x, y]: [f64; 2]) -> ParamSpec {
    ParamSpec::new(key, DefaultValue::Pair(x, y)).unit(Unit::Pixels).feel(1.0, 10.0, 1)
}
/// An end of a gradient's line, in percent of the shape's box, from its middle.
const fn gradient_end(key: &'static str, x: f64) -> ParamSpec {
    ParamSpec::new(key, DefaultValue::Pair(x, 0.0)).unit(Unit::Percent).feel(0.5, 5.0, 1)
}
const fn size() -> ParamSpec {
    ParamSpec::new("size", DefaultValue::Pair(400.0, 400.0))
        .unit(Unit::Pixels)
        .range(0.0, 1e5)
        .feel(1.0, 10.0, 1)
        .grows_by("size_linked")
}
const SCALE: ParamSpec = ParamSpec::new("scale", DefaultValue::Pair(100.0, 100.0))
    .range(-1e4, 1e4)
    .unit(Unit::Percent)
    .feel(0.5, 5.0, 1)
    .grows_by("scale_linked");
const SIZE_LINKED: ParamSpec = ParamSpec::link("size_linked", true);
const POSITION: ParamSpec = place("position", [0.0, 0.0]).moves_by("position_linked").apart();
const POSITION_LINKED: ParamSpec = ParamSpec::link("position_linked", false);
const GRADIENT_START: ParamSpec = gradient_end("gradient_start", -50.0).moves_by("gradient_start_linked").apart();
const GRADIENT_START_LINKED: ParamSpec = ParamSpec::link("gradient_start_linked", false);
const GRADIENT_END: ParamSpec = gradient_end("gradient_end", 50.0).moves_by("gradient_end_linked");
const GRADIENT_END_LINKED: ParamSpec = ParamSpec::link("gradient_end_linked", false);
const SCALE_LINKED: ParamSpec = ParamSpec::link("scale_linked", true);
const ROTATION: ParamSpec = ParamSpec::number("rotation", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1);
const WHITE: [f64; 4] = [1.0; 4];

pub static SHAPES: &[ItemSpec] = &[
    ItemSpec {
        key: "outline",
        category: "vector",
        params: &[
            ParamSpec::choice("form", &["rectangle", "ellipse", "polygon", "star", "path"], "rectangle"),
            ParamSpec::new("path", DefaultValue::NoPath).when(Is("form", &["path"])),
            size().when(Is("form", &["rectangle", "ellipse", "polygon", "star"])),
            SIZE_LINKED,
            number("points", 5.0).range(3.0, 100.0).feel(0.05, 1.0, 0).counted().when(Is("form", &["polygon", "star"])),
            percent("inner_radius", 50.0).when(Is("form", &["star"])),
            pixels("corner_radius", 0.0).at_least(0.0).when(Is("form", &["rectangle", "polygon", "star", "path"])),
            COMBINE,
            ParamSpec::choice("fill", INKS, "color").when(OWN).apart(),
            ParamSpec::color("fill_color", WHITE).when(All(&[OWN, Is("fill", &["color"])])),
            ParamSpec::new("fill_gradient", DefaultValue::BlackToWhite)
                .when(All(&[OWN, Is("fill", &["linear", "radial"])])),
            percent("fill_opacity", 100.0).when(FILLED),
            ParamSpec::choice("stroke", INKS, "none").when(OWN).apart(),
            ParamSpec::color("stroke_color", WHITE).when(All(&[OWN, Is("stroke", &["color"])])),
            ParamSpec::new("stroke_gradient", DefaultValue::BlackToWhite)
                .when(All(&[OWN, Is("stroke", &["linear", "radial"])])),
            number("stroke_width", 10.0).unit(Unit::Pixels).range(0.0, 1e4).feel(0.2, 1.0, 1).when(STROKED),
            ParamSpec::choice("stroke_side", &["center", "inside", "outside"], "center").when(STROKED),
            ParamSpec::choice("stroke_join", JOINS, "miter").when(STROKED),
            ParamSpec::choice("stroke_cap", &["butt", "round", "square"], "butt").when(STROKED),
            pixels("dash", 0.0).at_least(0.0).feel(0.5, 5.0, 1).when(STROKED),
            pixels("dash_gap", 0.0).at_least(0.0).feel(0.5, 5.0, 1).when(STROKED),
            pixels("dash_shift", 0.0).feel(0.5, 5.0, 1).when(STROKED),
            GRADIENT_START.when(All(&[OWN, GRADED])),
            GRADIENT_START_LINKED,
            GRADIENT_END.when(All(&[OWN, GRADED])),
            GRADIENT_END_LINKED,
            POSITION,
            POSITION_LINKED,
            SCALE,
            SCALE_LINKED,
            ROTATION,
            percent("opacity", 100.0),
            ParamSpec::switch("offset_on", false).hidden(),
            pixels("offset_distance", 20.0).feel(0.5, 5.0, 1).when(Used("offset_on")),
            ParamSpec::choice("offset_join", JOINS, "round").when(Used("offset_on")),
            ParamSpec::switch("trim_on", false).hidden(),
            percent("trim_start", 0.0).when(Used("trim_on")),
            percent("trim_end", 100.0).when(Used("trim_on")),
            number("trim_shift", 0.0).unit(Unit::Percent).when(Used("trim_on")),
            ParamSpec::switch("repeat_on", false).hidden(),
            number("repeat_copies", 3.0).range(0.0, 1000.0).feel(0.05, 1.0, 0).counted().when(Used("repeat_on")),
            place("repeat_position", [100.0, 0.0]).moves_by("repeat_position_linked").when(Used("repeat_on")),
            ParamSpec::link("repeat_position_linked", false),
            number("repeat_rotation", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(Used("repeat_on")),
            number("repeat_scale", 100.0).unit(Unit::Percent).range(-1e4, 1e4).when(Used("repeat_on")),
            percent("repeat_opacity", 100.0).when(Used("repeat_on")),
        ],
    },
    // The rest are only in masks: they have no outline.
    ItemSpec {
        key: "gradient",
        category: "mask",
        params: &[
            ParamSpec::choice("gradient_type", &["linear", "radial"], "linear"),
            size(),
            SIZE_LINKED,
            COMBINE,
            GRADIENT_START,
            GRADIENT_START_LINKED,
            GRADIENT_END,
            GRADIENT_END_LINKED,
            POSITION,
            POSITION_LINKED,
            SCALE,
            SCALE_LINKED,
            ROTATION,
            percent("opacity", 100.0),
        ],
    },
    ItemSpec {
        key: "strokes",
        category: "mask",
        params: &[
            // Its keys are the drawings in time; each holds until the next. Start and end say how much of the one that
            // shows is there, strokes in the order they were painted.
            ParamSpec::new("drawing", DefaultValue::NoDrawing).hidden(),
            percent("start", 0.0),
            percent("end", 100.0),
            COMBINE,
            POSITION,
            POSITION_LINKED,
            SCALE,
            SCALE_LINKED,
            ROTATION,
            percent("opacity", 100.0),
        ],
    },
    ItemSpec {
        key: "matte",
        category: "mask",
        params: &[
            ParamSpec::picker("layer", crate::ThingKind::Layer),
            ParamSpec::choice("matte_from", &["alpha", "brightness"], "alpha"),
            COMBINE,
            percent("opacity", 100.0),
        ],
    },
    // A place of his own on what is followed through a film. Only on a trace.
    ItemSpec { key: super::SPOT, category: "trace", params: &[POSITION, POSITION_LINKED] },
    // Found and followed in a film from where he has painted on it.
    ItemSpec {
        key: "cutout",
        category: "mask",
        params: &[
            ParamSpec::picker("layer", crate::ThingKind::Layer),
            ParamSpec::new("hints", DefaultValue::NoHints).not_keyable().hidden(),
            ParamSpec::choice("cutout_edge", &["hair", "soft", "sharp"], "hair").not_keyable(),
            ParamSpec::switch("frozen", false).not_keyable(),
            COMBINE,
            percent("opacity", 100.0),
        ],
    },
    // Painted right into what was found. Its drawings are as those of strokes, and each is there for the frames he has
    // put right.
    ItemSpec {
        key: "fixes",
        category: "mask",
        params: &[
            ParamSpec::new("drawing", DefaultValue::NoDrawing).hidden(),
            COMBINE,
            POSITION.hidden(),
            SCALE.hidden(),
            ROTATION.hidden(),
            percent("opacity", 100.0),
        ],
    },
];
