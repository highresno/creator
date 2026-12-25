//! Text, vector layers and paint.

use crate::scene::{RED, Scene, near, sum};
use app_project::content::BrushStroke;
use app_project::{LayerId, LayerKind, Thing, Value};
use app_render::Shot;
use app_time::Frame;
use std::collections::BTreeSet;

fn stroke(points: &[[f64; 2]]) -> BrushStroke {
    BrushStroke {
        erase: false,
        size: 8.0,
        hardness: 1.0,
        opacity: 1.0,
        flow: 1.0,
        color: RED,
        points: points.iter().map(|[x, y]| [*x, *y, 1.0]).collect(),
    }
}

fn vector(scene: &mut Scene, form: &str, size: [f64; 2]) -> (LayerId, Thing) {
    let layer = scene.add(LayerKind::Vector);
    let shape =
        scene.shape(Thing::Layer(layer), form, &[("size", Value::Pair(size)), ("fill_color", Value::Color(RED))]);
    (layer, Thing::Item(shape))
}

/// Where the middle of a layer's own pixels is, for a layer as large as the comp.
fn middle(scene: &mut Scene, shape: Thing) {
    scene.set(shape, "position", Value::Pair([32.0, 16.0]));
}

#[test]
fn a_shape_covers_exactly_its_area() {
    let mut scene = Scene::new();
    let (layer, shape) = vector(&mut scene, "rectangle", [10.5, 4.0]);
    middle(&mut scene, shape);
    let is = scene.light();
    near(is.at(32, 16), [1.0, 0.0, 0.0, 1.0]);
    // Its edges are at 26.75 and 37.25.
    near(is.at(26, 16), [0.25, 0.0, 0.0, 0.25]);
    near(is.at(37, 16), [0.25, 0.0, 0.0, 0.25]);
    near(is.at(32, 13), [0.0; 4]);
    assert!((sum(&is) - 42.0).abs() < 0.01, "{}", sum(&is));
    scene.set(Thing::Layer(layer), "rotation", Value::Number(33.0));
    let turned = sum(&scene.light());
    assert!((turned - 42.0).abs() < 0.05, "turning it changed how much there is: {turned}");
    scene.set(shape, "form", Value::choice("ellipse"));
    let round = sum(&scene.light());
    assert!((round - 32.987).abs() < 0.25, "{round}");
}

#[test]
fn a_shape_is_sharp_however_much_it_is_scaled_up() {
    let mut scene = Scene::new();
    let (layer, shape) = vector(&mut scene, "rectangle", [0.2, 0.1]);
    middle(&mut scene, shape);
    scene.set(Thing::Layer(layer), "scale", Value::Pair([10_000.0, 10_000.0]));
    let is = scene.shown(1);
    near(is.at(22, 16), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(21, 16), [0.0; 4]);
    near(is.at(41, 16), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(42, 16), [0.0; 4]);
}

#[test]
fn an_effect_on_a_shape_keeps_the_ink_that_lies_outside_the_layer() {
    let mut scene = Scene::new();
    let (layer, shape) = vector(&mut scene, "rectangle", [8.0, 8.0]);
    // Left of the comp, and the layer moved so that it is seen.
    scene.set(shape, "position", Value::Pair([-10.0, 16.0]));
    scene.set(Thing::Layer(layer), "position", Value::Pair([62.0, 16.0]));
    near(scene.shown(1).at(20, 16), [1.0, 0.0, 0.0, 1.0]);
    let blur = Thing::Item(scene.effect(layer, "gaussian_blur"));
    scene.set(blur, "radius", Value::Number(1.0));
    near(scene.shown(1).at(20, 16), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_gradient_goes_from_one_colour_to_the_other_as_it_is_seen() {
    let mut scene = Scene::new();
    let (_, shape) = vector(&mut scene, "rectangle", [40.0, 20.0]);
    middle(&mut scene, shape);
    scene.set(shape, "fill", Value::choice("linear"));
    let is = scene.shown(1);
    let at = |x: u32| is.at(x, 16)[0];
    assert!(at(13) < 0.05 && at(50) > 0.95, "{} {}", at(13), at(50));
    assert!((at(32) - 0.5).abs() < 0.03, "{}", at(32));
}

#[test]
fn opacity_and_blend_modes_count_for_the_whole_layer() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    let (layer, shape) = vector(&mut scene, "rectangle", [10.0, 10.0]);
    middle(&mut scene, shape);
    let more = scene.shape(Thing::Layer(layer), "rectangle", &[("size", Value::Pair([10.0; 2]))]);
    scene.set(Thing::Item(more), "position", Value::Pair([34.0, 16.0]));
    scene.set(Thing::Item(more), "fill_color", Value::Color(RED));
    scene.set(Thing::Layer(layer), "opacity", Value::Number(50.0));
    let is = scene.light();
    // Where the two shapes lie over each other it is as red as elsewhere.
    near(is.at(28, 16), [1.0, 0.5, 0.5, 1.0]);
    near(is.at(33, 16), [1.0, 0.5, 0.5, 1.0]);
    scene.set(Thing::Layer(layer), "opacity", Value::Number(100.0));
    scene.set(Thing::Layer(layer), "blend", Value::choice("difference"));
    near(scene.shown(1).at(33, 16), [0.0, 1.0, 1.0, 1.0]);
    near(scene.shown(1).at(5, 16), [1.0; 4]);
}

#[test]
fn text_is_drawn_and_stands_still_while_he_types() {
    let mut scene = Scene::new();
    let layer = scene.add(LayerKind::Text);
    let text = Value::StyledText(std::sync::Arc::new(app_project::content::StyledText::plain("Hi")));
    scene.set(Thing::Layer(layer), "text", text);
    scene.set(Thing::Layer(layer), "font_size", Value::Number(24.0));
    scene.set(Thing::Layer(layer), "position", Value::Pair([10.0, 2.0]));
    scene.set(Thing::Layer(layer), "anchor", Value::Pair([0.0, 0.0]));
    let all = sum(&scene.light());
    assert!(all > 40.0, "no letters: {all}");
    // White, and just as far out on all sides as the letters are.
    let is = scene.light();
    let moment = app_project::Moment { comp: scene.comp, frame: 0.0 };
    let project = scene.store.project();
    let letters = app_text::text_picture(&app_project::Eval::new(project), &scene.sources.fonts, layer, moment, false);
    let ink = letters.unwrap().ink_bounds().unwrap() + kurbo::Vec2::new(10.0, 2.0);
    let seen = |x: u32, y: u32| is.at(x, y)[3] > 0.01;
    let across: Vec<u32> = (0..64).filter(|x| (0..32).any(|y| seen(*x, y))).collect();
    let down: Vec<u32> = (0..32).filter(|y| (0..64).any(|x| seen(x, *y))).collect();
    let ends = |all: &[u32]| (f64::from(*all.first().unwrap()), f64::from(*all.last().unwrap()) + 1.0);
    for ((from, to), (low, high)) in [(ends(&across), (ink.x0, ink.x1)), (ends(&down), (ink.y0, ink.y1))] {
        assert!((from - low).abs() <= 1.0 && (to - high).abs() <= 1.0, "{from} to {to}, the letters {low} to {high}");
    }
    assert!(is.rgba.as_chunks::<4>().0.contains(&[1.0; 4]), "not white");
    let animator = scene.edit(|e| app_text::add_change(e, layer, None, "opacity", Frame(0)));
    scene.set(Thing::Item(animator), "opacity", Value::Number(0.0));
    let shot = scene.shot();
    let moved = sum(&scene.shown_as(&shot));
    let still = sum(&scene.shown_as(&Shot { at_work: Some(layer), ..shot }));
    assert!(moved < still, "{moved} {still}");
}

#[test]
fn a_brush_stroke_counts_once_and_the_eraser_takes_away_from_its_own_layer_only() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    let layer = Thing::Layer(scene.add(LayerKind::Paint));
    // There and back again.
    scene.stroke(layer, BrushStroke { opacity: 0.5, ..stroke(&[[10.0, 16.0], [50.0, 16.0], [10.0, 16.0]]) });
    near(scene.light().at(30, 16), [1.0, 0.5, 0.5, 1.0]);
    near(scene.light().at(30, 10), [1.0; 4]);
    scene.stroke(layer, BrushStroke { erase: true, ..stroke(&[[30.0, 0.0], [30.0, 31.0]]) });
    near(scene.light().at(30, 16), [1.0; 4]);
    near(scene.light().at(20, 16), [1.0, 0.5, 0.5, 1.0]);
    scene.set(layer, "end", Value::Number(10.0));
    near(scene.light().at(40, 16), [1.0; 4]);
    let shot = Shot { at_work: layer_of(layer), ..scene.shot() };
    assert!(scene.shown_as(&shot).at(40, 16)[1] < 0.9, "all of it is seen while he paints");
}

#[test]
fn the_drawings_before_and_after_are_faint_and_only_when_he_asks() {
    let mut scene = Scene::new();
    let layer = Thing::Layer(scene.add(LayerKind::Paint));
    let at = app_project::Address::new(layer, "drawing");
    for (frame, x) in [(0, 10.0), (10, 30.0), (20, 50.0)] {
        // The first one goes there and back again: it is no less faint for that.
        let lines = stroke(&[[x, 4.0], [x, 28.0], [x, 4.0]]);
        scene.edit(|e| app_paint::paint(e, &at, Frame(frame), Frame(0), lines, true));
    }
    let shot = Shot { frame: 10.0, ..scene.shot() };
    let alone = scene.shown_as(&shot);
    assert_eq!([10, 30, 50].map(|x| alone.at(x, 16)[3] > 0.5), [false, true, false]);
    let is = scene.shown_as(&Shot { onion: Some(layer), ..shot });
    for x in [10, 50] {
        assert!((is.at(x, 16)[3] - 0.25).abs() < 0.02, "{:?}", is.at(x, 16));
    }
    // Each has a tint of its own: warm before, cold after.
    let [before, after] = [10, 50].map(|x| is.at(x, 16));
    assert!(before[0] > before[2] * 1.5 && after[2] > after[0] * 1.5, "{before:?} {after:?}");
    near(is.at(30, 16), alone.at(30, 16));
}

#[test]
fn a_soft_brush_fades_from_its_middle() {
    let mut scene = Scene::new();
    let layer = Thing::Layer(scene.add(LayerKind::Paint));
    scene.stroke(layer, BrushStroke { hardness: 0.0, size: 20.0, ..stroke(&[[32.0, 16.0], [32.0, 16.0]]) });
    let is = scene.light();
    let at = |x: u32| is.at(x, 16)[3];
    assert!(at(32) > at(36) && at(36) > at(40) && at(40) > 0.0 && at(43) < 0.01, "{} {} {}", at(32), at(36), at(40));
}

#[test]
fn only_the_soloed_layers_are_seen() {
    let mut scene = Scene::new();
    let red = scene.solid(RED);
    scene.solid([1.0; 4]);
    let shot = Shot { solo: Some(BTreeSet::from([red])), ..scene.shot() };
    near(scene.shown_as(&shot).at(5, 5), [1.0, 0.0, 0.0, 1.0]);
}

/// Pressure makes it a row of touches that lie over each other. Its edge is still that of one shape.
#[test]
fn a_stroke_with_pressure_has_a_clean_edge() {
    let mut scene = Scene::new();
    let layer = Thing::Layer(scene.add(LayerKind::Paint));
    let points = vec![[8.0, 16.5, 1.0], [30.0, 16.5, 0.995], [56.0, 16.5, 1.0]];
    scene.stroke(layer, BrushStroke { points, ..stroke(&[]) });
    let is = scene.light();
    for x in 12..52 {
        let [above, below] = [12, 20].map(|y| is.at(x, y)[3]);
        assert!((0.44..0.53).contains(&above) && (0.44..0.53).contains(&below), "at {x}: {above} {below}");
        near(is.at(x, 16), [1.0, 0.0, 0.0, 1.0]);
    }
}

fn layer_of(thing: Thing) -> Option<LayerId> {
    if let Thing::Layer(id) = thing { Some(id) } else { None }
}
