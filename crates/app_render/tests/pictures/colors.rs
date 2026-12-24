//! Effects that change each texel by itself, against their formulas. The numbers are worked out by hand.

use super::scene::{Scene, near};
use app_project::content::{Curves, Gradient};
use app_project::{Thing, Value};
use std::sync::Arc;

type Values = Vec<(&'static str, Value)>;

/// The colour a plain layer gets, as shown on the screen.
fn after(color: [f64; 4], kind: &str, values: &Values) -> [f32; 4] {
    let mut scene = Scene::new();
    let layer = scene.solid(color);
    scene.effect_with(layer, kind, values);
    scene.shown(1).at(20, 10)
}

fn n(param: &'static str, number: f64) -> (&'static str, Value) {
    (param, Value::Number(number))
}

fn check(kind: &str, color: [f64; 3], values: Values, wanted: [f32; 3]) {
    let [r, g, b] = color;
    let is = after([r, g, b, 1.0], kind, &values);
    let [wr, wg, wb] = wanted;
    let far = is.iter().zip([wr, wg, wb, 1.0]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(far < 0.008, "{kind} {values:?} on {color:?}: {is:?} should be {wanted:?}");
}

#[test]
fn color_effects_give_what_their_formula_says() {
    let color = [0.25, 0.5, 0.75];
    check("map_range", color, vec![n("from_max", 0.5)], [0.5, 1.0, 1.0]);
    check("map_range", color, vec![n("to_min", 1.0), n("to_max", 0.0)], [0.75, 0.5, 0.25]);
    let between = |how| ("range_between", Value::choice(how));
    check("map_range", color, vec![between("stepped"), n("steps", 2.0)], [0.0, 0.5, 1.0]);
    check("map_range", color, vec![between("smooth")], [0.15625, 0.5, 0.84375]);
    check("map_range", color, vec![between("smoother")], [0.1035, 0.5, 0.8965]);
    // Half a turn and no saturation. How bright: 0.2126 r + 0.7152 g + 0.0722 b.
    check("hue_saturation", color, vec![n("hue", 180.0)], [0.75, 0.5, 0.25]);
    check("hue_saturation", [1.0, 0.0, 0.0], vec![n("hue", 120.0)], [0.0, 1.0, 0.0]);
    check("hue_saturation", color, vec![n("saturation", 0.0)], [0.4649; 3]);
    check("hue_saturation", color, vec![n("lightness", 50.0)], [0.625, 0.75, 0.875]);
    check("hue_saturation", color, vec![n("lightness", -50.0)], [0.125, 0.25, 0.375]);
    // Twice the light of 0.5 is 0.6858 on the screen, half of it 0.3612.
    check("exposure", [0.5; 3], vec![n("exposure", 1.0)], [0.6858; 3]);
    check("exposure", [0.5; 3], vec![n("exposure", -1.0)], [0.3612; 3]);
    check("brightness_contrast", color, vec![n("brightness", 10.0)], [0.35, 0.6, 0.85]);
    check("brightness_contrast", color, vec![n("contrast", -50.0)], [0.375, 0.5, 0.625]);
    check("brightness_contrast", [0.4, 0.5, 0.6], vec![n("contrast", 50.0)], [0.3, 0.5, 0.7]);
    check("color_balance", color, vec![n("lift", 0.5)], [0.625, 0.75, 0.875]);
    check("color_balance", color, vec![n("gain", 0.5)], [0.125, 0.25, 0.375]);
    check("color_balance", [0.16, 0.25, 0.36], vec![n("gamma", 2.0)], [0.4, 0.5, 0.6]);
    check("invert", color, vec![], [0.75, 0.5, 0.25]);
    check("posterize", [0.2, 0.4, 0.9], vec![n("steps", 3.0)], [0.0, 0.5, 1.0]);
}

#[test]
fn a_warm_picture_is_as_bright_as_before() {
    for (param, warm) in [("temperature", 80.0), ("temperature", -80.0), ("tint", 70.0)] {
        let mut scene = Scene::new();
        let layer = scene.solid([0.5, 0.5, 0.5, 1.0]);
        scene.effect_with(layer, "white_balance", &[n(param, warm)]);
        let [r, g, b, _] = scene.light().at(5, 5);
        assert!((r * 0.2126 + g * 0.7152 + b * 0.0722 - 0.214).abs() < 0.002, "{param} {warm} changes the light");
        assert_eq!(if param == "tint" { g < r } else { r > b }, warm > 0.0, "{param} {warm} goes the wrong way");
    }
}

#[test]
fn a_tint_colours_and_any_grey_does_not() {
    let grey = ("gain_color", Value::Color([0.8, 0.8, 0.8, 1.0]));
    check("color_balance", [0.25, 0.5, 0.75], vec![grey], [0.25, 0.5, 0.75]);
    let red = ("gain_color", Value::Color([1.0, 0.0, 0.0, 1.0]));
    let [r, g, _, _] = after([0.5, 0.5, 0.5, 1.0], "color_balance", &vec![red]);
    assert!(r > 0.8 && g < 0.45, "red gain gives {r} {g}");
}

#[test]
fn curves_go_through_their_points_first_all_then_each_color() {
    let mut curves = Curves::straight();
    curves.channels[0].insert(1, [0.5, 0.75]);
    let values = vec![("curves", Value::Curves(Arc::new(curves.clone())))];
    check("curves", [0.5, 0.0, 1.0], values, [0.75, 0.0, 1.0]);
    curves.channels[1] = vec![[0.0, 1.0], [1.0, 0.0]];
    let values = vec![("curves", Value::Curves(Arc::new(curves)))];
    check("curves", [0.5, 0.5, 0.5], values, [0.25, 0.75, 0.75]);
}

#[test]
fn a_gradient_map_paints_dark_to_bright() {
    let mut ramp = Gradient::black_to_white();
    for (stop, color) in ramp.stops.iter_mut().zip([[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]]) {
        stop.color = color;
    }
    let ramp = Value::Gradient(Arc::new(ramp));
    check("gradient_map", [0.5; 3], vec![("ramp", ramp.clone())], [0.5, 0.0, 0.5]);
    check("gradient_map", [0.25; 3], vec![("ramp", ramp.clone())], [0.75, 0.0, 0.25]);
    let constant = ("ramp_between", Value::choice("constant"));
    check("gradient_map", [0.9; 3], vec![("ramp", ramp), constant], [1.0, 0.0, 0.0]);
}

#[test]
fn light_above_white_survives_color_effects() {
    let mut curves = Curves::straight();
    curves.channels[0].insert(1, [0.5, 0.6]);
    let all: [(&str, Values); 6] = [
        ("curves", vec![("curves", Value::Curves(Arc::new(curves)))]),
        ("hue_saturation", vec![n("saturation", 120.0)]),
        ("exposure", vec![n("exposure", 0.5)]),
        ("brightness_contrast", vec![n("contrast", 5.0)]),
        ("color_balance", vec![n("gain", 1.1)]),
        ("white_balance", vec![n("temperature", 5.0)]),
    ];
    for (kind, values) in all {
        let mut scene = Scene::new();
        let layer = scene.solid([1.0; 4]);
        scene.effect_with(layer, "exposure", &[n("exposure", 2.0)]);
        near(scene.light().at(5, 5), [4.0, 4.0, 4.0, 1.0]);
        scene.effect_with(layer, kind, &values);
        let [r, g, _, _] = scene.light().at(5, 5);
        assert!(r > 3.0 && g > 3.0, "{kind} cuts the light: {r} {g}");
    }
}

#[test]
fn a_green_screen_goes_and_everything_else_stays() {
    let green = [0.0, 177.0 / 255.0, 64.0 / 255.0, 1.0];
    near(after(green, "chroma_key", &vec![]), [0.0; 4]);
    near(after([0.8, 0.5, 0.4, 1.0], "chroma_key", &vec![]), [0.8, 0.5, 0.4, 1.0]);
    // Half glass: half the screen's green on top of grey.
    let mixed = [0.2, 0.2 + (177.0 - 32.0) / 510.0, 0.2, 1.0];
    let matte = after(mixed, "chroma_key", &vec![("key_view", Value::choice("matte"))]);
    near(matte, [0.5, 0.5, 0.5, 1.0]);
    let blue = ("key_color", Value::Color([0.0, 0.0, 1.0, 1.0]));
    near(after([0.0, 0.0, 1.0, 1.0], "chroma_key", &vec![blue]), [0.0; 4]);
}

#[test]
fn keys_and_spill_give_what_their_formula_says() {
    near(after([0.05, 0.05, 0.05, 1.0], "luma_key", &vec![]), [0.0; 4]);
    near(after([0.6, 0.6, 0.6, 1.0], "luma_key", &vec![]), [0.6, 0.6, 0.6, 1.0]);
    let half = after([0.2, 0.2, 0.2, 1.0], "luma_key", &vec![]);
    let turned = after([0.2, 0.2, 0.2, 1.0], "luma_key", &vec![("luma_invert", Value::Bool(true))]);
    near(half, turned);
    near(half, [0.1, 0.1, 0.1, 0.5]);
    check("spill_suppressor", [0.2, 0.8, 0.4], vec![], [0.2, 0.3, 0.4]);
    check("spill_suppressor", [0.2, 0.8, 0.4], vec![n("spill_strength", 50.0)], [0.2, 0.55, 0.4]);
    check("spill_suppressor", [0.8, 0.2, 0.4], vec![("spill_color", Value::choice("red"))], [0.3, 0.2, 0.4]);
}

#[test]
fn a_blend_mode_belongs_to_one_effect() {
    let mut scene = Scene::new();
    let layer = scene.solid([0.5, 0.5, 0.5, 1.0]);
    let brighter = scene.effect_with(layer, "exposure", &[n("exposure", 0.0), ("blend", Value::choice("multiply"))]);
    // At rest it is still there with its blend mode: 0.214 x 0.214 of light. So nothing jumps when it starts to move.
    near(scene.light().at(5, 5), [0.0458, 0.0458, 0.0458, 1.0]);
    scene.set(brighter, "exposure", Value::Number(1.0));
    // 0.214 x 0.428 of light.
    near(scene.light().at(5, 5), [0.0916, 0.0916, 0.0916, 1.0]);
    scene.set(Thing::Layer(layer), "opacity", Value::Number(50.0));
    near(scene.light().at(5, 5), [0.0458, 0.0458, 0.0458, 0.5]);
}
