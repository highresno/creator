//! What is the same for every effect, whichever it is.

use super::scene::Scene;
use app_project::content::{Curves, Gradient};
use app_project::{
    Family, LayerId, LayerKind, Value,
    schema::{self, Sizes},
};
use app_render::Pixels;
use std::sync::Arc;

const SIZE: [u32; 2] = [96, 64];

/// Values that show what an effect does, where the ones it starts with change nothing or too little to see here.
pub fn showing(kind: &str) -> Vec<(&'static str, Value)> {
    let (number, pair) = (Value::Number, |x, y| Value::Pair([x, y]));
    match kind {
        "curves" => {
            let mut curves = Curves::straight();
            curves.channels[0].insert(1, [0.5, 0.8]);
            vec![("curves", Value::Curves(Arc::new(curves)))]
        }
        "map_range" => vec![("from_max", number(0.5))],
        "hue_saturation" => vec![("hue", number(90.0))],
        "exposure" => vec![("exposure", number(1.0))],
        "brightness_contrast" => vec![("contrast", number(50.0))],
        "color_balance" => vec![("lift", number(0.3))],
        "white_balance" => vec![("temperature", number(60.0))],
        "chroma_key" | "spill_suppressor" => vec![("key_balance", number(0.0))],
        "displace" => vec![("displace_size", number(20.0))],
        "corner_pin" => vec![("pin_top_left", pair(20.0, 10.0))],
        "lens_distortion" => vec![("lens_bend", number(80.0))],
        "grade" => vec![("exposure", number(1.0)), ("grade_shadows", number(60.0)), ("grade_clarity", number(40.0))],
        "lens_straighten" => vec![("straight_bend", number(-30.0))],
        "clean_matte" => vec![("matte_feather", number(6.0))],
        "crop" => vec![("crop_left", number(20.0))],
        "transform" => vec![("position", pair(12.0, 0.0))],
        "gaussian_blur" | "sharpen" | "glow" => vec![("radius", number(6.0))],
        "shape" => vec![("shape_size", pair(20.0, 20.0))],
        "checker" => vec![("check_size", pair(9.0, 9.0))],
        _ => vec![],
    }
}

/// Colours from left to right with dark checks in them that are partly see-through: something for every effect to change.
fn start() -> (Scene, LayerId) {
    let mut scene = Scene::of(SIZE);
    let layer = scene.solid([0.5, 0.5, 0.5, 1.0]);
    let mut colors = Gradient::black_to_white();
    for (stop, color) in colors.stops.iter_mut().zip([[0.9, 0.3, 0.1, 1.0], [0.1, 0.95, 0.5, 1.0]]) {
        stop.color = color;
    }
    scene.effect_with(layer, "gradient", &[("ramp", Value::Gradient(Arc::new(colors)))]);
    let checks = [("check_size", Value::Pair([16.0, 16.0])), ("blend", Value::choice("multiply"))];
    scene.effect_with(layer, "checker", &[&checks[..], &[("amount", Value::Number(60.0))]].concat());
    scene.effect_with(layer, "luma_key", &[("luma_high", Value::Number(0.4))]);
    (scene, layer)
}

/// The largest difference, and how large a part of the numbers are not the same.
fn apart(a: &Pixels, b: &Pixels) -> (f32, f32) {
    assert_eq!(a.size, b.size);
    let far: Vec<_> = a.rgba.iter().zip(&b.rgba).map(|(a, b)| (a - b).abs()).collect();
    let many = far.iter().filter(|n| **n > 0.012).count();
    (far.iter().copied().fold(0.0, f32::max), many as f32 / far.len() as f32)
}

pub fn kinds() -> impl Iterator<Item = &'static str> {
    // A mask, a painting and a graph do nothing before one is picked, and Denoise nothing without a film. They have their own tests.
    schema::items(Family::Effect)
        .iter()
        .map(|i| i.key)
        .filter(|kind| !["mask", "paint", "effect_nodes", "denoise"].contains(kind))
}

#[test]
fn every_effect_changes_the_picture_and_leaves_no_broken_numbers() {
    let (mut scene, layer) = start();
    let before = scene.shown(1);
    for kind in kinds() {
        let effect = scene.effect_with(layer, kind, &showing(kind));
        let after = scene.shown(1);
        assert!(apart(&before, &after).1 > 0.01, "{kind} changes nothing");
        assert!(scene.light().rgba.iter().all(|n| n.is_finite()), "{kind} makes numbers that are not numbers");
        scene.turn_off(effect);
    }
}

#[test]
fn no_amount_is_no_effect_and_half_is_between() {
    let (mut scene, layer) = start();
    let before = scene.light();
    let has_amount =
        |item: &&'static schema::ItemSpec| schema::item_params(Family::Effect, item).any(|param| param.key == "amount");
    for item in schema::items(Family::Effect).iter().filter(has_amount) {
        let kind = item.key;
        let effect = scene.effect_with(layer, kind, &showing(kind));
        let whole = scene.light();
        scene.set(effect, "amount", Value::Number(50.0));
        let half = scene.light();
        scene.set(effect, "amount", Value::Number(0.0));
        assert!(apart(&before, &scene.light()).0 < 1e-3, "{kind} is there at no amount");
        let middle = before.rgba.iter().zip(&whole.rgba).map(|(a, b)| (a + b) / 2.0).collect();
        let far = apart(&half, &Pixels { size: half.size, rgba: middle }).0;
        assert!(far < 0.01, "{kind} at half is {far} from the middle");
        scene.turn_off(effect);
    }
}

#[test]
fn neutral_values_change_nothing() {
    let zero = |param| (param, Value::Number(0.0));
    let neutral: [(&str, Vec<_>); 22] = [
        ("curves", vec![]),
        ("map_range", vec![]),
        ("hue_saturation", vec![]),
        ("exposure", vec![]),
        ("brightness_contrast", vec![]),
        ("color_balance", vec![]),
        ("white_balance", vec![]),
        ("invert", vec![("invert_color", Value::Bool(false))]),
        ("corner_pin", vec![]),
        ("crop", vec![]),
        ("transform", vec![]),
        ("gaussian_blur", vec![zero("radius")]),
        ("directional_blur", vec![zero("length")]),
        ("radial_blur", vec![zero("strength")]),
        ("lens_blur", vec![zero("radius")]),
        ("sharpen", vec![zero("sharpen_strength")]),
        ("glow", vec![zero("intensity")]),
        ("displace", vec![("displace_strength", Value::Pair([0.0; 2]))]),
        ("shrink_grow_matte", vec![zero("matte_size")]),
        ("clean_matte", vec![]),
        ("grade", vec![]),
        ("lens_straighten", vec![]),
        ("mirror_tile", vec![("tiles", Value::Pair([1.0; 2]))]),
    ];
    let (mut scene, layer) = start();
    let before = scene.light();
    for (kind, values) in neutral {
        let effect = scene.effect_with(layer, kind, &values);
        let far = apart(&before, &scene.light()).0;
        assert!(far < 0.002, "{kind} changes the picture by {far}");
        scene.turn_off(effect);
    }
}

#[test]
fn every_effect_works_on_an_adjustment_layer() {
    let (mut scene, _) = start();
    let before = scene.shown(1);
    let above = scene.add(LayerKind::Adjustment);
    for kind in kinds() {
        let effect = scene.effect_with(above, kind, &showing(kind));
        assert!(apart(&before, &scene.shown(1)).1 > 0.01, "{kind} changes nothing");
        scene.turn_off(effect);
    }
}

/// The viewer draws fewer pixels when it can. What an effect does must not depend on that.
#[test]
fn half_as_many_pixels_look_the_same() {
    for kind in kinds() {
        // Blocks, checks and noise as small as here fall between the texels of a small picture.
        if ["grain", "checker", "pixelate"].contains(&kind) {
            continue;
        }
        let mut scene = Scene::of([256, 128]);
        let layer = scene.solid([0.5, 0.5, 0.5, 1.0]);
        scene.effect_with(layer, "gradient", &[]);
        scene.effect_with(layer, kind, &showing(kind));
        let (whole, half) = (scene.light(), scene.light_at(2));
        assert_eq!(half.size, [128, 64]);
        let mut sum = 0.0;
        for (x, y) in (0..128).flat_map(|x| (0..64).map(move |y| (x, y))) {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| whole.at(x * 2 + a, y * 2 + b));
            let is = half.at(x, y);
            for (channel, is) in is.iter().enumerate() {
                let wanted = four.iter().filter_map(|c| c.get(channel)).sum::<f32>() / 4.0;
                sum += (is - wanted).abs();
            }
        }
        let far = sum / (128.0 * 64.0 * 4.0);
        assert!(far < 0.012, "{kind}: {far} apart on average");
    }
}

/// Everything at the end of its range, one value at a time.
#[test]
fn no_value_is_too_much() {
    let (mut scene, layer) = start();
    let sizes = Sizes::of_comp(SIZE.map(f64::from));
    for item in schema::items(Family::Effect) {
        for param in item.params {
            let ends = [param.min.unwrap_or(-1e6), param.max.unwrap_or(1e6)];
            for end in ends {
                let value = match param.default_value(sizes) {
                    Value::Number(_) => Value::Number(end),
                    Value::Pair(_) => Value::Pair([end; 2]),
                    _ => continue,
                };
                let effect = scene.effect_with(layer, item.key, &[(&param.key, value)]);
                let is = scene.light();
                assert!(is.rgba.iter().all(|n| n.is_finite()), "{} with {} at {end}", item.key, param.key);
                scene.turn_off(effect);
            }
        }
    }
}
