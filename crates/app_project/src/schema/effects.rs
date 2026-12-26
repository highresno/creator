//! Effects, each described once. The same line gives the effect on a layer, the node, the rows in Properties and the
//! timeline, and the entry in search. How it is drawn is in the engine, found by `key`.

use super::nodes::{GRAPH, GRAPH_EFFECT};
use super::transform::BLEND_MODES;
use super::{DefaultValue, ItemSpec, ParamSpec, Shown, Unit};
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

/// These have only their own values. Transform moves the whole picture, and half a move is a double picture.
pub static WITHOUT_COMMON: &[&str] = &["mask", "transform"];

/// Bars over and under the picture, or beside it. They belong to the frame of the comp, not to the layer they are on.
pub const CINE_BARS: &str = "cine_bars";
pub const VIGNETTE: &str = "vignette";
pub const DENOISE: &str = "denoise";
/// Cleans what is seen of a layer. It also gets the layer as it is without anything cutting it.
pub const CLEAN_MATTE: &str = "clean_matte";

/// These stand before all others in the list of a layer, wherever they are put.
pub static FIRST: &[&str] = &[DENOISE];

/// The track that Corner Pin lays its layer on.
pub const PIN_TRACE: &str = "pin_trace";

/// These only do something on a film.
pub static ON_FILMS: &[&str] = &[DENOISE];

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

// ---------- the sorts of values effects are made of ----------

/// A share of something, 0 to 1. Black is 0 and white is 1, as everywhere.
const fn part(key: &'static str, default: f64) -> ParamSpec {
    level(key, default).range(0.0, 1.0)
}

/// How bright something is: black 0, white 1, and more is possible.
const fn level(key: &'static str, default: f64) -> ParamSpec {
    ParamSpec::number(key, default).feel(0.004, 0.05, 3)
}

pub(super) const fn percent(key: &'static str, default: f64, min: f64, max: f64) -> ParamSpec {
    ParamSpec::number(key, default).range(min, max).unit(Unit::Percent).feel(0.5, 5.0, 0)
}

const fn pixels(key: &'static str, default: f64) -> ParamSpec {
    in_pixels(ParamSpec::number(key, default))
}

/// Across and down.
const fn pixel_pair(key: &'static str, default: f64) -> ParamSpec {
    in_pixels(ParamSpec::new(key, DefaultValue::Pair(default, default)))
}

const fn in_pixels(spec: ParamSpec) -> ParamSpec {
    spec.unit(Unit::Pixels).feel(0.5, 10.0, 1)
}

const fn degrees(key: &'static str) -> ParamSpec {
    ParamSpec::number(key, 0.0).unit(Unit::Degrees).feel(0.5, 15.0, 1)
}

/// How many. Whole numbers.
const fn count(key: &'static str, default: f64, drag: f64) -> ParamSpec {
    ParamSpec::number(key, default).feel(drag, 1.0, 0).counted()
}

/// As on a layer.
const fn moving(key: &'static str, link: &'static str) -> ParamSpec {
    ParamSpec::new(key, DefaultValue::Pair(0.0, 0.0)).unit(Unit::Pixels).moves_by(link)
}

/// From the middle of the layer.
const CENTER: ParamSpec = pixel_pair("center", 0.0).moves_by("center_linked");
const CENTER_LINKED: ParamSpec = ParamSpec::link("center_linked", false);
const ROTATION: ParamSpec = degrees("rotation");
const RAMP: ParamSpec = ParamSpec::new("ramp", DefaultValue::BlackToWhite);
const RAMP_BETWEEN: ParamSpec = ParamSpec::choice("ramp_between", &["linear", "smooth", "constant"], "linear");
const KEY_BALANCE: ParamSpec = part("key_balance", 0.5);
/// What a blur does where the layer ends. On an adjustment layer: where the comp ends.
const CLIP: ParamSpec = ParamSpec::switch("clip", true);
/// Not cut there, the blur runs on until there is nothing left of it.
const EDGES: ParamSpec = edges("extend").counts_when(Shown::Used("clip"));
/// The shapes of a film: width_height, or how many times as wide as high.
const BARS_FORMATS: &[&str] = &["2_39", "2_35", "2_00", "1_85", "16_9", "4_3", "1_1", "9_16", "own"];
const BARS_OWN: Shown = Shown::Is("bars_format", &["own"]);
/// No tint.
const GREY: [f64; 4] = [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0];
const WHITE: [f64; 4] = [1.0; 4];
const BLACK: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
/// There is a picture behind the edge to look for hair and colours in.
const BY_ALPHA: Shown = Shown::Is("matte_from", &["alpha"]);
const SCREEN_GREEN: [f64; 4] = [0.0, 177.0 / 255.0, 64.0 / 255.0, 1.0];

/// What lies outside the picture when an effect reaches there.
const fn edges(default: &'static str) -> ParamSpec {
    ParamSpec::choice("edges", &["extend", "mirror", "transparent"], default)
}

/// The one value that says how much of it there is: `blur 80` in a search means this one.
const MAIN: &[(&str, &str)] = &[
    ("denoise", "denoise_strength"),
    ("gaussian_blur", "radius"),
    ("directional_blur", "length"),
    ("radial_blur", "strength"),
    ("lens_blur", "radius"),
    ("sharpen", "sharpen_strength"),
    ("glow", "radius"),
    ("lens_flare", "flare_strength"),
    ("hue_saturation", "hue"),
    ("exposure", "exposure"),
    (super::GRADE, "exposure"),
    ("brightness_contrast", "brightness"),
    ("white_balance", "temperature"),
    ("posterize", "steps"),
    ("chroma_key", "key_gain"),
    ("luma_key", "luma_low"),
    ("spill_suppressor", "spill_strength"),
    (CLEAN_MATTE, "matte_clean"),
    ("shrink_grow_matte", "matte_size"),
    ("displace", "displace_strength"),
    ("lens_distortion", "lens_bend"),
    ("lens_straighten", "straight_bend"),
    ("mirror_tile", "tiles"),
    ("pixelate", "pixel_size"),
    ("crop", "crop_left"),
    (CINE_BARS, "bars_amount"),
    (VIGNETTE, "vignette"),
    ("gradient", "ramp_size"),
    ("shape", "shape_size"),
    ("checker", "check_size"),
    ("voronoi", "cell_scale"),
    ("grain", "grain_strength"),
];

/// See [`MAIN`]. Of an effect, also when it is a node.
pub fn main_value(kind: &str) -> Option<&'static ParamSpec> {
    let (_, key) = MAIN.iter().find(|(k, _)| *k == kind)?;
    EFFECTS.iter().find(|e| e.key == kind)?.params.iter().find(|p| p.key == *key)
}

pub static EFFECTS: &[ItemSpec] = &[
    // Cuts the layer where it stands in the list: effects after it see the cut layer.
    ItemSpec {
        key: "mask",
        category: "mask",
        params: &[
            MASK,
            MASK_FEATHER.when(MASKED),
            MASK_EXPAND.when(MASKED),
            MASK_INVERT.when(MASKED),
            MASK_OPACITY.when(MASKED),
        ],
    },
    // What he has painted, laid over the layer where it stands in the list.
    ItemSpec { key: "paint", category: "generate", params: &[ParamSpec::picker("painting", ThingKind::Painting)] },
    // The panel and Properties draw the picker of the graph themselves, with its name and its users.
    ItemSpec { key: GRAPH_EFFECT, category: "utility", params: &[ParamSpec::picker(GRAPH, ThingKind::Graph).hidden()] },
    // Works on what the camera wrote, so it is always the first and only on a film: see `FIRST`.
    ItemSpec {
        key: DENOISE,
        category: "filter",
        params: &[
            percent("denoise_strength", 100.0, 0.0, 200.0),
            percent("denoise_color", 100.0, 0.0, 200.0),
            percent("denoise_detail", 50.0, 0.0, 100.0),
            count("denoise_frames", 2.0, 0.02).range(0.0, 4.0),
        ],
    },
    // ---------- blur ----------
    ItemSpec {
        key: "gaussian_blur",
        category: "filter",
        params: &[
            pixels("radius", 10.0).range(0.0, 2000.0),
            ParamSpec::choice("dimensions", &["both", "horizontal", "vertical"], "both"),
            EDGES,
            CLIP,
            ParamSpec::switch("blur_alpha", true),
            ParamSpec::switch("linear_light", true),
        ],
    },
    ItemSpec {
        key: "directional_blur",
        category: "filter",
        params: &[pixels("length", 50.0).range(0.0, 2000.0), degrees("angle"), EDGES, CLIP],
    },
    ItemSpec {
        key: "radial_blur",
        category: "filter",
        params: &[
            ParamSpec::choice("radial_type", &["zoom", "spin"], "zoom"),
            percent("strength", 20.0, 0.0, 100.0),
            CENTER,
            CENTER_LINKED,
            EDGES,
            CLIP,
        ],
    },
    ItemSpec {
        key: "lens_blur",
        category: "filter",
        params: &[
            pixels("radius", 20.0).range(0.0, 500.0),
            count("blades", 0.0, 0.05).range(0.0, 12.0),
            ROTATION,
            ParamSpec::number("highlights", 0.0).range(0.0, 20.0).feel(0.05, 1.0, 1),
            EDGES,
            CLIP,
        ],
    },
    ItemSpec {
        key: "sharpen",
        category: "filter",
        params: &[
            percent("sharpen_strength", 100.0, 0.0, 1000.0),
            pixels("radius", 2.0).range(0.0, 500.0),
            part("sharpen_threshold", 0.0),
        ],
    },
    // ---------- light ----------
    ItemSpec {
        key: "glow",
        category: "filter",
        params: &[
            part("threshold", 0.7),
            part("softness", 0.1),
            pixels("radius", 80.0).range(0.0, 2000.0),
            ParamSpec::number("intensity", 1.0).range(0.0, 20.0).feel(0.02, 0.5, 2),
            ParamSpec::color("glow_color", WHITE),
        ],
    },
    // ---------- color ----------
    ItemSpec { key: "curves", category: "color", params: &[ParamSpec::new("curves", DefaultValue::StraightCurves)] },
    super::grade::EFFECT,
    ItemSpec { key: "gradient_map", category: "color", params: &[RAMP, RAMP_BETWEEN] },
    ItemSpec {
        key: "map_range",
        category: "math",
        params: &[
            level("from_min", 0.0),
            level("from_max", 1.0),
            level("to_min", 0.0),
            level("to_max", 1.0),
            ParamSpec::choice("range_between", &["linear", "stepped", "smooth", "smoother"], "linear"),
            count("steps", 4.0, 0.1).range(1.0, 256.0).when(Shown::Is("range_between", &["stepped"])),
            ParamSpec::switch("clamp", true),
        ],
    },
    ItemSpec {
        key: "hue_saturation",
        category: "color",
        params: &[
            degrees("hue").around(-180.0, 180.0),
            percent("saturation", 100.0, 0.0, 400.0),
            percent("vibrance", 0.0, -100.0, 100.0),
            percent("lightness", 0.0, -100.0, 100.0),
        ],
    },
    ItemSpec {
        key: "exposure",
        category: "color",
        params: &[
            ParamSpec::number("exposure", 0.0).range(-20.0, 20.0).feel(0.02, 0.5, 2),
            level("exposure_offset", 0.0).range(-1.0, 1.0),
            ParamSpec::number("exposure_gamma", 1.0).range(0.01, 10.0).feel(0.01, 0.1, 2),
        ],
    },
    ItemSpec {
        key: "brightness_contrast",
        category: "color",
        params: &[percent("brightness", 0.0, -100.0, 100.0), percent("contrast", 0.0, -100.0, 100.0)],
    },
    ItemSpec {
        key: "color_balance",
        category: "color",
        params: &[
            level("lift", 0.0).range(-1.0, 1.0),
            ParamSpec::color("lift_color", GREY),
            ParamSpec::number("gamma", 1.0).range(0.01, 4.0).feel(0.004, 0.1, 2),
            ParamSpec::color("gamma_color", GREY),
            ParamSpec::number("gain", 1.0).range(0.0, 4.0).feel(0.004, 0.1, 2),
            ParamSpec::color("gain_color", GREY),
        ],
    },
    ItemSpec {
        key: "white_balance",
        category: "color",
        params: &[percent("temperature", 0.0, -100.0, 100.0), percent("tint", 0.0, -100.0, 100.0)],
    },
    ItemSpec {
        key: "invert",
        category: "color",
        params: &[ParamSpec::switch("invert_color", true), ParamSpec::switch("invert_alpha", false)],
    },
    ItemSpec { key: "posterize", category: "color", params: &[count("steps", 6.0, 0.1).range(2.0, 256.0)] },
    // ---------- keying ----------
    ItemSpec {
        key: "chroma_key",
        category: "key",
        params: &[
            ParamSpec::color("key_color", SCREEN_GREEN),
            percent("key_gain", 100.0, 0.0, 400.0),
            KEY_BALANCE,
            part("key_black", 0.0),
            part("key_white", 1.0),
            percent("despill", 100.0, 0.0, 100.0),
            ParamSpec::choice("key_view", &["result", "matte"], "result"),
        ],
    },
    ItemSpec {
        key: "luma_key",
        category: "key",
        params: &[part("luma_low", 0.1), part("luma_high", 0.3), ParamSpec::switch("luma_invert", false)],
    },
    ItemSpec {
        key: "spill_suppressor",
        category: "key",
        params: &[
            ParamSpec::choice("spill_color", &["red", "green", "blue"], "green"),
            percent("spill_strength", 100.0, 0.0, 100.0),
            KEY_BALANCE,
        ],
    },
    ItemSpec {
        key: "shrink_grow_matte",
        category: "key",
        params: &[
            pixels("matte_size", -2.0).range(-500.0, 500.0).feel(0.1, 1.0, 1),
            pixels("matte_feather", 0.0).range(0.0, 500.0).feel(0.1, 1.0, 1),
        ],
    },
    // Every value that changes something begins at 0. By brightness it then only takes the black out.
    ItemSpec {
        key: CLEAN_MATTE,
        category: "key",
        params: &[
            ParamSpec::choice("matte_from", &["alpha", "brightness"], "alpha"),
            pixels("matte_clean", 0.0).range(0.0, 50.0).feel(0.1, 1.0, 1),
            pixels("matte_hair", 0.0).range(0.0, 100.0).feel(0.1, 1.0, 1).when(BY_ALPHA),
            // `model` = found by a model before it is needed. Until then `quick` shows.
            ParamSpec::choice("matte_hair_by", &["quick", "model"], "quick").when(BY_ALPHA),
            percent("matte_contrast", 0.0, 0.0, 100.0),
            pixels("matte_size", 0.0).range(-100.0, 100.0).feel(0.1, 1.0, 1),
            pixels("matte_feather", 0.0).range(0.0, 100.0).feel(0.1, 1.0, 1),
            percent("matte_steady", 0.0, 0.0, 100.0),
            percent("matte_edge_color", 0.0, 0.0, 100.0).when(BY_ALPHA),
            ParamSpec::choice("key_view", &["result", "matte"], "result"),
        ],
    },
    // ---------- distort ----------
    ItemSpec {
        key: "displace",
        category: "transform",
        params: &[
            pixel_pair("displace_strength", 40.0)
                .range(-2000.0, 2000.0)
                .per_pixel()
                .grows_by("displace_strength_linked"),
            ParamSpec::link("displace_strength_linked", true),
            pixels("displace_size", 300.0).range(1.0, 10_000.0),
            level("displace_evolution", 0.0).feel(0.01, 0.05, 3),
            edges("transparent"),
        ],
    },
    // How far each corner is moved.
    ItemSpec {
        key: "corner_pin",
        category: "transform",
        params: &[
            pixel_pair("pin_top_left", 0.0).moves_by("pin_top_left_linked"),
            ParamSpec::link("pin_top_left_linked", false),
            pixel_pair("pin_top_right", 0.0).moves_by("pin_top_right_linked"),
            ParamSpec::link("pin_top_right_linked", false),
            pixel_pair("pin_bottom_left", 0.0).moves_by("pin_bottom_left_linked"),
            ParamSpec::link("pin_bottom_left_linked", false),
            pixel_pair("pin_bottom_right", 0.0).moves_by("pin_bottom_right_linked"),
            ParamSpec::link("pin_bottom_right_linked", false),
            // The corners go to those of its surface, and what is written above is added.
            ParamSpec::picker(PIN_TRACE, ThingKind::Trace),
        ],
    },
    ItemSpec {
        key: "lens_distortion",
        category: "transform",
        params: &[
            percent("lens_bend", 30.0, -100.0, 100.0),
            percent("lens_dispersion", 0.0, 0.0, 100.0),
            ParamSpec::switch("lens_fill", false),
            edges("transparent"),
        ],
    },
    // How much farther out than on a straight picture the film has it at the corner: by the square of how far from the
    // middle, and by the fourth power. A camera that is worked out from a film says both, so they may be fine.
    ItemSpec {
        key: "lens_straighten",
        category: "transform",
        params: &[
            percent("straight_bend", 0.0, -100.0, 100.0).feel(0.05, 0.5, 2),
            percent("straight_edge", 0.0, -100.0, 100.0).feel(0.05, 0.5, 2),
            edges("transparent"),
        ],
    },
    ItemSpec {
        key: "mirror_tile",
        category: "transform",
        params: &[
            ParamSpec::new("tiles", DefaultValue::Pair(2.0, 2.0))
                .range(0.01, 100.0)
                .feel(0.02, 1.0, 2)
                .grows_by("tiles_linked"),
            ParamSpec::link("tiles_linked", true),
            ParamSpec::new("tile_offset", DefaultValue::Pair(0.0, 0.0))
                .unit(Unit::Percent)
                .feel(0.5, 5.0, 0)
                .moves_by("tile_offset_linked"),
            ParamSpec::link("tile_offset_linked", false),
            ParamSpec::switch("tile_mirror", true),
        ],
    },
    ItemSpec { key: "pixelate", category: "filter", params: &[pixels("pixel_size", 40.0).range(1.0, 2000.0)] },
    ItemSpec {
        key: "crop",
        category: "transform",
        params: &[
            pixels("crop_left", 0.0).at_least(0.0),
            pixels("crop_top", 0.0).at_least(0.0),
            pixels("crop_right", 0.0).at_least(0.0),
            pixels("crop_bottom", 0.0).at_least(0.0),
            pixels("crop_feather", 0.0).range(0.0, 2000.0),
        ],
    },
    ItemSpec {
        key: CINE_BARS,
        category: "generate",
        params: &[
            ParamSpec::choice("bars_format", BARS_FORMATS, "2_39"),
            ParamSpec::number("bars_ratio", 2.39).at_least(0.1).feel(0.01, 0.1, 2).when(BARS_OWN),
            percent("bars_amount", 100.0, 0.0, 100.0),
            ParamSpec::color("bars_color", BLACK),
        ],
    },
    // The first four are those of Grade: the same numbers give the same picture.
    ItemSpec {
        key: VIGNETTE,
        category: "filter",
        params: &[
            ParamSpec::number("vignette", -50.0).range(-100.0, 100.0).feel(0.5, 5.0, 0),
            percent("vignette_midpoint", 50.0, 0.0, 100.0),
            ParamSpec::number("vignette_roundness", 0.0).range(-100.0, 100.0).feel(0.5, 5.0, 0),
            percent("vignette_feather", 50.0, 0.0, 100.0),
            CENTER,
            CENTER_LINKED,
            ParamSpec::color("vignette_color", BLACK),
        ],
    },
    // ---------- the whole picture ----------
    // Works like the transform of a layer, but anchor and position count from the middle of the layer.
    ItemSpec {
        key: "transform",
        category: "transform",
        params: &[
            percent("opacity", 100.0, 0.0, 100.0).whole(),
            moving("anchor", "anchor_linked"),
            ParamSpec::link("anchor_linked", false),
            moving("position", "position_linked"),
            ParamSpec::link("position_linked", false),
            ParamSpec::new("scale", DefaultValue::Pair(100.0, 100.0))
                .range(-1e4, 1e4)
                .unit(Unit::Percent)
                .feel(0.5, 5.0, 1)
                .grows_by("scale_linked"),
            ParamSpec::link("scale_linked", true),
            ROTATION.whole(),
        ],
    },
    // ---------- pictures from nothing, and grain ----------
    ItemSpec {
        key: "gradient",
        category: "generate",
        params: &[
            ParamSpec::choice("ramp_type", &["linear", "radial", "angular"], "linear"),
            RAMP,
            RAMP_BETWEEN,
            ParamSpec::number("ramp_size", 100.0).at_least(0.1).unit(Unit::Percent).feel(0.5, 5.0, 0),
            CENTER,
            CENTER_LINKED,
            ROTATION,
        ],
    },
    super::flare::SPEC,
    ItemSpec {
        key: "shape",
        category: "generate",
        params: &[
            ParamSpec::choice("shape_type", &["rectangle", "ellipse", "polygon", "star"], "rectangle"),
            pixel_pair("shape_size", 500.0).at_least(0.0).grows_by("shape_size_linked"),
            ParamSpec::link("shape_size_linked", true),
            pixels("shape_round", 0.0).at_least(0.0).when(Shown::Is("shape_type", &["rectangle"])),
            pixels("shape_feather", 0.0).at_least(0.0),
            count("shape_sides", 5.0, 0.05).range(3.0, 64.0).when(Shown::Is("shape_type", &["polygon", "star"])),
            part("shape_depth", 0.5).when(Shown::Is("shape_type", &["star"])),
            ParamSpec::color("shape_color", WHITE),
            CENTER,
            CENTER_LINKED,
            ROTATION,
        ],
    },
    ItemSpec {
        key: "checker",
        category: "generate",
        params: &[
            pixel_pair("check_size", 100.0).at_least(1.0).grows_by("check_size_linked"),
            ParamSpec::link("check_size_linked", true),
            ParamSpec::color("color_a", WHITE),
            ParamSpec::color("color_b", BLACK),
            CENTER,
            CENTER_LINKED,
            ROTATION,
        ],
    },
    ItemSpec {
        key: "voronoi",
        category: "generate",
        params: &[
            ParamSpec::choice("cell_output", &["distance", "color", "edges"], "distance"),
            ParamSpec::number("cell_scale", 8.0).range(0.0, 1000.0).feel(0.03, 1.0, 2),
            part("cell_randomness", 1.0),
            level("cell_evolution", 0.0).feel(0.01, 0.05, 3),
            count("cell_seed", 0.0, 0.1),
            CENTER,
            CENTER_LINKED,
            ROTATION,
        ],
    },
    ItemSpec {
        key: "grain",
        category: "filter",
        params: &[
            percent("grain_strength", 20.0, 0.0, 400.0),
            pixels("grain_size", 3.0).range(0.5, 200.0).feel(0.02, 1.0, 1),
            ParamSpec::switch("grain_color", false),
            percent("grain_midtones", 50.0, 0.0, 100.0),
            ParamSpec::switch("grain_animate", true),
            count("grain_seed", 0.0, 0.1),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ValueKind;

    #[test]
    fn a_main_value_is_a_number_that_effect_has() {
        for (kind, key) in MAIN {
            let spec = main_value(kind).unwrap_or_else(|| panic!("{kind} has no {key}"));
            assert!(matches!(spec.kind(), ValueKind::Number | ValueKind::Pair), "{kind}");
        }
    }
}
