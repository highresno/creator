//! Several effects after each other, values on their way through zero, and layers that are only partly in view.

use super::effects::{kinds, showing};
use super::scene::{Scene, near};
use app_project::{LayerId, LayerKind, Thing, Value};
use app_render::{Look, Pixels, Shot};

const WHITE: [f64; 4] = [1.0; 4];

fn n(param: &'static str, number: f64) -> (&'static str, Value) {
    (param, Value::Number(number))
}

fn pair(param: &'static str, x: f64, y: f64) -> (&'static str, Value) {
    (param, Value::Pair([x, y]))
}

/// A white square in the middle of a comp.
fn square(side: f64, comp: u32) -> (Scene, LayerId) {
    let mut scene = Scene::of([comp, comp]);
    let layer = scene.square(side, WHITE);
    (scene, layer)
}

/// Where a row begins and ends to be there.
fn from_to(is: &Pixels, y: u32) -> Option<(u32, u32)> {
    let there = |x: &u32| is.at(*x, y)[3] > 0.5;
    let [wide, _] = is.size;
    Some(((0..wide).find(there)?, (0..wide).rev().find(there)? + 1))
}

#[test]
fn a_pin_in_strong_perspective_is_still_there() {
    for pulled in [30.0, 34.0, 36.0, 40.0, 45.0] {
        let (mut scene, layer) = square(100.0, 100);
        let pins = [pair("pin_top_left", pulled, 30.0), pair("pin_top_right", -pulled, 30.0)];
        scene.effect_with(layer, "corner_pin", &pins);
        let is = scene.light();
        for x in [4, 50, 95] {
            near(is.at(x, 97), [1.0; 4]);
        }
        near(is.at(50, 40), [1.0; 4]);
        near(is.at(50, 25), [0.0; 4]);
    }
}

#[test]
fn a_small_layer_can_be_moved_all_over_the_comp() {
    for to in [45.0, 60.0, 130.0] {
        let (mut scene, layer) = square(20.0, 300);
        scene.effect_with(layer, "transform", &[pair("position", to, 0.0)]);
        let left = 140 + to as u32;
        assert_eq!(from_to(&scene.light(), 150), Some((left, left + 20)), "moved {to}");
        scene.effect_with(layer, "transform", &[pair("position", -to, 0.0)]);
        assert_eq!(from_to(&scene.light(), 150), Some((140, 160)), "moved {to} and back");
    }
    // Out of the comp and in again: what is out of view between two effects is not lost.
    let (mut scene, layer) = square(20.0, 100);
    scene.effect_with(layer, "transform", &[pair("position", 300.0, 0.0)]);
    assert_eq!(from_to(&scene.light(), 50), None);
    scene.effect_with(layer, "transform", &[pair("position", -300.0, 0.0)]);
    assert_eq!(from_to(&scene.light(), 50), Some((40, 60)));
}

#[test]
fn effects_after_a_transform_count_from_the_layer() {
    let cases = [
        ("transform", n("rotation", 180.0), (90, 130)),
        ("transform", pair("scale", 50.0, 50.0), (160, 180)),
        ("shape", pair("shape_size", 10.0, 10.0), (145, 155)),
        ("crop", n("crop_left", 45.0), (175, 210)),
    ];
    for (kind, value, wanted) in cases {
        let (mut scene, layer) = square(40.0, 300);
        scene.effect_with(layer, "transform", &[pair("position", 40.0, 0.0)]);
        scene.effect_with(layer, kind, std::slice::from_ref(&value));
        assert_eq!(from_to(&scene.light(), 150), Some(wanted), "{kind} {value:?}");
    }
}

#[test]
fn a_blur_after_a_pin_blurs_all_of_it() {
    for radius in [10.0, 60.0] {
        let (mut scene, layer) = square(100.0, 300);
        let pins = [
            pair("pin_top_left", -50.0, -50.0),
            pair("pin_top_right", 50.0, -50.0),
            pair("pin_bottom_left", -50.0, 50.0),
            pair("pin_bottom_right", 50.0, 50.0),
        ];
        scene.effect_with(layer, "corner_pin", &pins);
        scene.effect_with(layer, "gaussian_blur", &[n("radius", radius)]);
        let is = scene.light();
        let row: Vec<_> = (0..150).map(|x| is.at(x, 150)[3]).collect();
        let steepest = row.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
        assert!(steepest < 1.3 / radius as f32, "radius {radius}: a jump of {steepest}");
        assert!(row[49] > 0.4 && row[49] < 0.6, "half at the edge: {}", row[49]);
    }
}

/// What the picture is with a value at rest and just beside it must be the same.
#[test]
fn nothing_jumps_when_a_value_starts_to_move() {
    let blurred = ("gaussian_blur", vec![n("radius", 20.0)]);
    let cases: [(&str, Value, Value); 6] = [
        ("transform.position", Value::Pair([0.0, 0.0]), Value::Pair([0.01, 0.0])),
        ("corner_pin.pin_top_left", Value::Pair([0.0, 0.0]), Value::Pair([0.01, 0.0])),
        ("displace.displace_strength", Value::Pair([0.0, 0.0]), Value::Pair([0.01, 0.01])),
        ("exposure.exposure", Value::Number(0.0), Value::Number(0.001)),
        ("gaussian_blur.radius", Value::Number(0.4), Value::Number(0.5)),
        ("shrink_grow_matte.matte_feather", Value::Number(0.3), Value::Number(0.5)),
    ];
    for (address, rest, moved) in cases {
        let Some((kind, param)) = address.split_once('.') else { continue };
        let (mut scene, layer) = square(60.0, 160);
        let effect = scene.effect_with(layer, kind, &[]);
        if kind != "transform" {
            scene.set(effect, "blend", Value::choice(if kind.ends_with("e") { "multiply" } else { "normal" }));
        }
        let (after, values) = &blurred;
        if kind != "gaussian_blur" && kind != "shrink_grow_matte" {
            scene.effect_with(layer, after, values);
        }
        scene.set(effect, param, rest);
        let before = scene.light();
        scene.set(effect, param, moved);
        let is = scene.light();
        let far = is.rgba.iter().zip(&before.rgba).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(far < 0.1, "{address} jumps by {far}");
    }
}

#[test]
fn a_softened_adjustment_layer_fades_with_its_blur() {
    let mut scene = Scene::of([100, 100]);
    scene.solid(WHITE);
    let above = scene.add(LayerKind::Adjustment);
    // Its edge lies in the middle of the comp.
    scene.set(Thing::Layer(above), "position", Value::Pair([100.0, 50.0]));
    scene.effect_with(above, "invert", &[]);
    let blur = scene.effect_with(above, "gaussian_blur", &[n("radius", 40.0), ("clip", Value::Bool(false))]);
    let mut beside = |amount| {
        scene.set(blur, "amount", Value::Number(amount));
        scene.light().at(47, 50)[0]
    };
    let [none, little, all] = [0.0, 1.0, 100.0].map(&mut beside);
    near([none, little, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0]);
    assert!(all < 0.7, "the edge is soft with all of it: {all}");
}

#[test]
fn layers_of_an_odd_size_keep_their_edge_when_drawn_small() {
    for kind in ["checker", "gradient", "voronoi", "mirror_tile", "gaussian_blur", "invert"] {
        for (side, comp) in [(101.0, 200), (100.4, 200)] {
            for divide in [1, 2, 4] {
                let (mut scene, layer) = square(side, comp);
                scene.set(Thing::Layer(layer), "anchor", Value::Pair([0.0, 0.0]));
                scene.set(Thing::Layer(layer), "position", Value::Pair([0.0, 0.0]));
                scene.effect_with(layer, kind, &[]);
                let is = scene.light_at(divide);
                let wide: f32 = (0..is.size[0]).map(|x| is.at(x, 1)[3]).sum::<f32>() * divide as f32;
                assert!((wide - side as f32).abs() < 0.15, "{kind}, one in {divide}: {wide} should be {side}");
            }
        }
    }
}

#[test]
fn a_shape_on_a_solid_that_is_scaled_up_is_sharp() {
    let (mut scene, layer) = square(20.0, 200);
    scene.set(Thing::Layer(layer), "scale", Value::Pair([1000.0, 1000.0]));
    let ellipse = [("shape_type", Value::choice("ellipse")), pair("shape_size", 16.0, 16.0)];
    scene.effect_with(layer, "shape", &ellipse);
    let is = scene.light();
    let soft = (0..100).filter(|x| (0.02..0.98).contains(&is.at(*x, 100)[3])).count();
    assert!(soft <= 3, "the edge is {soft} wide");
}

/// Only what is seen is worked out. An effect must be given all it needs for that, also what lies outside the comp.
#[test]
fn the_comp_cuts_a_picture_without_changing_it() {
    let with = |comp: u32, kind: &'static str| {
        let (mut scene, layer) = square(120.0, comp);
        scene.effect_with(layer, "checker", &[pair("check_size", 13.0, 17.0)]);
        scene.effect_with(layer, "transform", &[pair("position", 25.0, 10.0), n("rotation", 20.0)]);
        scene.effect_with(layer, kind, &showing(kind));
        scene.light()
    };
    // Cinema bars belong to the frame of the comp, so they lie somewhere else in a larger one.
    for kind in kinds().filter(|k| *k != app_project::schema::CINE_BARS) {
        let (small, large) = (with(64, kind), with(512, kind));
        let places = || (0..64).flat_map(|x| (0..64).map(move |y| (x, y)));
        let far = places().map(|(x, y)| {
            let (a, b) = (small.at(x, y), large.at(x + 224, y + 224));
            a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
        });
        let far = far.fold(0.0, f32::max);
        assert!(far < 0.03, "{kind} is {far} apart where the comp ends sooner");
    }
}

#[test]
fn an_effect_alone_leaves_the_others_on_its_layer_out_and_no_others() {
    let mut scene = Scene::of([100, 100]);
    let [left, right] = [[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0]].map(|color| scene.square(40.0, color));
    scene.effect_with(left, "transform", &[pair("position", -25.0, 0.0)]);
    let Thing::Item(inverted) = scene.effect_with(left, "invert", &[]) else { panic!("an effect") };
    scene.effect_with(right, "transform", &[pair("position", 25.0, 0.0)]);
    let look = Look { solo: [inverted].into(), ..Look::default() };
    let shot = Shot { look, ..scene.shot() };
    let is = scene.light_as(&shot);
    near(is.at(75, 50), [0.0, 1.0, 0.0, 1.0]);
    near(is.at(35, 50), [0.0, 1.0, 1.0, 1.0]);
    near(is.at(10, 50), [0.0; 4]);
}
