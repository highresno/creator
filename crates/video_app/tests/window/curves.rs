//! Curves and gradients in Properties: points and stops he adds, moves, pulls out and changes.

use crate::bench::Bench;
use app_project::content::{Curves, Gradient};
use app_project::{Address, Family, Thing, Value};
use app_ui_kit::tokens::{self, Type};
use egui::{Key, Modifiers, vec2};
use std::sync::Arc;

/// The square the curves are drawn in, without its edge, as in the prototype.
const LEFT: f32 = 1408.0;
const BOTTOM: f32 = 370.0;
const SIDE: f32 = 164.0;
/// The strip of a gradient, and where its stops are.
const STRIP: [f32; 2] = [1401.0, 177.0];
const WIDE: f32 = 178.0;
const STOPS: f32 = 197.0;

fn at(x: f32, y: f32) -> [f32; 2] {
    let place = egui::pos2(LEFT, BOTTOM) + vec2(x, -y) * SIDE;
    [place.x, place.y]
}

fn value(bench: &mut Bench, param: &str) -> Value {
    let app = &bench.window().desk.app;
    let effect = app.selected()[0].items.of(Family::Effect)[0].id;
    app.eval().value(&Address::new(Thing::Item(effect), param), app.now().unwrap()).unwrap()
}

fn curves(bench: &mut Bench) -> Arc<Curves> {
    let Value::Curves(curves) = value(bench, "curves") else { panic!("no curves") };
    curves
}

fn ramp(bench: &mut Bench) -> Arc<Gradient> {
    let Value::Gradient(ramp) = value(bench, "ramp") else { panic!("no gradient") };
    ramp
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn a_press_on_the_graph_makes_a_point_and_dragging_moves_it() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.curves"]);
    let [x, y] = at(0.3, 0.5);
    bench.press(x, y);
    bench.picture("curve_point");
    let points = curves(&mut bench).points(0).to_vec();
    assert!(points.len() == 3 && near(points[1][0], 0.3) && near(points[1][1], 0.5), "{points:?}");
    bench.drag([x, y], at(0.6, 0.2));
    let points = curves(&mut bench).points(0).to_vec();
    assert!(near(points[1][0], 0.6) && near(points[1][1], 0.2), "{points:?}");
    // Each is one step.
    bench.key(Modifiers::CTRL, Key::Z);
    assert!(near(curves(&mut bench).points(0)[1][0], 0.3));
    bench.key(Modifiers::CTRL, Key::Z);
    assert!(curves(&mut bench).is_straight());
}

#[test]
fn a_point_pulled_far_outside_is_gone_and_esc_brings_it_back() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.curves"]);
    let [x, y] = at(0.5, 0.8);
    bench.press(x, y);
    bench.carry([x, y], at(0.5, 1.3));
    bench.picture("curve_going");
    assert!(curves(&mut bench).is_straight());
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(curves(&mut bench).points(0).len(), 3);
    bench.let_go(at(0.5, 1.3));
    bench.drag([x, y], at(0.5, 1.3));
    assert!(curves(&mut bench).is_straight());
}

#[test]
fn each_colour_has_its_own_line_and_its_own_reset() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.curves"]);
    // The words decide where the button after them stands, and they may change.
    let all = bench.wide("curve.all", Type::Small) + 2.0 * (tokens::SPACE_2 + tokens::HAIRLINE);
    bench.press(1401.0 + all + tokens::SPACE_1 + 10.0, 179.0);
    let [x, y] = at(0.5, 0.8);
    bench.press(x, y);
    bench.press(1420.0, 179.0);
    bench.press(at(0.25, 0.5)[0], at(0.25, 0.5)[1]);
    // In, as a number.
    let after = bench.wide("curve.out", Type::Small);
    bench.press(1507.0 - after, 397.0);
    bench.write("51");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.picture("curves");
    let now = curves(&mut bench);
    let (all, red) = (now.points(0), now.points(1));
    assert!(near(all[1][0], 0.2) && red.len() == 3, "{all:?} {red:?}");
    bench.point(at(0.9, 0.1)[0], at(0.9, 0.1)[1]);
    bench.key(Modifiers::NONE, Key::Backspace);
    let now = curves(&mut bench);
    assert!(now.channel_is_straight(0) && !now.channel_is_straight(1));
    bench.press_right(x, y);
    bench.picture("curve_menu");
}

#[test]
fn a_press_on_the_strip_makes_a_stop_with_the_colour_that_was_there() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.gradient_map"]);
    let x = STRIP[0] + WIDE * 0.3;
    bench.press(x, STRIP[1]);
    bench.picture("ramp_stop");
    let now = ramp(&mut bench);
    assert!(now.stops.len() == 3 && near(now.stops[1].at, 0.3) && near(now.stops[1].color[0], 0.3), "{now:?}");
    // Past the last one, and then far under the strip.
    bench.drag([x, STOPS], [STRIP[0] + WIDE * 0.6, STOPS]);
    assert!(near(ramp(&mut bench).stops[1].at, 0.6));
    bench.drag([STRIP[0] + WIDE * 0.6, STOPS], [1500.0, 300.0]);
    assert_eq!(ramp(&mut bench).stops.len(), 2);
}

#[test]
fn a_stop_gets_its_colour_from_the_picker() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.gradient_map"]);
    bench.press_twice(STRIP[0], STOPS);
    bench.picture("ramp_colour");
    bench.press(1290.0, 474.0);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_right(1500.0, STRIP[1]);
    bench.picture("ramp_menu");
}

#[test]
fn how_much_there_is_of_each_tone_stands_behind_the_curve() {
    let mut bench = Bench::with(&["text.new"]);
    let app = &mut bench.window().desk.app;
    let layer = app.session.active.unwrap();
    let words = app_project::content::StyledText { text: "Tones".to_owned(), runs: Vec::new() };
    app.set_value(&Address::layer(layer, "text"), |_| Value::StyledText(words.clone().into())).unwrap();
    app.set_value(&Address::layer(layer, "text_color"), |_| Value::Color([0.2, 0.4, 0.8, 1.0])).unwrap();
    bench.window().desk.run("effect.curves");
    for _ in 0..40 {
        bench.settle();
        if bench.window().desk.thumbs.tones(layer).is_some() {
            break;
        }
    }
    bench.picture("curve_tones");
    let desk = &bench.window().desk;
    let most = |of: usize| {
        let tones = &desk.thumbs.tones(layer).unwrap().0[of];
        tones.iter().position(|n| *n == 1.0).unwrap()
    };
    assert_eq!([most(1), most(2), most(3)], [51, 102, 204]);
}

#[test]
fn a_value_that_does_nothing_is_grey() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.gaussian_blur"]);
    bench.press(1560.0, 276.0);
    bench.picture("grey_value");
}
