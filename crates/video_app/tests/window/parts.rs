//! What can be done with names, effects and values from their menus, on one layer and on several.

use crate::bench::Bench;
use app_project::{Address, Family, ItemId, LayerId, Thing, Value};
use egui::{Key, Modifiers};

const BLUR: &str = "effect.gaussian_blur";
/// The first effect in the list, and the names of two rows of Transform.
const EFFECT: [f32; 2] = [1300.0, 199.0];
const OPACITY: [f32; 2] = [1420.0, 205.0];
const ROTATION: [f32; 2] = [1420.0, 364.0];

fn kinds(bench: &mut Bench, layer: LayerId) -> Vec<String> {
    let app = &bench.window().desk.app;
    let items = app.store.project().layer(layer).unwrap().items.of(Family::Effect);
    items.iter().map(|i| i.kind.as_str().to_owned()).collect()
}

fn first(bench: &mut Bench, layer: LayerId) -> ItemId {
    bench.window().desk.app.store.project().layer(layer).unwrap().items.of(Family::Effect)[0].id
}

fn value(bench: &mut Bench, layer: LayerId, param: &str) -> Value {
    bench.window().desk.app.value_now(&Address::layer(layer, param)).unwrap()
}

fn named(bench: &mut Bench, thing: Thing) -> String {
    app_labels::thing(bench.window().desk.app.store.project(), thing)
}

/// Opens the menu of the first effect and presses the row at this height.
fn choose(bench: &mut Bench, y: f32) {
    bench.press_right(EFFECT[0], EFFECT[1]);
    bench.press(EFFECT[0] + 40.0, y);
}

#[test]
fn the_menu_of_an_effect_does_the_same_on_all_picked_layers() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"]);
    for command in [BLUR, "effect.curves"] {
        bench.window().desk.run(command);
    }
    bench.settle();
    let layers = bench.window().desk.app.targets();
    let all = |bench: &mut Bench| {
        let mut all: Vec<_> = layers.iter().map(|l| kinds(bench, *l)).collect();
        all.dedup();
        assert_eq!(all.len(), 1, "one layer is not like the others: {all:?}");
        all.remove(0)
    };
    bench.press_right(EFFECT[0], EFFECT[1]);
    bench.picture("effect_menu");
    bench.press(EFFECT[0] + 40.0, 338.0);
    assert_eq!(all(&mut bench), ["curves", "gaussian_blur"]);
    choose(&mut bench, 282.0);
    assert_eq!(all(&mut bench), ["curves", "curves", "gaussian_blur"]);
    choose(&mut bench, 375.0);
    assert_eq!(all(&mut bench), ["curves", "gaussian_blur"]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(all(&mut bench), ["curves", "curves", "gaussian_blur"], "one step for all of them");
}

#[test]
fn x_over_the_list_takes_the_picked_effect_away() {
    let mut bench = Bench::with(&["layer.new_solid", BLUR, "effect.curves"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    bench.press(EFFECT[0], EFFECT[1]);
    bench.key(Modifiers::NONE, Key::X);
    assert_eq!(kinds(&mut bench, layer), ["curves"]);
}

#[test]
fn an_effect_is_renamed_from_its_menu_and_backspace_brings_its_name_back() {
    let mut bench = Bench::with(&["layer.new_solid", BLUR]);
    let layer = bench.window().desk.app.session.active.unwrap();
    let effect = Thing::Item(first(&mut bench, layer));
    let before = named(&mut bench, effect);
    choose(&mut bench, 254.0);
    bench.write("Haze");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(named(&mut bench, effect), "Haze");
    bench.point(1260.0, EFFECT[1]);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(named(&mut bench, effect), before);
}

#[test]
fn a_changed_effect_is_put_back_from_its_menu() {
    let mut bench = Bench::with(&["layer.new_solid", BLUR]);
    let layer = bench.window().desk.app.session.active.unwrap();
    let radius = Address::new(Thing::Item(first(&mut bench, layer)), "radius");
    let before = bench.window().desk.app.value_now(&radius);
    bench.press(1540.0, 174.0);
    bench.write("77");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(bench.window().desk.app.value_now(&radius), Some(Value::Number(77.0)));
    choose(&mut bench, 217.0);
    assert_eq!(bench.window().desk.app.value_now(&radius), before);
}

#[test]
fn the_name_of_a_value_has_its_menu_and_backspace_puts_the_value_back() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.select_all"]);
    let layers = bench.window().desk.app.targets();
    bench.press(1560.0, OPACITY[1]);
    bench.write("40");
    bench.key(Modifiers::NONE, Key::Enter);
    for layer in &layers {
        assert_eq!(value(&mut bench, *layer, "opacity"), Value::Number(40.0));
    }
    bench.press_right(OPACITY[0], OPACITY[1]);
    bench.picture("value_menu_from_its_name");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.point(OPACITY[0], OPACITY[1]);
    bench.key(Modifiers::NONE, Key::Backspace);
    for layer in &layers {
        assert_eq!(value(&mut bench, *layer, "opacity"), Value::Number(100.0));
    }
}

#[test]
fn a_value_is_copied_followed_and_let_go_again() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    bench.point(OPACITY[0], OPACITY[1]);
    bench.window().desk.run("value.copy_value");
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.paste_value");
    assert_eq!(value(&mut bench, layer, "rotation"), Value::Number(100.0));
    bench.key(Modifiers::NONE, Key::Backspace);
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.paste_driver");
    bench.press(1560.0, OPACITY[1]);
    bench.write("30");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(value(&mut bench, layer, "rotation"), Value::Number(30.0), "it follows");
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.remove_driver");
    let rotation = Address::layer(layer, "rotation");
    let project = bench.window().desk.app.store.project().clone();
    assert!(project.prop(&rotation).unwrap().drivers.is_empty());
}

#[test]
fn code_on_a_value_is_turned_off_and_on_made_into_keys_and_taken_away() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    let rotation = Address::layer(layer, "rotation");
    let run = |bench: &mut Bench, command: &str| {
        bench.point(ROTATION[0], ROTATION[1]);
        bench.window().desk.run(command);
        bench.settle();
        let keys = bench.window().desk.app.store.project().prop(&rotation).unwrap().keys.len();
        (value(bench, layer, "rotation"), keys)
    };
    run(&mut bench, "value.expression");
    bench.write("time + 5");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(value(&mut bench, layer, "rotation"), Value::Number(5.0));
    assert_eq!(run(&mut bench, "value.expression_toggle"), (Value::Number(0.0), 0));
    assert_eq!(run(&mut bench, "value.expression_toggle"), (Value::Number(5.0), 0));
    let (now, keys) = run(&mut bench, "value.expression_bake");
    assert!(now == Value::Number(5.0) && keys > 1, "{now:?} with {keys} keys");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(run(&mut bench, "value.expression_remove"), (Value::Number(0.0), 0));
}

#[test]
fn a_layer_loses_its_parent_and_its_effects_from_the_menu_of_its_name() {
    let mut bench = Bench::with(&["layer.new_empty", "layer.new_solid", BLUR]);
    let layer = bench.window().desk.app.session.active.unwrap();
    bench.window().desk.run("layer.parent");
    bench.settle();
    bench.key(Modifiers::NONE, Key::ArrowDown);
    bench.key(Modifiers::NONE, Key::Enter);
    let parent = |bench: &mut Bench| bench.window().desk.app.store.project().layer(layer).unwrap().parent;
    assert!(parent(&mut bench).is_some());
    let mut row = |y: f32| {
        bench.press_right(1300.0, 85.0);
        bench.press(1340.0, y);
    };
    row(224.0);
    row(261.0);
    assert_eq!((parent(&mut bench), kinds(&mut bench, layer).len()), (None, 0));
    bench.press_right(1300.0, 85.0);
    bench.press(1340.0, 289.0);
    assert!(bench.window().desk.app.store.project().layer(layer).is_none(), "deleted");
}
