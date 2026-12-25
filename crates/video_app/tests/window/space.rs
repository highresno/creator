//! Layers in space in the viewer: their arrows, the look from outside, and the camera.
//! A new comp is 3840 x 2160 and lies from 177, 102 to 1040, 588 on the screen, 0.225 points for each of its pixels.

use crate::bench::Bench;
use app_project::{Address, LayerKind, Value};
use egui::{Event, Key, Modifiers, PointerButton, pos2};

const MIDDLE: [f32; 2] = [608.0, 345.0];

fn number(bench: &mut Bench, param: &str) -> f64 {
    let app = &bench.window().desk.app;
    app.eval().value(&Address::layer(app.session.active.unwrap(), param), app.now().unwrap()).unwrap().number().unwrap()
}

fn set(bench: &mut Bench, param: &str, value: Value) {
    let app = &mut bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), param);
    app.set_value(&at, |_| value.clone()).unwrap();
}

/// Half as large as the comp, and a little turned.
fn deep_solid() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid", "layer.three_d"]);
    set(&mut bench, "scale", Value::Pair([50.0; 2]));
    set(&mut bench, "rotation_y", Value::Number(35.0));
    set(&mut bench, "solid_color", Value::Color([0.2, 0.3, 0.6, 1.0]));
    bench.settle();
    bench
}

#[test]
fn the_arrow_of_an_axis_is_dragged_and_z_goes_straight_away() {
    let mut bench = deep_solid();
    bench.picture("space_handles");
    // X points to the right from the anchor, Z up and to the right.
    bench.carry([MIDDLE[0] + 30.0, MIDDLE[1]], [MIDDLE[0] + 75.0, MIDDLE[1] + 40.0]);
    bench.picture("space_moving_x");
    bench.let_go([MIDDLE[0] + 75.0, MIDDLE[1] + 40.0]);
    let app = &bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "position");
    let [x, y] = app.eval().value(&at, app.now().unwrap()).unwrap().pair().unwrap();
    assert!((x - 2120.0).abs() < 6.0 && y == 1080.0, "{x} {y}");
    bench.key(Modifiers::CTRL, Key::Z);
    bench.drag([MIDDLE[0] + 21.0, MIDDLE[1] - 21.0], [MIDDLE[0] + 81.0, MIDDLE[1] - 81.0]);
    assert!(number(&mut bench, "position_z") > 300.0);
}

#[test]
fn r_and_an_axis_tilts_it_and_z_moves_it_by_a_number() {
    let mut bench = deep_solid();
    bench.point(700.0, 345.0);
    bench.key(Modifiers::NONE, Key::R);
    bench.key(Modifiers::NONE, Key::X);
    bench.point(690.0, 380.0);
    bench.picture("space_tilting");
    bench.write("40");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(number(&mut bench, "rotation_x"), 40.0);
    bench.key(Modifiers::NONE, Key::G);
    bench.key(Modifiers::NONE, Key::Z);
    bench.write("900");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(number(&mut bench, "position_z"), 900.0);
}

fn pull_back(bench: &mut Bench) {
    bench.button(PointerButton::Middle, pos2(600.0, 280.0), true);
    bench.point(500.0, 300.0);
    bench.button(PointerButton::Middle, pos2(500.0, 300.0), false);
    bench.settle();
}

/// Drags with the middle button, from 500, 300 to 100 to the right and 20 up.
fn pull_middle(bench: &mut Bench, keys: Modifiers) {
    bench.held(keys);
    bench.button(PointerButton::Middle, pos2(500.0, 300.0), true);
    bench.point(600.0, 280.0);
    bench.button(PointerButton::Middle, pos2(600.0, 280.0), false);
    bench.held(Modifiers::NONE);
    bench.settle();
}

#[test]
fn the_middle_button_pans_the_picture_of_the_comp_with_shift_and_without() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    set(&mut bench, "scale", Value::Pair([50.0; 2]));
    set(&mut bench, "solid_color", Value::Color([0.9, 0.2, 0.2, 1.0]));
    bench.settle();
    // The left edge of the solid is at 393, so 420 is in it until the picture goes 100 to the right.
    let is_red = |bench: &mut Bench, name: &str, x: u32| {
        let [r, g, _] = bench.picture(name).at(x, 300);
        r > 150 && g < 100
    };
    assert!(is_red(&mut bench, "space_pan_before", 420));
    pull_middle(&mut bench, Modifiers::NONE);
    assert!(!is_red(&mut bench, "space_pan_flat", 420), "a flat comp pans with the button alone");
    pull_back(&mut bench);
    assert!(is_red(&mut bench, "space_pan_back", 420));
    bench.window().desk.run("layer.three_d");
    bench.settle();
    pull_middle(&mut bench, Modifiers::SHIFT);
    assert!(bench.window().desk.app.free_view().is_none(), "he still sees what the camera films");
    assert!(!is_red(&mut bench, "space_pan_shift", 420));
    pull_back(&mut bench);
    pull_middle(&mut bench, Modifiers::NONE);
    assert!(bench.window().desk.app.free_view().is_none(), "the mouse alone never goes out of it");
    assert!(!is_red(&mut bench, "space_pan_deep", 420));
}

#[test]
fn space_is_looked_at_from_outside_and_walked_around() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.select_all", "layer.new_camera"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    let solids: Vec<_> = {
        let comp = bench.window().desk.app.comp().unwrap();
        comp.layers().filter(|l| l.kind == LayerKind::Solid).map(|l| l.id).collect()
    };
    for (layer, z, color) in [(solids[0], -600.0, [0.8, 0.3, 0.2, 1.0]), (solids[1], 700.0, [0.2, 0.5, 0.8, 1.0])] {
        bench.window().desk.app.pick_one(Some(layer), false);
        set(&mut bench, "position_z", Value::Number(z));
        set(&mut bench, "scale", Value::Pair([60.0; 2]));
        set(&mut bench, "solid_color", Value::Color(color));
    }
    bench.settle();
    let filmed = bench.picture("space_filmed");
    bench.key(Modifiers::NONE, Key::Num0);
    bench.settle();
    assert!(bench.window().desk.app.free_view().is_some());
    let outside = bench.picture("space_from_outside");
    assert_ne!(outside.at(MIDDLE[0] as u32, 200), filmed.at(MIDDLE[0] as u32, 200));
    let before = bench.window().desk.app.free_view().unwrap();
    pull_middle(&mut bench, Modifiers::SHIFT);
    assert!(bench.window().desk.app.free_view().unwrap() == before, "Shift moves the picture, not him");
    pull_middle(&mut bench, Modifiers::NONE);
    let after = bench.window().desk.app.free_view().unwrap();
    assert!(before != after);
    bench.settle();
    bench.picture("space_walked");
    bench.key(Modifiers::CTRL | Modifiers::ALT, Key::Num0);
    bench.settle();
    assert!(bench.window().desk.app.free_view().is_none(), "the camera films what he saw");
    bench.picture("space_camera_here");
}

#[test]
fn a_camera_has_its_own_values_and_is_seen_as_the_frame_it_films() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_camera"]);
    bench.picture("space_camera_picked");
    set(&mut bench, "dof", Value::Bool(true));
    bench.settle();
    bench.picture("space_camera_focus");
    bench.point(900.0, 760.0);
    bench.press_right(900.0, 840.0);
    bench.picture("space_new_layers");
}

/// A number key at the side as Windows says it, with Num Lock and without.
fn press_side(bench: &mut Bench, says: Key, under: Key) {
    for pressed in [true, false] {
        let key =
            Event::Key { key: says, physical_key: Some(under), pressed, repeat: false, modifiers: Modifiers::NONE };
        bench.harness.event(key);
        bench.harness.step();
    }
    bench.settle();
}

#[test]
fn the_number_keys_at_the_side_look_from_a_side_with_num_lock_and_without() {
    let with = [(Key::Num1, Key::Num1), (Key::Num3, Key::Num3), (Key::Num7, Key::Num7), (Key::Num9, Key::Num9)];
    let without = [(Key::End, Key::Num1), (Key::PageDown, Key::Num3), (Key::Home, Key::Num7), (Key::PageUp, Key::Num9)];
    for (lock, keys, zero) in [("on", with, Key::Num0), ("off", without, Key::Insert)] {
        let mut bench = deep_solid();
        bench.point(MIDDLE[0], MIDDLE[1]);
        let is_free = |bench: &mut Bench| bench.window().desk.app.free_view().is_some();
        let mut seen = Vec::new();
        for ((says, under), name) in keys.into_iter().zip(["front", "right", "top", "bottom"]) {
            press_side(&mut bench, says, under);
            assert!(is_free(&mut bench), "{name}, Num Lock {lock}");
            bench.picture(&format!("space_{name}_{lock}"));
            seen.push(bench.window().desk.app.free_view().unwrap().place().z.map(|n| n.round() + 0.0));
        }
        assert_eq!(seen, [[0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]], "Num Lock {lock}");
        press_side(&mut bench, zero, Key::Num0);
        assert!(!is_free(&mut bench), "back to the camera, Num Lock {lock}");
        press_side(&mut bench, zero, Key::Num0);
        assert!(is_free(&mut bench), "and out again, Num Lock {lock}");
    }
}

#[test]
fn a_number_is_typed_at_the_side_without_num_lock_while_a_layer_moves() {
    let mut bench = deep_solid();
    bench.point(700.0, 345.0);
    bench.key(Modifiers::NONE, Key::G);
    bench.key(Modifiers::NONE, Key::Z);
    for (says, under) in [(Key::PageUp, Key::Num9), (Key::Insert, Key::Num0), (Key::Insert, Key::Num0)] {
        press_side(&mut bench, says, under);
    }
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(number(&mut bench, "position_z"), 900.0);
}

#[test]
fn num_1_is_the_whole_size_where_nothing_stands_in_space() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    press_side(&mut bench, Key::End, Key::Num1);
    assert!((bench.window().shell.viewer_zoom() - 1.0).abs() < 1e-3);
}
