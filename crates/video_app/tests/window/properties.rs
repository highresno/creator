//! Properties: names, order, menus, code, and the fields of every kind of value.

use crate::bench::Bench;
use app_project::{Address, Family, LayerId, Thing, Value};
use egui::{Key, Modifiers};

const SOLID: &[&str] = &["layer.new_solid"];
const BLUR: &str = "effect.gaussian_blur";
/// Where the name of the layer stands, and a row of its Transform.
const NAME: [f32; 2] = [1285.0, 86.0];

fn active(bench: &mut Bench) -> LayerId {
    bench.window().desk.app.session.active.unwrap()
}

fn name(bench: &mut Bench, layer: LayerId) -> String {
    app_labels::thing(bench.window().desk.app.store.project(), Thing::Layer(layer))
}

fn value(bench: &mut Bench, param: &str) -> Value {
    let at = Address::layer(active(bench), param);
    let app = &bench.window().desk.app;
    app.eval().value(&at, app.now().unwrap()).unwrap()
}

fn effects(bench: &mut Bench) -> Vec<app_project::ItemId> {
    bench.window().desk.app.selected()[0].items.of(Family::Effect).iter().map(|i| i.id).collect()
}

#[test]
fn a_double_click_on_a_name_changes_it_where_it_stands() {
    let mut bench = Bench::with(SOLID);
    let layer = active(&mut bench);
    let before = name(&mut bench, layer);
    bench.press_twice(NAME[0], NAME[1]);
    bench.write("Sky");
    bench.picture("rename");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(name(&mut bench, layer), "Sky");
    bench.point(NAME[0], NAME[1]);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(name(&mut bench, layer), before);
}

#[test]
fn a_name_given_to_one_of_several_goes_to_all() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_empty", "layer.new_solid", "layer.select_all"]);
    bench.window().desk.run("layer.rename");
    bench.settle();
    bench.write("Sky #");
    bench.key(Modifiers::NONE, Key::Enter);
    let layers = bench.window().desk.app.targets();
    let mut names: Vec<_> = layers.into_iter().map(|l| name(&mut bench, l)).collect();
    names.sort();
    assert_eq!(names, ["Sky 1", "Sky 2", "Sky 3"]);
}

#[test]
fn an_effect_is_dragged_to_a_new_place_as_one_step() {
    let mut bench = Bench::with(&["layer.new_solid", BLUR, BLUR, BLUR]);
    let before = effects(&mut bench);
    bench.carry([1290.0, 198.0], [1290.0, 250.0]);
    bench.picture("reorder");
    bench.let_go([1290.0, 250.0]);
    let after = effects(&mut bench);
    assert_eq!(after, [before[1], before[2], before[0]]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(effects(&mut bench), before);
}

#[test]
fn the_menu_of_a_value_copies_it_and_lets_another_follow() {
    let mut bench = Bench::with(SOLID);
    let row = |y: f32| [1560.0, y];
    let [opacity, rotation] = [row(202.0), row(396.0)];
    bench.press_right(opacity[0], opacity[1]);
    bench.picture("value_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.point(opacity[0], opacity[1]);
    bench.window().desk.run("value.copy_value");
    bench.point(rotation[0], rotation[1]);
    bench.window().desk.run("value.paste_driver");
    bench.picture("driver");
    assert_eq!(value(&mut bench, "rotation"), Value::Number(100.0));
}

#[test]
fn an_equals_sign_in_a_number_opens_its_code() {
    let mut bench = Bench::with(SOLID);
    bench.press(1560.0, 396.0);
    bench.write("=");
    bench.write("10 + 2");
    bench.picture("code");
    assert_eq!(value(&mut bench, "rotation"), Value::Number(12.0), "it works while he types");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(value(&mut bench, "rotation"), Value::Number(12.0));
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(value(&mut bench, "rotation"), Value::Number(0.0), "one step");
}

#[test]
fn a_parent_is_found_by_its_name() {
    let mut bench = Bench::with(&["layer.new_empty", "layer.new_solid"]);
    bench.window().desk.run("layer.parent");
    bench.settle();
    bench.picture("parents");
    bench.key(Modifiers::NONE, Key::ArrowDown);
    bench.key(Modifiers::NONE, Key::Enter);
    let layer = active(&mut bench);
    assert!(bench.window().desk.app.store.project().layer(layer).unwrap().parent.is_some());
}

#[test]
fn with_no_layer_picked_the_comp_is_shown() {
    let mut bench = Bench::with(&["layer.new_solid", "edit.deselect"]);
    bench.picture("comp_settings");
}

const COLOR: [f32; 2] = [1565.0, 237.0];

fn color(bench: &mut Bench) -> [f64; 4] {
    let Value::Color(color) = value(bench, "solid_color") else { panic!("not a colour") };
    color
}

#[test]
fn a_colour_is_picked_and_all_of_it_is_one_step() {
    let mut bench = Bench::with(SOLID);
    bench.press(COLOR[0], COLOR[1]);
    bench.picture("picker");
    bench.drag([1300.0, 300.0], [1500.0, 290.0]);
    bench.drag([1300.0, 444.0], [1448.0, 444.0]);
    bench.picture("picker_blue");
    let [r, _, b, _] = color(&mut bench);
    assert!(b > 0.8 && r < 0.4, "blue: {:?}", color(&mut bench));
    // Outside keeps it, and the row does not open it again.
    bench.press(COLOR[0], COLOR[1]);
    assert_eq!(bench.window().desk.app.shelf.recent.len(), 1);
    assert!(!bench.window().desk.app.store.is_dragging());
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(color(&mut bench), [1.0; 4]);
}

#[test]
fn esc_brings_the_old_colour_back() {
    let mut bench = Bench::with(SOLID);
    bench.press(COLOR[0], COLOR[1]);
    bench.press(1450.0, 400.0);
    assert_ne!(color(&mut bench), [1.0; 4]);
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(color(&mut bench), [1.0; 4]);
    assert!(bench.window().desk.app.shelf.recent.is_empty());
}

#[test]
fn a_colour_can_be_written_and_kept() {
    let mut bench = Bench::with(SOLID);
    bench.press(COLOR[0], COLOR[1]);
    bench.press(1350.0, 474.0);
    bench.write("ff8a3d");
    bench.key(Modifiers::NONE, Key::Enter);
    let hex = app_ui_kit::tokens::picked(color(&mut bench));
    assert_eq!(hex.to_array(), [0xFF, 0x8A, 0x3D, 0xFF]);
    // Enter kept it and closed the picker.
    bench.press(COLOR[0], COLOR[1]);
    // The colour he wrote is now among the last ones, over the saved.
    bench.press(1520.0, 610.0);
    assert_eq!(bench.window().desk.app.shelf.swatches().len(), 10);
}

#[test]
fn the_picker_with_its_numbers() {
    let mut bench = Bench::with(SOLID);
    bench.window().desk.app.shelf.advanced = true;
    bench.press(COLOR[0], COLOR[1]);
    bench.press(1350.0, 330.0);
    bench.picture("picker_advanced");
}

#[test]
fn a_colour_is_taken_from_the_picture() {
    let mut bench = Bench::with(SOLID);
    let below = solid(&mut bench);
    bench.window().desk.app.set_value(&below, |_| Value::Color([0.2, 0.4, 0.8, 1.0])).unwrap();
    bench.window().desk.run("layer.new_solid");
    let top = Address::layer(active(&mut bench), "scale");
    bench.window().desk.app.set_value(&top, |_| Value::Pair([50.0, 50.0])).unwrap();
    // Not before the picture shows what is there now.
    bench.until("the lower layer is seen", |bench| bench.picture("loupe").at(230, 130)[0] < 100);
    bench.press(COLOR[0], COLOR[1]);
    bench.press(230.0, 130.0);
    // The pixels come from the card when it has time.
    bench.until("the pixels", |bench| color(bench) != [1.0; 4]);
    bench.picture("loupe");
    let [r, g, b, _] = color(&mut bench);
    assert!((r - 0.2).abs() < 0.01 && (g - 0.4).abs() < 0.01 && (b - 0.8).abs() < 0.01, "{r} {g} {b}");
    bench.key(Modifiers::NONE, Key::Enter);
    assert!(!bench.window().desk.app.store.is_dragging());
}

fn solid(bench: &mut Bench) -> Address {
    Address::layer(active(bench), "solid_color")
}

#[test]
fn a_click_on_the_layers_picture_changes_its_colour() {
    let mut bench = Bench::with(SOLID);
    bench.press(1244.0, 93.0);
    bench.press(1450.0, 200.0);
    bench.picture("picker_from_the_layer");
    assert_ne!(color(&mut bench), [1.0; 4]);
}

#[test]
fn a_label_can_have_any_colour() {
    let mut bench = Bench::with(SOLID);
    bench.window().desk.run("layer.label_colour");
    bench.settle();
    bench.picture("own_label_menu");
    bench.press(842.0, 730.0);
    bench.picture("own_label");
    bench.press(1000.0, 650.0);
    bench.press(700.0, 640.0);
    let layer = active(&mut bench);
    let label = bench.window().desk.app.store.project().layer(layer).and_then(|l| l.color.clone());
    assert!(label.is_some_and(|l| l.starts_with('#')));
}

#[test]
fn the_value_he_changes_by_hand_in_the_viewer_is_lit() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(500.0, 300.0);
    let layer = bench.window().desk.app.session.active.unwrap();
    let lit = |bench: &mut Bench, param| {
        let at = app_project::Address::layer(layer, param);
        bench.window().desk.app.is_changed_by_hand(&at)
    };
    bench.key(egui::Modifiers::NONE, egui::Key::S);
    bench.point(1270.0, 420.0);
    bench.settle();
    assert!(lit(&mut bench, "scale") && !lit(&mut bench, "rotation"));
    bench.picture("scaling");
    bench.key(egui::Modifiers::NONE, egui::Key::Enter);
    assert!(!lit(&mut bench, "scale"));
}
