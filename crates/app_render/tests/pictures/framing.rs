//! Cinema bars and Vignette: are they where they should be, on a layer, beside it and on what lies below.

use crate::graphs::Graph;
use crate::scene::{Scene, near};
use app_project::{LayerId, LayerKind, Thing, Value};
use app_render::Pixels;

const SIZE: [u32; 2] = [320, 180];
const WHITE: [f64; 4] = [1.0; 4];
const BAR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const FREE: [f32; 4] = [1.0; 4];

fn number(key: &'static str, value: f64) -> (&'static str, Value) {
    (key, Value::Number(value))
}

fn at(pixels: &Pixels, x: usize, y: usize) -> [f32; 4] {
    let from = (y * SIZE[0] as usize + x) * 4;
    pixels.rgba[from..from + 4].try_into().unwrap()
}

fn light(screen: f64) -> f32 {
    app_color::to_linear(app_color::Curve::Srgb, screen) as f32
}

fn white() -> (Scene, LayerId) {
    let mut scene = Scene::of(SIZE);
    let layer = scene.solid(WHITE);
    (scene, layer)
}

#[test]
fn bars_lie_over_and_under_or_beside_the_picture_and_come_in_by_their_amount() {
    let (mut scene, layer) = white();
    let bars = scene.effect_with(layer, "cine_bars", &[]);
    // 180 - 320 / 2.39 = 46.1, so 23 each.
    let pixels = scene.light();
    for (y, wanted) in [(0, BAR), (22, BAR), (23, FREE), (156, FREE), (157, BAR), (179, BAR)] {
        near(at(&pixels, 0, y), wanted);
        near(at(&pixels, 160, y), wanted);
    }
    scene.set(bars, "bars_amount", Value::Number(50.0));
    let pixels = scene.light();
    near(at(&pixels, 160, 10), BAR);
    near(at(&pixels, 160, 12), FREE);
    scene.set(bars, "bars_amount", Value::Number(100.0));
    scene.set(bars, "bars_format", Value::choice("1_1"));
    let pixels = scene.light();
    for (x, wanted) in [(0, BAR), (69, BAR), (70, FREE), (249, FREE), (250, BAR)] {
        near(at(&pixels, x, 0), wanted);
    }
    scene.set(bars, "bars_format", Value::choice("16_9"));
    near(at(&scene.light(), 0, 0), FREE);
}

#[test]
fn bars_stay_in_the_frame_when_the_layer_is_moved_made_smaller_and_turned() {
    let (mut scene, layer) = white();
    let bars = scene.effect_with(layer, "cine_bars", &[("bars_color", Value::Color([1.0, 0.0, 0.0, 1.0]))]);
    let owner = Thing::Layer(layer);
    scene.set(owner, "scale", Value::Pair([40.0; 2]));
    scene.set(owner, "position", Value::Pair([100.0, 60.0]));
    let red = [1.0, 0.0, 0.0, 1.0];
    for turn in [0.0, 30.0] {
        scene.set(owner, "rotation", Value::Number(turn));
        let pixels = scene.light();
        for x in [2, 160, 317] {
            for (y, is_bar) in [(2, true), (20, true), (24, false), (155, false), (159, true), (177, true)] {
                let is = at(&pixels, x, y);
                assert_eq!(is == red, is_bar, "{turn} {x} {y}: {is:?}");
            }
        }
        near(at(&pixels, 100, 60), FREE);
        // Beside the layer there is still nothing.
        near(at(&pixels, 300, 100), [0.0; 4]);
    }
    scene.turn_off(bars);
    near(at(&scene.light(), 160, 2), [0.0; 4]);
}

#[test]
fn bars_on_an_adjustment_layer_and_in_a_graph_are_the_same() {
    let (mut scene, layer) = white();
    scene.effect(layer, "cine_bars");
    let wanted = scene.light();
    let (mut scene, _) = white();
    let above = scene.add(LayerKind::Adjustment);
    scene.effect(above, "cine_bars");
    let below = scene.light();
    let (scene, layer) = white();
    let mut graph = Graph::on_layer(scene, layer);
    let node = graph.add("cine_bars", &[]);
    graph.chain(&[node]);
    let nodes = graph.scene.light();
    for is in [&below, &nodes] {
        for y in [0, 22, 23, 90, 156, 157, 179] {
            near(at(is, 100, y), at(&wanted, 100, y));
        }
    }
    // The node is drawn again when only the layer has moved.
    graph.scene.set(Thing::Layer(layer), "position", Value::Pair([160.0, 100.0]));
    let moved = graph.scene.light();
    for (y, wanted) in [(21, BAR), (22, BAR), (23, FREE), (156, FREE), (157, BAR)] {
        near(at(&moved, 100, y), wanted);
    }
}

#[test]
fn a_vignette_takes_light_away_at_the_corners_and_leaves_the_middle() {
    let (mut scene, layer) = white();
    let vignette = scene.effect_with(layer, "vignette", &[]);
    let pixels = scene.light();
    near(at(&pixels, 160, 90), FREE);
    // Half the amount is half of what the screen shows.
    let grey = light(0.5);
    near(at(&pixels, 0, 0), [grey, grey, grey, 1.0]);
    let side = at(&pixels, 32, 90)[0];
    assert!(side > grey && side < 1.0, "{side}");
    scene.set(vignette, "vignette", Value::Number(100.0));
    assert!(at(&scene.light(), 0, 0)[0] > 2.0);
    scene.set(vignette, "vignette", Value::Number(0.0));
    near(at(&scene.light(), 0, 0), FREE);
}

#[test]
fn a_vignette_has_a_centre_and_a_colour() {
    let color = ("vignette_color", Value::Color([1.0, 0.0, 0.0, 1.0]));
    let (mut scene, layer) = white();
    let vignette = scene.effect_with(layer, "vignette", &[number("vignette", -100.0), color]);
    near(at(&scene.light(), 0, 0), [1.0, light(0.25), light(0.25), 1.0]);
    scene.set(vignette, "center", Value::Pair([-159.0, -89.0]));
    let pixels = scene.light();
    near(at(&pixels, 0, 0), FREE);
    near(at(&pixels, 319, 179), [1.0, light(0.25), light(0.25), 1.0]);
}

#[test]
fn a_vignette_goes_with_its_layer_and_adds_nothing_beside_it() {
    let (mut scene, layer) = white();
    scene.effect(layer, "vignette");
    scene.set(Thing::Layer(layer), "scale", Value::Pair([50.0; 2]));
    let pixels = scene.light();
    near(at(&pixels, 0, 0), [0.0; 4]);
    let corner = at(&pixels, 82, 47);
    assert!(corner[0] < light(0.55) && corner[3] == 1.0, "{corner:?}");
    near(at(&pixels, 160, 90), FREE);
}

#[test]
fn a_vignette_and_the_one_in_grade_are_the_same_picture() {
    for [amount, midpoint, roundness, feather] in
        [[-50.0, 50.0, 0.0, 50.0], [-100.0, 80.0, 60.0, 100.0], [-70.0, 30.0, -80.0, 0.0], [40.0, 50.0, 100.0, 20.0]]
    {
        let values = [
            number("vignette", amount),
            number("vignette_midpoint", midpoint),
            number("vignette_roundness", roundness),
            number("vignette_feather", feather),
        ];
        let of = |kind| {
            let mut scene = Scene::of(SIZE);
            let layer = scene.solid([0.6, 0.5, 0.4, 1.0]);
            scene.effect_with(layer, kind, &values);
            scene.light().rgba
        };
        let most = of("vignette").iter().zip(of("grade")).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(most < 0.002, "{amount} {midpoint} {roundness} {feather}: {most}");
    }
}
