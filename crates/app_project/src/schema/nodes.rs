//! The nodes that are not effects, each described once. Every effect is a node too, by itself.
//!
//! What flows between them follows one number logic: black is 0, white is 1, on is 1 and 100 % is 1, so everything may
//! go into everything. The values here say how they take a picture: see `ParamSpec::per_pixel`.

use super::effects::{AMOUNT, BLEND, EFFECTS};
use super::{DefaultValue, ItemSpec, ParamSpec, Shown, Unit};
use crate::ThingKind;

/// A number without an end: what comes from a wire is not held back.
const fn plain(key: &'static str, default: f64) -> ParamSpec {
    ParamSpec::number(key, default).feel(0.004, 0.05, 3)
}

const fn share(key: &'static str, default: f64) -> ParamSpec {
    plain(key, default).range(0.0, 1.0)
}

/// Blender's Math node.
#[rustfmt::skip]
pub const MATH: &[&str] = &[
    "add", "subtract", "multiply", "divide", "power", "logarithm", "sqrt", "absolute", "exponent", "minimum", "maximum",
    "less_than", "greater_than", "sign", "round", "floor", "ceil", "fraction", "modulo", "snap", "sine", "cosine",
    "tangent",
];
pub const COMPARE: &[&str] = &["less_than", "less_equal", "greater_than", "greater_equal", "equal", "not_equal"];
pub const LOGIC: &[&str] = &["and", "or", "not", "xor", "xnor", "nand", "nor", "nimply", "imply"];

/// The kinds of film an Output can make: only what the app can really write. `app_media::FilmKind` has the same.
#[rustfmt::skip]
pub const FILM_KINDS: &[&str] =
    &["prores_422_proxy", "prores_422_lt", "prores_422", "prores_422_hq", "prores_4444", "prores_4444_xq"];
const WITH_ALPHA: &[&str] = &["prores_4444", "prores_4444_xq"];
/// `source` = as the comp has it.
pub const FILM_RATES: &[&str] = &["source", "23.976", "24", "25", "29.97", "30", "50", "59.94", "60"];

/// How a picture is put on a canvas of another size.
const FRAME_FIT: ParamSpec = ParamSpec::choice("frame_fit", &["fit", "fill", "stretch", "original"], "fit").setting();

const fn canvas(key: &'static str) -> ParamSpec {
    ParamSpec::new(key, DefaultValue::Pair(1920.0, 1080.0))
        .range(16.0, 16384.0)
        .unit(Unit::Pixels)
        .feel(1.0, 10.0, 0)
        .setting()
}

const fn film_frame(key: &'static str, default: f64) -> ParamSpec {
    plain(key, default).unit(Unit::Frames).feel(0.2, 5.0, 0).when(Shown::Is("film_range", &["own"])).setting()
}

/// The node that stands for a graph inside another one, and the effect that puts one on a layer. Both point at it with
/// this value.
pub const GRAPH: &str = "graph";

/// A Blend node shows nothing of the top where the base has nothing.
pub(crate) const KEEP_SHAPE: &str = "keep_shape";

macro_rules! node {
    ($key:literal, [$($param:expr),* $(,)?] $(,)?) => {
        ItemSpec { key: $key, category: "node", params: &[$($param),*] }
    };
}

pub static NODES: &[ItemSpec] = &[
    node!("in", []),
    node!("out", []),
    node!("reroute", []),
    node!("frame", []),
    node!("group", [ParamSpec::picker(GRAPH, ThingKind::Graph).hidden()]),
    // Off in those that were made before it came: see `Edit::add_node`.
    node!("blend", [BLEND, AMOUNT, ParamSpec::switch(KEEP_SHAPE, false)]),
    node!(
        "math",
        [
            ParamSpec::choice("math_operation", MATH, "add"),
            plain("math_a", 0.5),
            plain("math_b", 0.5),
            ParamSpec::switch("math_clamp", false),
        ],
    ),
    node!("value", [plain("value", 0.5)]),
    node!("color", [ParamSpec::color("color", [1.0; 4])]),
    node!("switch", [ParamSpec::switch("switch_on", true), plain("when_off", 0.0), plain("when_on", 1.0)]),
    node!(
        "compare",
        [
            ParamSpec::choice("compare_operation", COMPARE, "greater_than"),
            plain("compare_a", 0.0),
            plain("compare_b", 0.0),
            plain("compare_slack", 0.001).at_least(0.0).when(Shown::Is("compare_operation", &["equal", "not_equal"])),
        ],
    ),
    node!(
        "combine_color",
        [
            ParamSpec::choice("color_model", &["rgb", "hsv"], "rgb"),
            share("channel_1", 0.0),
            share("channel_2", 0.0),
            share("channel_3", 0.0),
            share("channel_alpha", 1.0),
        ],
    ),
    node!(
        "separate_color",
        [ParamSpec::choice("color_model", &["rgb", "hsv"], "rgb"), ParamSpec::color("color", [1.0; 4])],
    ),
    node!("scene_time", []),
    node!(
        "noise",
        [
            ParamSpec::number("noise_scale", 5.0).range(0.0, 1000.0).feel(0.03, 1.0, 2),
            ParamSpec::number("noise_detail", 2.0).range(0.0, 12.0).feel(0.02, 1.0, 2),
            share("noise_roughness", 0.5),
            plain("noise_evolution", 0.0).feel(0.01, 0.05, 3),
            plain("noise_seed", 0.0).feel(0.1, 1.0, 0),
        ],
    ),
    node!("average", []),
    node!("coordinates", [ParamSpec::choice("coordinate_unit", &["normalized", "uniform", "pixels"], "normalized")]),
    node!("number_curve", [plain("curve_value", 0.5), ParamSpec::new("number_curve", DefaultValue::StraightCurve)]),
    node!(
        "random",
        [
            plain("random_min", 0.0),
            plain("random_max", 1.0),
            plain("random_id", 0.0).feel(0.1, 1.0, 3),
            plain("random_seed", 0.0).feel(0.1, 1.0, 0),
            ParamSpec::switch("random_each_frame", false),
        ],
    ),
    node!(
        "boolean_math",
        [
            ParamSpec::choice("logic_operation", LOGIC, "and"),
            ParamSpec::switch("logic_a", false).per_pixel(),
            ParamSpec::switch("logic_b", false).per_pixel(),
        ],
    ),
    // Which one is a choice between the lines of its own list, made while the app runs.
    node!("menu_switch", []),
    node!(
        "set_alpha",
        [
            share("alpha_value", 1.0),
            ParamSpec::choice("alpha_from", &["luminance", "alpha"], "luminance"),
            ParamSpec::switch("alpha_invert", false),
            ParamSpec::switch("alpha_keep", true),
        ],
    ),
    node!(
        "image",
        [
            ParamSpec::picker("media", ThingKind::Media),
            ParamSpec::choice("media_fit", &["fit", "fill", "stretch", "original"], "fit"),
            ParamSpec::number("media_start", 0.0).at_least(0.0).feel(0.02, 0.5, 2).whole().when(Shown::Film("media")),
            ParamSpec::number("media_speed", 100.0)
                .range(0.0, 1600.0)
                .unit(Unit::Percent)
                .feel(0.5, 5.0, 0)
                .whole()
                .when(Shown::Film("media")),
            ParamSpec::switch("media_loop", true).when(Shown::Film("media")),
        ],
    ),
    node!("time_offset", [plain("time_offset", -5.0).unit(Unit::Frames).feel(0.1, 5.0, 0).whole()]),
    node!("repeat_in", [ParamSpec::number("repeat_rounds", 3.0).range(0.0, 1000.0).feel(0.05, 1.0, 0).counted()]),
    node!("repeat_out", []),
    node!("comp_source", [ParamSpec::picker("comp", ThingKind::Comp)]),
    node!("resize", [canvas("canvas_size"), FRAME_FIT]),
    node!(
        "file_output",
        [
            ParamSpec::choice("film_kind", FILM_KINDS, "prores_422_hq").setting(),
            ParamSpec::switch("film_alpha", true).when(Shown::Is("film_kind", WITH_ALPHA)).setting(),
            // `auto` = Rec.709. HDR is never chosen for him.
            ParamSpec::choice(
                "color_profile",
                &["auto", "rec709", "display_p3", "rec2020", "rec2100_pq", "rec2100_hlg"],
                "auto",
            )
            .setting(),
            ParamSpec::choice("film_size", &["source", "own"], "source").apart().setting(),
            canvas("canvas_size").when(Shown::Is("film_size", &["own"])),
            FRAME_FIT.when(Shown::Is("film_size", &["own"])),
            ParamSpec::choice("film_rate", FILM_RATES, "source").setting(),
            ParamSpec::choice("film_range", &["source", "own"], "source").setting(),
            // The last one is in the film too.
            film_frame("range_first", 0.0),
            film_frame("range_last", 249.0),
            ParamSpec::switch("film_sound", true).setting(),
            ParamSpec::choice("if_file_exists", &["new_version", "replace"], "new_version").apart().setting(),
            // Empty = the name of the comp, and where films go.
            ParamSpec::new("file_name", DefaultValue::Text("")).hidden().setting(),
            ParamSpec::new("file_folder", DefaultValue::Text("")).hidden().setting(),
        ],
    ),
];

/// Values an effect only has as a node. Map Range works on one number too, when it has no picture.
pub(super) fn extra(kind: &str) -> &'static [ParamSpec] {
    static MAP_RANGE: &[ParamSpec] = &[plain("range_value", 0.5)];
    if kind == "map_range" { MAP_RANGE } else { &[] }
}

/// The effect that puts a graph on a layer. It is not a node: a graph inside a graph is a group.
pub const GRAPH_EFFECT: &str = "effect_nodes";
const NOT_NODES: &[&str] = &[GRAPH_EFFECT, "mask"];

/// Effects that make a picture from nothing, so as nodes they have no picture in.
const FROM_NOTHING: &[&str] = &["gradient", "shape", "checker", "voronoi"];

pub fn makes_picture(kind: &str) -> bool {
    FROM_NOTHING.contains(&kind)
}

/// The effects that are nodes too.
pub fn effect_nodes() -> impl Iterator<Item = &'static ItemSpec> {
    EFFECTS.iter().filter(|e| !NOT_NODES.contains(&e.key))
}

pub(super) fn find(kind: &str) -> Option<&'static ItemSpec> {
    NODES.iter().find(|n| n.key == kind).or_else(|| effect_nodes().find(|e| e.key == kind))
}
