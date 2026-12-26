//! Layers in space in the viewer: their arrows, the look from outside, and the camera.
//! A new comp is 3840 x 2160 and lies from 177, 102 to 1040, 588 on the screen, 0.225 points for each of its pixels.

use crate::bench::Bench;
use app_project::{Address, LayerKind, Value};
use egui::{Event, Key, Modifiers, PointerButton, pos2};

const MIDDLE: [f32; 2] = [608.0, 345.0];
/// The film in the corner: its right and bottom edge, and how wide it is.
const CORNER: (f32, f32, f32) = (1194.0, 605.0, 293.0);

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
    // X points to the right from the anchor. Z points straight away, so it is the button round the anchor.
    bench.carry([MIDDLE[0] + 30.0, MIDDLE[1]], [MIDDLE[0] + 75.0, MIDDLE[1] + 40.0]);
    bench.picture("space_moving_x");
    bench.let_go([MIDDLE[0] + 75.0, MIDDLE[1] + 40.0]);
    let app = &bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "position");
    let [x, y] = app.eval().value(&at, app.now().unwrap()).unwrap().pair().unwrap();
    assert!((x - 2120.0).abs() < 6.0 && y == 1080.0, "{x} {y}");
    bench.key(Modifiers::CTRL, Key::Z);
    bench.drag([MIDDLE[0] + 7.0, MIDDLE[1] - 7.0], [MIDDLE[0] + 67.0, MIDDLE[1] - 67.0]);
    assert!(number(&mut bench, "position_z") > 300.0);
}

#[test]
fn the_arrows_turn_with_the_view_and_are_pulled_where_they_point() {
    let mut bench = deep_solid();
    let app = &mut bench.window().desk.app;
    app.look_from(app_commands::Side::Front);
    let around = app.orbit_middle().unwrap();
    for (i, by) in [[-14.0, -6.0], [-26.0, -14.0], [200.0, 30.0], [-120.0, -30.0]].into_iter().enumerate() {
        bench.window().desk.app.orbit(around, by);
        bench.picture(&format!("space_arrows_{i}"));
    }
    // Along the arrow of Z, as it is seen now.
    let held = bench.window().desk.app.held_layers().unwrap();
    let ([x, y], was) = (held.deep.unwrap().run(app_commands::Way::Z).by, number(&mut bench, "position_z"));
    let long = x.hypot(y);
    let [x, y] = [x / long, y / long].map(|n| n as f32);
    // From outside the layer he walks around is in the middle of the panel.
    let on = |far: f32| [576.0 + x * far, 340.0 + y * far];
    bench.drag(on(25.0), on(65.0));
    let now = number(&mut bench, "position_z");
    assert!(now - was > 100.0, "{was} {now}");
}

/// The hand goes on to the right, out of the window, and in again from the left as the app sent the pointer.
fn over_the_side(bench: &mut Bench, y: f32) {
    let right = bench.harness.ctx.viewport_rect().right();
    bench.point(right - 1.0, y);
    bench.point(4.0, y);
}

#[test]
fn what_is_dragged_goes_on_when_the_pointer_comes_in_at_the_other_side() {
    let mut bench = deep_solid();
    let (arrow, y) = ([MIDDLE[0] + 7.0, MIDDLE[1] - 7.0], MIDDLE[1] - 7.0);
    bench.carry(arrow, [arrow[0] + 200.0, y]);
    let near = number(&mut bench, "position_z");
    over_the_side(&mut bench, y);
    let side = number(&mut bench, "position_z");
    bench.point(204.0, y);
    let far = number(&mut bench, "position_z");
    assert!(near > 100.0 && side > near, "{near} {side}");
    assert!((far - side - near).abs() < 2.0, "200 points are as far on both sides: {near} {side} {far}");
    bench.let_go([204.0, y]);
    assert_eq!(number(&mut bench, "position_z"), far);
    // The next one begins where the pointer is.
    bench.key(Modifiers::CTRL, Key::Z);
    bench.drag(arrow, [arrow[0] + 200.0, y]);
    assert!((number(&mut bench, "position_z") - near).abs() < 1.0);
    // With a key it is the same, and the right button takes it back.
    let before = number(&mut bench, "position_z");
    bench.point(700.0, y);
    bench.key(Modifiers::NONE, Key::G);
    bench.key(Modifiers::NONE, Key::Z);
    over_the_side(&mut bench, y);
    let side = number(&mut bench, "position_z");
    bench.point(204.0, y);
    assert!(side > before && number(&mut bench, "position_z") > side);
    bench.click(PointerButton::Secondary, pos2(204.0, y));
    assert_eq!(number(&mut bench, "position_z"), before);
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
    bench.key(Modifiers::NONE, Key::Num5);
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

#[test]
fn num_5_goes_in_and_out_of_3d_and_num_0_only_to_the_camera() {
    // Without Num Lock Windows says Clear for 5 and Insert for 0.
    for (lock, five, zero) in [("on", Key::Num5, Key::Num0), ("off", Key::Clear, Key::Insert)] {
        let mut bench = deep_solid();
        bench.point(MIDDLE[0], MIDDLE[1]);
        let is_free = |bench: &mut Bench| bench.window().desk.app.free_view().is_some();
        press_side(&mut bench, zero, Key::Num0);
        assert!(!is_free(&mut bench), "0 never goes into 3D, Num Lock {lock}");
        assert_eq!(bench.window().desk.why_not("view.camera").map(|r| r.0), Some("already_there"));
        for wanted in [true, false, true] {
            press_side(&mut bench, five, Key::Num5);
            assert_eq!(is_free(&mut bench), wanted, "Num Lock {lock}");
        }
        bench.picture(&format!("space_num_5_{lock}"));
        press_side(&mut bench, zero, Key::Num0);
        assert!(!is_free(&mut bench), "0 goes to the camera, Num Lock {lock}");
        // Straight from a side is in the 3D view too.
        press_side(&mut bench, Key::Num1, Key::Num1);
        assert!(is_free(&mut bench));
        press_side(&mut bench, five, Key::Num5);
        assert!(!is_free(&mut bench), "5 goes out from a side too, Num Lock {lock}");
    }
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

/// A red solid far away and turned, a green flat one low at the left in the film, and a camera.
fn from_outside() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_camera", "layer.new_solid"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    set(&mut bench, "three_d", Value::Bool(false));
    set(&mut bench, "scale", Value::Pair([25.0; 2]));
    set(&mut bench, "position", Value::Pair([600.0, 1800.0]));
    set(&mut bench, "solid_color", Value::Color([0.1, 0.8, 0.2, 1.0]));
    let red = {
        let comp = bench.window().desk.app.comp().unwrap();
        comp.layers().find(|l| l.kind == LayerKind::Solid && l.is_in_space()).map(|l| l.id)
    };
    bench.window().desk.app.pick_one(red, false);
    set(&mut bench, "scale", Value::Pair([60.0; 2]));
    set(&mut bench, "solid_color", Value::Color([0.8, 0.2, 0.2, 1.0]));
    bench.window().desk.app.pick_one(None, false);
    bench.key(Modifiers::NONE, Key::Num5);
    bench.settle();
    bench
}

fn corner_picture(bench: &mut Bench) -> app_commands::CameraPicture {
    bench.window().desk.app.session.view.camera_picture
}

#[test]
fn the_film_is_seen_small_in_a_corner_from_outside() {
    let mut bench = from_outside();
    let seen = bench.picture("camera_picture");
    let is_red = |[r, g, _]: [u8; 3]| r > 150 && g < 100;
    let is_green = |[r, g, _]: [u8; 3]| g > 150 && r < 100;
    // In the corner at the bottom right: the red one in the middle, the flat green one low at the left.
    let (right, bottom, wide) = CORNER;
    let at = |x: f32, y: f32| [(right - wide * (1.0 - x)) as u32, (bottom - wide * 9.0 / 16.0 * (1.0 - y)) as u32];
    let [x, y] = at(0.5, 0.5);
    assert!(is_red(seen.at(x, y)), "{:?}", seen.at(x, y));
    let [x, y] = at(0.15, 0.84);
    assert!(is_green(seen.at(x, y)), "{:?}", seen.at(x, y));
    bench.window().desk.run("view.camera_picture");
    assert!(!is_red(bench.picture("camera_picture_off").at(at(0.5, 0.5)[0], at(0.5, 0.5)[1])));
}

#[test]
fn the_small_film_goes_to_another_corner_and_grows_and_esc_takes_it_back() {
    let mut bench = from_outside();
    let (right, bottom, wide) = CORNER;
    let middle = [right - wide / 2.0, bottom - wide * 9.0 / 32.0];
    bench.carry(middle, [400.0, 250.0]);
    bench.picture("camera_picture_carried");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([400.0, 250.0]);
    let start = corner_picture(&mut bench);
    assert!(start.at_right && start.at_bottom, "Esc");
    assert!(bench.window().desk.app.free_view().is_some());
    let inner = [right - wide + 3.0, bottom - wide * 9.0 / 16.0 + 3.0];
    bench.drag(inner, [inner[0] - 80.0, inner[1] - 45.0]);
    assert!(corner_picture(&mut bench).wide > start.wide * 1.2, "it is larger");
    bench.picture("camera_picture_larger");
    bench.drag(middle, [400.0, 480.0]);
    let there = corner_picture(&mut bench);
    assert!(!there.at_right && there.at_bottom);
    bench.picture("camera_picture_left");
}

#[test]
fn a_click_on_the_small_film_picks_the_camera_and_two_go_into_it() {
    let mut bench = from_outside();
    let (right, bottom, wide) = CORNER;
    let [x, y] = [right - wide / 2.0, bottom - wide * 9.0 / 32.0];
    bench.press(x, y);
    let app = &bench.window().desk.app;
    assert_eq!(app.session.active, app.filming_camera());
    assert!(app.free_view().is_some());
    bench.picture("camera_picture_picked");
    bench.press_right(x, y);
    bench.picture("camera_picture_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_twice(x, y);
    assert!(bench.window().desk.app.free_view().is_none(), "he sees through the camera");
}

#[test]
fn a_drag_of_the_small_film_ends_when_he_leaves_the_3d_view() {
    let mut bench = from_outside();
    let before = corner_picture(&mut bench);
    let (right, bottom, wide) = CORNER;
    let inner = [right - wide + 3.0, bottom - wide * 9.0 / 16.0 + 3.0];
    for (from, to) in
        [([right - wide / 2.0, bottom - 80.0], [300.0, 250.0]), (inner, [inner[0] - 90.0, inner[1] - 50.0])]
    {
        bench.carry(from, to);
        bench.key(Modifiers::NONE, Key::Num0);
        assert!(bench.window().desk.app.free_view().is_none());
        bench.let_go(to);
        bench.key(Modifiers::NONE, Key::Num5);
        assert!(bench.window().desk.app.free_view().is_some());
        assert_eq!(corner_picture(&mut bench), before);
    }
}

#[test]
fn a_colour_is_taken_from_the_small_film_as_he_sees_it() {
    let mut bench = from_outside();
    let red = {
        let app = &mut bench.window().desk.app;
        let red = app.comp().unwrap().layers().find(|l| l.kind == LayerKind::Solid && l.is_in_space()).map(|l| l.id);
        app.pick_one(red, false);
        red
    };
    // The field of the colour in Properties.
    bench.press(1565.0, 237.0);
    let (right, bottom, wide) = CORNER;
    let color = |bench: &mut Bench| {
        let app = &bench.window().desk.app;
        let at = Address::layer(red.unwrap(), "solid_color");
        let Some(Value::Color(color)) = app.eval().value(&at, app.now().unwrap()) else { panic!("no colour") };
        color
    };
    let before = color(&mut bench);
    // The green one is only in the film. The pixels come from the card when it has time.
    bench.press(right - wide * 0.85, bottom - wide * 9.0 / 16.0 * 0.16);
    bench.until("the pixels", |bench| color(bench) != before);
    bench.picture("camera_picture_loupe");
    let [r, g, _, _] = color(&mut bench);
    assert!(g > 0.7 && r < 0.2, "{r} {g}");
    assert_eq!(bench.window().desk.app.session.active, red, "nothing else is picked");
}
