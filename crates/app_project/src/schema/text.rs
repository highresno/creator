//! The values of a text layer, of a paint layer, and what moves letters. The logic is in `app_text` and `app_paint`.

use super::shapes::JOINS;
use super::{DefaultValue, ItemSpec, ParamSpec, Shown, Unit};
use Shown::{Any, Is, Used};

const fn number(key: &'static str, default: f64) -> ParamSpec {
    ParamSpec::number(key, default).feel(0.5, 5.0, 1)
}
const fn pixels(key: &'static str, default: f64) -> ParamSpec {
    number(key, default).unit(Unit::Pixels).feel(0.5, 10.0, 1)
}
const fn percent(key: &'static str, default: f64) -> ParamSpec {
    number(key, default).unit(Unit::Percent)
}

/// A font's axis as a value: `axis_wght`. What it is comes from the font (`Project::specs`).
pub const AXIS: &str = "axis_";
/// Where in the list the axes go.
pub const TEXT_AXES_AFTER: &str = "font_size";
pub const ANIMATOR_AXES_AFTER: &str = "line_height";

const STROKED: Shown = Used("stroke_width");

/// `per_letter` = a part of the text can have its own.
pub static TEXT: &[ParamSpec] = &[
    ParamSpec::new("text", DefaultValue::NoStyledText).not_keyable(),
    ParamSpec::new("font", DefaultValue::BuiltInFont).not_keyable().per_letter(),
    number("font_size", 200.0).unit(Unit::Pixels).range(1.0, 1e4).feel(1.0, 10.0, 1).per_letter(),
    ParamSpec::color("text_color", [1.0; 4]).per_letter().apart(),
    number("stroke_width", 0.0).unit(Unit::Pixels).range(0.0, 1000.0).feel(0.2, 1.0, 1).per_letter(),
    ParamSpec::color("text_stroke", [0.0, 0.0, 0.0, 1.0]).when(STROKED).per_letter(),
    ParamSpec::choice("stroke_side", &["outside", "center", "inside"], "outside").when(STROKED),
    ParamSpec::choice("stroke_join", JOINS, "round").when(STROKED),
    ParamSpec::choice("align", &["left", "center", "right", "justify"], "left").apart(),
    number("tracking", 0.0).feel(1.0, 10.0, 0).per_letter(),
    percent("line_height", 110.0).at_least(0.0).feel(0.5, 10.0, 1),
    percent("word_spacing", 0.0),
    pixels("baseline", 0.0).per_letter(),
    pixels("paragraph_spacing", 0.0),
    // In the middle of a point there is no side to go in from.
    pixels("indent", 0.0)
        .counts_when(Any(&[Is("align", &["left", "right", "justify"]), Is("box", &["auto", "fixed", "shrink"])])),
    ParamSpec::choice("box", &["point", "auto", "fixed", "shrink"], "point").apart(),
    pixels("box_width", 1000.0).at_least(1.0).feel(1.0, 10.0, 1).when(Is("box", &["auto", "fixed", "shrink"])),
    pixels("box_height", 400.0).at_least(1.0).feel(1.0, 10.0, 1).when(Is("box", &["fixed", "shrink"])),
    ParamSpec::choice("box_align", &["top", "middle", "bottom"], "top").when(Is("box", &["fixed", "shrink"])),
    ParamSpec::choice("letter_case", &["normal", "upper", "lower", "small"], "normal").per_letter().apart(),
    ParamSpec::choice("script", &["normal", "super", "sub"], "normal").per_letter(),
    ParamSpec::switch("kerning", true).per_letter(),
    ParamSpec::switch("ligatures", true).per_letter(),
    ParamSpec::new("features", DefaultValue::NoTags).not_keyable().per_letter(),
];

/// How much of the drawing is there, strokes in the order they were painted. The drawing's own keys are the drawings in
/// time; each holds until the next.
pub static PAINT: &[ParamSpec] = &[
    percent("start", 0.0).range(0.0, 100.0).feel(0.5, 5.0, 0),
    percent("end", 100.0).range(0.0, 100.0).feel(0.5, 5.0, 0),
    ParamSpec::new("drawing", DefaultValue::NoDrawing).hidden(),
];

const STAGGER: Shown = Is("timing", &["stagger"]);
const RANGE: Shown = Is("timing", &["range"]);
const WAVE: Shown = Is("timing", &["wave"]);
const SWINGS: Shown = Is("timing", &["wave", "wiggle"]);
const TURNS: Shown = Any(&[Used("scale_on"), Used("rotation_on"), Used("skew_on")]);

const fn moves(key: &'static str) -> ParamSpec {
    ParamSpec::switch(key, false).hidden()
}

/// Every animator has this, after its own.
pub static ANIMATOR_COMMON: &[ParamSpec] =
    &[ParamSpec::number("amount", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0)];

const ACCENT: [f64; 4] = [185.0 / 255.0, 165.0 / 255.0, 246.0 / 255.0, 1.0];

/// First what changes, each with a switch that says if the animator has it; then when it happens to which letter.
/// Moving, turning, tracking and blur add up; scale multiplies; colours, opacity and axes go from one to the other.
pub static ANIMATORS: &[ItemSpec] = &[ItemSpec {
    key: "letters",
    category: "text",
    params: &[
        moves("position_on"),
        ParamSpec::new("position", DefaultValue::Pair(0.0, 0.0))
            .unit(Unit::Pixels)
            .feel(1.0, 10.0, 1)
            .moves_by("position_linked")
            .when(Used("position_on")),
        ParamSpec::link("position_linked", false),
        moves("scale_on"),
        ParamSpec::new("scale", DefaultValue::Pair(100.0, 100.0))
            .range(-1e5, 1e5)
            .unit(Unit::Percent)
            .feel(0.5, 5.0, 1)
            .grows_by("scale_linked")
            .when(Used("scale_on")),
        ParamSpec::link("scale_linked", true),
        moves("rotation_on"),
        number("rotation", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(Used("rotation_on")),
        moves("skew_on"),
        number("skew", 0.0).unit(Unit::Degrees).range(-85.0, 85.0).when(Used("skew_on")),
        moves("opacity_on"),
        percent("opacity", 100.0).range(0.0, 100.0).feel(0.5, 5.0, 0).when(Used("opacity_on")),
        moves("blur_on"),
        number("blur", 0.0).unit(Unit::Pixels).range(0.0, 1000.0).when(Used("blur_on")),
        moves("clip_to_box_on"),
        ParamSpec::switch("clip_to_box", true).when(Used("clip_to_box_on")),
        moves("fill_color_on"),
        ParamSpec::color("fill_color", ACCENT).when(Used("fill_color_on")),
        moves("stroke_width_on"),
        number("stroke_width", 0.0).unit(Unit::Pixels).range(0.0, 1000.0).when(Used("stroke_width_on")),
        moves("stroke_color_on"),
        ParamSpec::color("stroke_color", ACCENT).when(Used("stroke_color_on")),
        moves("tracking_on"),
        number("tracking", 0.0).feel(2.0, 10.0, 0).when(Used("tracking_on")),
        moves("line_height_on"),
        percent("line_height", 0.0).when(Used("line_height_on")),
        ParamSpec::choice("timing", &["stagger", "range", "wave", "wiggle"], "stagger"),
        ParamSpec::choice("direction", &["in", "out", "both"], "in").when(STAGGER),
        ParamSpec::choice("unit", &["letter", "word", "line", "all"], "letter"),
        ParamSpec::choice("order", &["forward", "backward", "center", "edges", "random"], "forward"),
        number("delay", 2.0).unit(Unit::Frames).range(0.0, 1e4).feel(0.1, 1.0, 1).when(STAGGER),
        ParamSpec::choice("delay_is", &["each", "total"], "each").when(STAGGER),
        number("duration", 15.0).unit(Unit::Frames).range(0.0, 1e4).feel(0.2, 5.0, 1).when(STAGGER),
        number("time_shift", 0.0).unit(Unit::Frames).feel(0.2, 5.0, 1).when(STAGGER),
        ParamSpec::choice("ease", &["linear", "out", "in", "both", "overshoot", "spring", "bounce"], "out")
            .when(STAGGER),
        percent("ease_strength", 50.0).range(0.0, 100.0).feel(0.5, 5.0, 0).when(STAGGER),
        percent("start", 0.0).range(0.0, 100.0).when(RANGE),
        percent("end", 100.0).range(0.0, 100.0).when(RANGE),
        percent("range_shift", 0.0).range(-1000.0, 1000.0).when(RANGE),
        percent("softness", 0.0).range(0.0, 100.0).feel(0.5, 5.0, 0).when(RANGE),
        number("speed", 1.0).unit(Unit::PerSecond).range(-100.0, 100.0).feel(0.02, 0.5, 2).when(SWINGS),
        number("wave_length", 8.0).range(0.1, 1e4).feel(0.05, 1.0, 1).when(WAVE),
        number("phase", 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1).when(WAVE),
        number("seed", 1.0)
            .range(0.0, 9999.0)
            .feel(0.1, 1.0, 0)
            .counted()
            .when(Any(&[Is("order", &["random"]), Is("timing", &["wiggle"])])),
        ParamSpec::new("anchor", DefaultValue::Pair(50.0, 50.0))
            .unit(Unit::Percent)
            .range(-1e4, 1e4)
            .feel(0.5, 5.0, 1)
            .moves_by("anchor_linked")
            .when(TURNS),
        ParamSpec::link("anchor_linked", false),
        ParamSpec::switch("keep_spacing", false).when(Shown::HasAxes),
    ],
}];
