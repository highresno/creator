//! The viewer: handles, keys, rulers, guides and menus, with the pointer.
//! A new comp is 3840 x 2160 and lies from 177, 102 to 1040, 588 on the screen, 0.225 points for each of its pixels.

use crate::bench::Bench;
use app_commands::Guide;
use app_project::{Address, Axis, Value};
use egui::{Key, Modifiers, PointerButton, pos2};

const MIDDLE: [f32; 2] = [608.0, 345.0];

fn value(bench: &mut Bench, param: &str) -> Value {
    let app = &bench.window().desk.app;
    app.eval().value(&Address::layer(app.session.active.unwrap(), param), app.now().unwrap()).unwrap()
}

fn pair(bench: &mut Bench, param: &str) -> [f64; 2] {
    value(bench, param).pair().unwrap()
}

/// A solid half as large as the comp: its corners are at 392, 224 and 824, 466.
fn small_solid() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "scale");
    app.set_value(&at, |_| Value::Pair([50.0; 2])).unwrap();
    bench.settle();
    bench
}

#[test]
fn a_corner_scales_and_the_right_button_takes_it_back_without_a_menu() {
    let mut bench = small_solid();
    bench.picture("viewer_handles");
    bench.carry([824.0, 466.0], [932.0, 466.0]);
    bench.picture("viewer_scaling");
    let [x, y] = pair(&mut bench, "scale");
    assert!((x - 75.0).abs() < 1.0 && (y - 50.0).abs() < 0.5, "{x} {y}");
    bench.button(PointerButton::Secondary, pos2(932.0, 466.0), true);
    bench.button(PointerButton::Secondary, pos2(932.0, 466.0), false);
    bench.let_go([932.0, 466.0]);
    bench.picture("viewer_scaling_cancelled");
    assert_eq!(pair(&mut bench, "scale"), [50.0; 2]);
    assert_eq!(bench.window().desk.app.selected().len(), 1);
}

#[test]
fn outside_a_corner_turns_and_alt_on_the_anchor_moves_it() {
    let mut bench = small_solid();
    bench.carry([834.0, 476.0], [708.0, 545.0]);
    bench.picture("viewer_turning");
    bench.let_go([708.0, 545.0]);
    let turn = value(&mut bench, "rotation").number().unwrap();
    assert!(turn > 20.0 && turn < 60.0, "{turn}");
    bench.key(Modifiers::CTRL, Key::Z);
    bench.held(Modifiers::ALT);
    bench.carry(MIDDLE, [500.0, 300.0]);
    bench.picture("viewer_anchor");
    bench.let_go([500.0, 300.0]);
    bench.held(Modifiers::NONE);
    let [x, y] = pair(&mut bench, "position");
    assert!((x - 1440.0).abs() < 6.0 && (y - 880.0).abs() < 6.0, "{x} {y}");
}

#[test]
fn g_moves_all_that_is_picked_until_a_click_and_that_click_picks_nothing() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_empty", "layer.select_all"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    bench.point(708.0, 345.0);
    bench.picture("viewer_moving");
    bench.press(708.0, 345.0);
    let app = &bench.window().desk.app;
    assert!(!app.store.is_dragging());
    assert_eq!(app.selected().len(), 2);
    let all = app.target_values("position");
    let places: Vec<_> = all.iter().map(|a| app.eval().value(a, app.now().unwrap()).unwrap().pair().unwrap()).collect();
    assert!(places.iter().all(|[x, y]| (x - 1920.0 - 444.0).abs() < 4.0 && *y == 1080.0), "{places:?}");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(pair(&mut bench, "position"), [1920.0, 1080.0]);
}

#[test]
fn a_number_is_typed_while_it_moves_along_an_axis() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    bench.key(Modifiers::NONE, Key::X);
    bench.write("120");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(pair(&mut bench, "position"), [2040.0, 1080.0]);
    assert!(!bench.window().desk.app.store.is_dragging());
}

#[test]
fn a_click_somewhere_else_ends_g_and_does_nothing_there() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    bench.press(400.0, 740.0);
    let app = &bench.window().desk.app;
    assert!(!app.store.is_dragging());
    assert_eq!((app.selected().len(), app.session.frame.0), (1, 0));
}

#[test]
fn a_guide_is_pulled_out_of_the_ruler_moved_typed_and_dropped() {
    let mut bench = Bench::with(&["layer.new_solid", "view.rulers"]);
    let guides = |bench: &mut Bench| -> Vec<(Axis, i32)> {
        bench.window().desk.app.comp().unwrap().ruler_guides.iter().map(|g| (g.axis, g.at)).collect()
    };
    bench.drag([600.0, 78.0], [600.0, 300.0]);
    let there = guides(&mut bench);
    assert_eq!((there.len(), there[0].0), (1, Axis::Y));
    bench.picture("viewer_ruler_guide");
    bench.press_twice(300.0, 300.0);
    bench.picture("viewer_ruler_guide_typing");
    bench.write("50%");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(guides(&mut bench), [(Axis::Y, 1080)]);
    bench.click(PointerButton::Secondary, pos2(300.0, 355.0));
    bench.picture("viewer_ruler_guide_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.drag([300.0, 355.0], [300.0, 78.0]);
    assert!(guides(&mut bench).is_empty());
}

#[test]
fn guides_menus_and_the_round_menu_look_right() {
    let mut bench = Bench::with(&["layer.new_solid", "guide.thirds", "guide.r239", "guide.spiral", "guide.safe"]);
    bench.press(1194.0, 55.0);
    bench.picture("viewer_guides_menu");
    bench.press(1100.0, 157.0);
    assert_eq!(bench.window().desk.app.session.view.guides.len(), 1);
    assert!(!bench.window().desk.app.session.view.guides.contains(&Guide::Frame(app_commands::Shape::Scope)));
    bench.click(PointerButton::Secondary, pos2(600.0, 300.0));
    bench.picture("viewer_layer_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.click(PointerButton::Secondary, pos2(60.0, 300.0));
    bench.picture("viewer_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press(600.0, 300.0);
    bench.key(Modifiers::NONE, Key::I);
    bench.picture("viewer_key_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.key(Modifiers::NONE, Key::P);
    bench.harness.key_down(Key::Q);
    bench.settle();
    bench.point(600.0, 210.0);
    bench.picture("viewer_tools");
    bench.point(500.0, 300.0);
    bench.harness.key_up(Key::Q);
    bench.settle();
    assert_ne!(bench.window().desk.app.session.view_tool, app_commands::ViewTool::Pen);
    bench.picture("viewer_tool_box");
}

#[test]
fn clean_view_hides_what_lies_over_the_picture_and_it_can_not_be_grabbed() {
    let mut bench = small_solid();
    bench.window().desk.run("view.rulers");
    bench.window().desk.run("view.clean");
    bench.settle();
    bench.picture("viewer_clean");
    bench.drag([824.0, 466.0], [932.0, 466.0]);
    assert_eq!(pair(&mut bench, "scale"), [50.0; 2]);
}

#[test]
fn far_in_the_pixels_have_edges_and_far_out_a_layer_has_no_handles() {
    let mut bench = small_solid();
    bench.point(392.0, 224.0);
    bench.key(Modifiers::NONE, Key::Num8);
    bench.wheel(8.0, Modifiers::NONE);
    bench.picture("viewer_pixels");
    bench.key(Modifiers::NONE, Key::F);
    bench.wheel(-40.0, Modifiers::NONE);
    bench.picture("viewer_far_out");
}
