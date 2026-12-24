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
    let [opacity, rotation] = [row(202.0), row(364.0)];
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
    bench.press(1560.0, 364.0);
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
