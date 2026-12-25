//! Effects, masks and blends against their formulas, at values where a wrong order or a wrong sign is seen.

use crate::graphs::{Graph, light, number};
use crate::scene::{Scene, near};
use app_project::Thing;
use app_project::Value::{self, Bool, Color, Number, Pair};

const LIGHT_OF: [f64; 3] = [0.2126, 0.7152, 0.0722];

fn light_of(c: [f64; 3]) -> f64 {
    c.iter().zip(LIGHT_OF).map(|(c, part)| c * part).sum()
}

fn wide(c: [f64; 3]) -> f64 {
    c.iter().copied().fold(0.0, f64::max) - c.iter().copied().fold(1.0, f64::min)
}

fn full([r, g, b]: [f64; 3]) -> [f64; 4] {
    [r, g, b, 1.0]
}

/// What one effect makes of one colour, as light.
fn after(color: [f64; 3], kind: &str, values: &[(&str, Value)]) -> [f32; 4] {
    let mut scene = Scene::new();
    let layer = scene.solid(full(color));
    scene.effect_with(layer, kind, values);
    scene.light().at(32, 16)
}

fn lit(color: [f64; 3]) -> [f32; 4] {
    let [r, g, b] = color.map(light);
    [r, g, b, 1.0]
}

#[test]
fn vibrance_is_for_weak_colours_more_than_for_strong() {
    for color in [[0.5, 0.45, 0.4], [0.9, 0.2, 0.1]] {
        let grey = light_of(color);
        let more = 1.0 + 0.6 * (1.0 - wide(color));
        let wanted = color.map(|c| grey + (c - grey) * more);
        near(after(color, "hue_saturation", &[("vibrance", Number(60.0))]), lit(wanted));
    }
}

#[test]
fn exposure_first_makes_lighter_then_adds_then_bends() {
    let values = [("exposure", Number(1.0)), ("exposure_offset", Number(0.1)), ("exposure_gamma", Number(2.0))];
    let is = after([0.5, 0.3, 0.7], "exposure", &values);
    let [r, g, b] = [0.5, 0.3, 0.7].map(|c| (light(c) * 2.0 + 0.1).sqrt());
    near(is, [r, g, b, 1.0]);
}

#[test]
fn a_key_is_clear_at_black_and_full_at_white_with_both_moved() {
    let (color, screen) = ([0.3, 0.6, 0.3], [0.0, 1.0, 0.0]);
    let key = |black: f64, white: f64| {
        let values = [
            ("key_color", Color(full(screen))),
            ("key_balance", Number(0.0)),
            ("key_black", Number(black)),
            ("key_white", Number(white)),
        ];
        after(color, "chroma_key", &values)[3]
    };
    // 0.3 more green than the others have: 0.7 is kept.
    for (black, white, wanted) in [(0.0, 1.0, 0.7), (0.4, 1.0, 0.5), (0.4, 0.8, 0.75), (0.4, 0.7, 1.0), (0.7, 0.9, 0.0)]
    {
        assert!((key(black, white) - wanted).abs() < 0.01, "{black} to {white}: {}", key(black, white));
    }
}

#[test]
fn a_mask_turned_inside_out_at_half_leaves_half_outside_and_nothing_within() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (mask, user) = scene.mask_on(layer, None);
    let values = [("size", Pair([20.0; 2])), ("position", Pair([32.0, 16.0]))];
    scene.shape(mask, "rectangle", &values);
    scene.set(user, "mask_invert", Bool(true));
    scene.set(user, "mask_opacity", Number(50.0));
    let is = scene.light();
    assert!(is.at(32, 16)[3].abs() < 0.01 && (is.at(5, 5)[3] - 0.5).abs() < 0.01, "{:?}", is.at(32, 16));
}

#[test]
fn a_blur_of_an_even_colour_changes_nothing_in_light_or_in_what_is_seen() {
    for linear in [true, false] {
        let mut scene = Scene::new();
        let layer = scene.solid([0.2, 0.5, 0.8, 1.0]);
        let before = scene.light().at(32, 16);
        scene.effect_with(layer, "gaussian_blur", &[("radius", Number(5.0)), ("linear_light", Bool(linear))]);
        near(scene.light().at(32, 16), before);
    }
}

#[test]
fn grain_in_a_graph_is_new_on_each_frame() {
    let mut g = Graph::new();
    let grain = g.add("grain", &[]);
    g.chain(&[grain]);
    let [first, again, next] = [0.0, 0.0, 1.0].map(|frame| g.scene.light_of(frame).rgba);
    assert!(first == again && first != next);
}

/// The formula in the prototype, with room for light above white.
fn colour_blend(mode: &str, a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    let with_light = |c: [f64; 3], l: f64| {
        let mut c = c.map(|n| n + l - light_of(c));
        let (low, high) = (c.iter().copied().fold(9.0, f64::min), c.iter().copied().fold(-9.0, f64::max));
        if low < 0.0 {
            c = c.map(|n| l + (n - l) * l / (l - low));
        }
        if high > 1.0 {
            c = c.map(|n| l + (n - l) * (1.0 - l) / (high - l));
        }
        c
    };
    if mode == "color" { with_light(b, light_of(a)) } else { with_light(a, light_of(b)) }
}

#[test]
fn a_blend_by_colour_or_light_never_goes_above_white_by_itself() {
    // So light and so strong that the sum would be above white.
    for (mode, a, b) in
        [("color", [0.95, 0.95, 0.9], [0.1, 0.2, 1.0]), ("luminosity", [0.1, 0.1, 1.0], [0.9, 0.95, 0.9])]
    {
        let mut scene = Scene::new();
        scene.solid(full(a));
        let top = scene.solid(full(b));
        scene.set(Thing::Layer(top), "blend", Value::choice(mode));
        let is = scene.light().at(5, 5);
        let is = [is[0], is[1], is[2]].map(number);
        for (is, wanted) in is.into_iter().zip(colour_blend(mode, a, b)) {
            assert!((is - wanted).abs() < 0.01, "{mode}: {is} should be {wanted}");
        }
    }
}
