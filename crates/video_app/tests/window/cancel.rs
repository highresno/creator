//! Esc or the right button in the middle of something he drags: it goes back to what it was, nothing that is picked is
//! let go of, and letting the button go afterwards changes nothing.

use crate::bench::Bench;
use app_project::{Address, Value};
use egui::{Key, Modifiers, PointerButton, pos2};

/// The horizontal place of a layer, in Properties.
const PLACE: [f32; 2] = [1500.0, 332.0];
/// In the ruler of the timeline, to the right of the playhead.
const RULER: [f32; 2] = [700.0, 660.0];
/// Between the names of the tracks and the clips.
const NAMES_EDGE: [f32; 2] = [285.0, 760.0];

/// Drags something in both ways he can change his mind. `now` = what must be as it was.
fn both_ways<T: PartialEq + std::fmt::Debug>(from: [f32; 2], now: impl Fn(&mut Bench) -> T) {
    for by_key in [true, false] {
        let mut bench = Bench::with(&["layer.new_solid"]);
        let (before, picked) = (now(&mut bench), bench.window().desk.app.targets());
        let to = [from[0] + 60.0, from[1]];
        bench.carry(from, to);
        assert_ne!(now(&mut bench), before, "nothing was dragged");
        if by_key {
            bench.harness.key_press(Key::Escape);
            bench.harness.step();
        } else {
            bench.button(PointerButton::Secondary, pos2(to[0], to[1]), true);
            bench.button(PointerButton::Secondary, pos2(to[0], to[1]), false);
        }
        assert_eq!(now(&mut bench), before, "by key: {by_key}");
        bench.point(to[0] + 40.0, to[1]);
        bench.let_go([to[0] + 40.0, to[1]]);
        assert_eq!(now(&mut bench), before, "let go afterwards, by key: {by_key}");
        assert_eq!(bench.window().desk.app.targets(), picked, "by key: {by_key}");
        bench.key(Modifiers::NONE, Key::Escape);
        assert!(bench.window().desk.app.targets().is_empty(), "the next Esc picks nothing");
    }
}

#[test]
fn a_value() {
    both_ways(PLACE, |bench| -> Value {
        let app = &bench.window().desk.app;
        let layer = app.comp().unwrap().draw_order()[0].id;
        app.eval().value(&Address::layer(layer, "position"), app.now().unwrap()).unwrap()
    });
}

#[test]
fn the_playhead() {
    both_ways(RULER, |bench| bench.window().desk.app.session.frame);
}

#[test]
fn the_width_of_the_names() {
    both_ways(NAMES_EDGE, |bench| {
        let window = bench.window();
        window.shell.kept(&window.desk).timeline.names_width
    });
}

#[test]
fn a_shape_he_draws() {
    let mut bench = Bench::with(&["layer.new_solid", "tool.rect"]);
    let count = |bench: &mut Bench| bench.window().desk.app.comp().unwrap().draw_order().len();
    bench.carry([400.0, 250.0], [600.0, 400.0]);
    bench.button(PointerButton::Secondary, pos2(600.0, 400.0), true);
    bench.button(PointerButton::Secondary, pos2(600.0, 400.0), false);
    bench.let_go([600.0, 400.0]);
    assert_eq!(count(&mut bench), 1);
    assert!(!app_ui_kit::menu::any_open(&bench.harness.ctx), "the right button opened a menu too");
}
