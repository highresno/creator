//! The nodes that are not effects, each described once. Every effect is a node too, by itself.
//!
//! What flows between them follows one number logic: black is 0, white is 1, on is 1 and 100 % is 1, so everything may
//! go into everything. The values here say how they take a picture: see `ParamSpec::per_pixel`.

use super::effects::{AMOUNT, BLEND, CLEAN_MATTE, DENOISE, EFFECTS};
use super::flare::LENS_FLARE;
use super::{DefaultValue, GRADE, ItemSpec, ParamSpec, Shown, Unit};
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

/// The kinds of film the app can really write. `app_media::FilmKind` has the same.
#[rustfmt::skip]
pub const FILM_KINDS: &[&str] = &[
    "prores_422_proxy", "prores_422_lt", "prores_422", "prores_422_hq", "prores_4444", "prores_4444_xq",
    "h264", "hevc", "av1",
];
/// Those that are made as small as he wants, on the graphics card.
const SMALL: &[&str] = &["h264", "hevc", "av1"];
const WITH_DEPTH: &[&str] = &["hevc", "av1"];
/// The shapes of a crop: width_height.
pub const CROP_SHAPES: &[&str] = &["16_9", "9_16", "1_1", "4_5", "own"];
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
        .grows_by("canvas_size_linked")
        .setting()
}

const CANVAS_LINKED: ParamSpec = ParamSpec::link("canvas_size_linked", false).setting();

const fn film_frame(key: &'static str, default: f64) -> ParamSpec {
    plain(key, default).unit(Unit::Frames).feel(0.2, 5.0, 0).when(Shown::Is("film_range", &["own"])).setting()
}

/// The node that stands for a graph inside another one, and the effect that puts one on a layer. Both point at it with
/// this value.
pub const GRAPH: &str = "graph";

/// A Blend node shows nothing of the top where the base has nothing.
pub(crate) const KEEP_SHAPE: &str = "keep_shape";

macro_rules! node {
    ($key:literal, $category:literal, [$($param:expr),* $(,)?] $(,)?) => {
        ItemSpec { key: $key, category: $category, params: &[$($param),*] }
    };
}

/// What the list of nodes to add is sorted into, in this order, and the kinds that stand first there. After them come the
/// effects and then the other nodes, as they are described. Every node and every effect is in one of these.
const CATEGORIES: &[(&str, &[&str])] = &[
    ("input", &["in", "comp_source", "media_source", "image"]),
    ("output", &["encode", "film_name", "file_output"]),
    ("color", &["blend"]),
    ("filter", &[]),
    ("key", &[]),
    ("transform", &["crop_frame", "resize", "transform", "crop", "corner_pin", "mirror_tile"]),
    ("generate", &[]),
    ("math", &["math", "map_range", "number_curve", "compare", "boolean_math", "random"]),
    ("utility", &["switch", "menu_switch", "repeat_in"]),
    ("group", &[]),
    ("layout", &["frame"]),
];

/// The categories of what can be added to a graph, in the order they are shown.
pub fn categories() -> impl Iterator<Item = &'static str> {
    CATEGORIES.iter().map(|(category, _)| *category)
}

/// Where this kind stands among the others of its category: the lowest first.
pub fn place_in_category(kind: &str) -> usize {
    let first = CATEGORIES.iter().find_map(|(_, first)| first.iter().position(|k| *k == kind));
    let described = || effect_nodes().chain(NODES).position(|i| i.key == kind).unwrap_or(usize::MAX / 2);
    first.unwrap_or_else(|| CATEGORIES.len() + described())
}

pub static NODES: &[ItemSpec] = &[
    node!("in", "input", []),
    node!("out", "output", []),
    node!("reroute", "layout", []),
    node!("frame", "layout", []),
    node!("group", "group", [ParamSpec::picker(GRAPH, ThingKind::Graph).hidden()]),
    // Off in those that were made before it came: see `Edit::add_node`.
    node!("blend", "color", [BLEND, AMOUNT, ParamSpec::switch(KEEP_SHAPE, false)]),
    node!(
        "math",
        "math",
        [
            ParamSpec::choice("math_operation", MATH, "add"),
            plain("math_a", 0.5),
            plain("math_b", 0.5),
            ParamSpec::switch("math_clamp", false),
        ],
    ),
    node!("value", "input", [plain("value", 0.5)]),
    node!("color", "input", [ParamSpec::color("color", [1.0; 4])]),
    node!("switch", "utility", [ParamSpec::switch("switch_on", true), plain("when_off", 0.0), plain("when_on", 1.0)]),
    node!(
        "compare",
        "math",
        [
            ParamSpec::choice("compare_operation", COMPARE, "greater_than"),
            plain("compare_a", 0.0),
            plain("compare_b", 0.0),
            plain("compare_slack", 0.001).at_least(0.0).when(Shown::Is("compare_operation", &["equal", "not_equal"])),
        ],
    ),
    node!(
        "combine_color",
        "color",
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
        "color",
        [ParamSpec::choice("color_model", &["rgb", "hsv"], "rgb"), ParamSpec::color("color", [1.0; 4])],
    ),
    node!("scene_time", "input", []),
    node!(
        "noise",
        "generate",
        [
            ParamSpec::number("noise_scale", 5.0).range(0.0, 1000.0).feel(0.03, 1.0, 2),
            ParamSpec::number("noise_detail", 2.0).range(0.0, 12.0).feel(0.02, 1.0, 2),
            share("noise_roughness", 0.5),
            plain("noise_evolution", 0.0).feel(0.01, 0.05, 3),
            plain("noise_seed", 0.0).feel(0.1, 1.0, 0),
        ],
    ),
    node!("average", "math", []),
    node!(
        "coordinates",
        "input",
        [ParamSpec::choice("coordinate_unit", &["normalized", "uniform", "pixels"], "normalized")]
    ),
    node!(
        "number_curve",
        "math",
        [plain("curve_value", 0.5), ParamSpec::new("number_curve", DefaultValue::StraightCurve)]
    ),
    node!(
        "random",
        "math",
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
        "math",
        [
            ParamSpec::choice("logic_operation", LOGIC, "and"),
            ParamSpec::switch("logic_a", false).per_pixel(),
            ParamSpec::switch("logic_b", false).per_pixel(),
        ],
    ),
    // Which one is a choice between the lines of its own list, made while the app runs.
    node!("menu_switch", "utility", []),
    node!(
        "set_alpha",
        "key",
        [
            share("alpha_value", 1.0),
            ParamSpec::choice("alpha_from", &["luminance", "alpha"], "luminance"),
            ParamSpec::switch("alpha_invert", false),
            ParamSpec::switch("alpha_keep", true),
        ],
    ),
    node!(
        "image",
        "input",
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
    node!("time_offset", "utility", [plain("time_offset", -5.0).unit(Unit::Frames).feel(0.1, 5.0, 0).whole()]),
    node!(
        "repeat_in",
        "utility",
        [ParamSpec::number("repeat_rounds", 3.0).range(0.0, 1000.0).feel(0.05, 1.0, 0).counted()]
    ),
    node!("repeat_out", "utility", []),
    // What these two show are the lines of a list of his.
    node!("comp_source", "input", []),
    node!("media_source", "input", []),
    node!("resize", "transform", [canvas("canvas_size"), CANVAS_LINKED, FRAME_FIT]),
    node!(
        "crop_frame",
        "transform",
        [
            ParamSpec::choice("crop_shape", CROP_SHAPES, "9_16").setting(),
            canvas("canvas_size").when(Shown::Is("crop_shape", &["own"])),
            CANVAS_LINKED,
            // 0 % is at the left or the top. For all that is cropped, except where he has moved the frame.
            ParamSpec::new("crop_at", DefaultValue::Pair(50.0, 50.0))
                .range(0.0, 100.0)
                .unit(Unit::Percent)
                .feel(0.2, 5.0, 1)
                .moves_by("crop_at_linked")
                .setting(),
            ParamSpec::link("crop_at_linked", false).setting(),
        ],
    ),
    node!(
        "encode",
        "output",
        [
            ParamSpec::choice("film_kind", FILM_KINDS, "prores_422_hq").setting(),
            ParamSpec::choice("bitrate_mode", &["quality", "fixed"], "quality")
                .when(Shown::Is("film_kind", SMALL))
                .setting(),
            ParamSpec::number("film_quality", 75.0)
                .range(0.0, 100.0)
                .feel(0.5, 5.0, 0)
                .whole()
                .when(Shown::All(&[Shown::Is("film_kind", SMALL), Shown::Is("bitrate_mode", &["quality"])]))
                .setting(),
            ParamSpec::number("bitrate", 20.0)
                .range(0.1, 1000.0)
                .unit(Unit::Megabits)
                .feel(0.1, 5.0, 1)
                .whole()
                .when(Shown::All(&[Shown::Is("film_kind", SMALL), Shown::Is("bitrate_mode", &["fixed"])]))
                .setting(),
            ParamSpec::choice("film_depth", &["8", "10"], "10").when(Shown::Is("film_kind", WITH_DEPTH)).setting(),
            ParamSpec::switch("film_alpha", true).when(Shown::Is("film_kind", WITH_ALPHA)).setting(),
            // `auto` = Rec.709. HDR is never chosen for him.
            ParamSpec::choice(
                "color_profile",
                &["auto", "rec709", "display_p3", "rec2020", "rec2100_pq", "rec2100_hlg"],
                "auto",
            )
            .setting(),
            ParamSpec::choice("film_rate", FILM_RATES, "source").apart().setting(),
            ParamSpec::choice("film_range", &["source", "own"], "source").setting(),
            // The last one is in the film too.
            film_frame("range_first", 0.0),
            film_frame("range_last", 249.0),
            ParamSpec::switch("film_sound", true).setting(),
        ],
    ),
    node!("film_name", "output", []),
    node!(
        "file_output",
        "output",
        [
            // Empty = where films go.
            ParamSpec::new("file_folder", DefaultValue::Text("")).unit(Unit::Folder).setting(),
            ParamSpec::choice("if_file_exists", &["new_version", "replace"], "new_version").setting(),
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
const NOT_NODES: &[&str] = &[GRAPH_EFFECT, "mask", "paint", DENOISE, CLEAN_MATTE, GRADE, LENS_FLARE];

/// Effects that make a picture from nothing, so as nodes they have no picture in.
const FROM_NOTHING: &[&str] = &["gradient", "shape", "checker", "voronoi"];

pub fn makes_picture(kind: &str) -> bool {
    FROM_NOTHING.contains(&kind)
}

/// The effects that are nodes too.
pub fn effect_nodes() -> impl Iterator<Item = &'static ItemSpec> {
    EFFECTS.iter().filter(|e| !NOT_NODES.contains(&e.key))
}

/// It is a node only, no effect.
pub(super) fn is_own(kind: &str) -> bool {
    NODES.iter().any(|n| n.key == kind)
}

pub(super) fn find(kind: &str) -> Option<&'static ItemSpec> {
    NODES.iter().find(|n| n.key == kind).or_else(|| effect_nodes().find(|e| e.key == kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_node_is_in_a_category_of_the_list_and_what_stands_first_there_belongs_there() {
        for node in NODES.iter().chain(effect_nodes()) {
            assert!(categories().any(|c| c == node.category), "{}: {} is not in CATEGORIES", node.key, node.category);
        }
        for (category, first) in CATEGORIES {
            for kind in *first {
                assert_eq!(find(kind).map(|n| n.category), Some(*category), "{kind}");
            }
        }
    }
}
