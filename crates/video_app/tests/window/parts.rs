//! What can be done with names, effects and values from their menus, on one layer and on several.

use crate::bench::Bench;
use app_project::{Address, Family, ItemId, LayerId, Thing, Value};
use egui::{Key, Modifiers};

const BLUR: &str = "effect.gaussian_blur";
/// The first effect in the list, and the names of two rows of Transform.
const EFFECT: [f32; 2] = [1300.0, 199.0];
const OPACITY: [f32; 2] = [1420.0, 205.0];
const ROTATION: [f32; 2] = [1420.0, 396.0];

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
    bench.press(EFFECT[0] + 40.0, 403.0);
    assert_eq!(all(&mut bench), ["curves", "gaussian_blur"]);
    choose(&mut bench, 347.0);
    assert_eq!(all(&mut bench), ["curves", "curves", "gaussian_blur"]);
    choose(&mut bench, 440.0);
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
    choose(&mut bench, 319.0);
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
    row(196.0);
    row(261.0);
    assert_eq!((parent(&mut bench), kinds(&mut bench, layer).len()), (None, 0));
    bench.press_right(1300.0, 85.0);
    bench.press(1340.0, 289.0);
    assert!(bench.window().desk.app.store.project().layer(layer).is_none(), "deleted");
}

/// Over the panel, beside the values.
const PROPERTIES: [f32; 2] = [1290.0, 420.0];

#[test]
fn the_keys_over_properties_turn_effects_off_and_show_them_alone_on_all_picked_layers() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.select_all", BLUR, "effect.invert"]);
    let layers = bench.window().desk.app.targets();
    let inverted = |bench: &mut Bench| {
        let project = bench.window().desk.app.store.project().clone();
        let of = |l: &LayerId| project.layer(*l).unwrap().items.of(Family::Effect)[1].clone();
        layers.iter().map(of).collect::<Vec<_>>()
    };
    bench.point(PROPERTIES[0], PROPERTIES[1]);
    let before = bench.picture("effects_all_on");
    bench.key(Modifiers::NONE, Key::M);
    assert!(inverted(&mut bench).iter().all(|i| !i.enabled));
    assert!(before != bench.picture("effect_off"));
    bench.key(Modifiers::NONE, Key::M);
    assert!(inverted(&mut bench).iter().all(|i| i.enabled));
    bench.window().desk.run("part.solo");
    let alone = inverted(&mut bench).iter().map(|i| i.id).collect();
    assert_eq!(bench.window().desk.app.solo_parts(), alone);
    assert!(before != bench.picture("effect_alone"));
    // The button in the corner ends it.
    bench.press(1560.0, 600.0);
    assert!(bench.window().desk.app.solo_parts().is_empty());
}

#[test]
fn f_over_properties_scrolls_to_the_picked_effect_and_f_f_to_the_top() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", BLUR]);
    (0..24).for_each(|_| bench.window().desk.run("effect.invert"));
    bench.settle();
    bench.point(PROPERTIES[0], PROPERTIES[1]);
    let top = bench.picture("effects_top");
    bench.key(Modifiers::NONE, Key::F);
    let picked = bench.picture("effects_picked");
    assert!(top != picked);
    bench.window().desk.run("properties.frame_all");
    bench.settle();
    assert!(top == bench.picture("effects_top_again"));
}

#[test]
fn a_new_effect_has_a_row_under_its_layer_and_is_seen_before_it_is_chosen() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    bench.point(600.0, 300.0);
    bench.key(Modifiers::CTRL, Key::Space);
    bench.write(app_labels::text("effect.invert"));
    bench.settle();
    bench.picture("search_tries");
    let tried = bench.window().desk.app.tried.clone().unwrap();
    assert_eq!(tried.layer(layer).unwrap().items.of(Family::Effect).len(), 1);
    assert!(kinds(&mut bench, layer).is_empty());
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(bench.window().desk.app.tried.is_none());
    bench.key(Modifiers::CTRL, Key::Space);
    bench.write(app_labels::text("effect.invert"));
    bench.key(Modifiers::NONE, Key::Enter);
    let app = &bench.window().desk.app;
    assert!(app.tried.is_none());
    assert_eq!(app.rows_of(app.store.project().layer(layer).unwrap()).len(), 1);
}

#[test]
fn an_effect_is_copied_to_other_layers_from_its_menu() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid", BLUR]);
    let from = bench.window().desk.app.session.active.unwrap();
    let blur = Address::new(Thing::Item(first(&mut bench, from)), "radius");
    bench.window().desk.app.set_value(&blur, |_| Value::Number(77.0)).unwrap();
    bench.settle();
    choose(&mut bench, 254.0);
    let app = &mut bench.window().desk.app;
    let others: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).filter(|l| *l != from).collect();
    app.pick(others.clone());
    bench.settle();
    // They have no effect whose menu could be opened: it is in the menu of the layer too.
    bench.press_right(1300.0, 80.0);
    bench.picture("paste_effect");
    bench.press(1340.0, 250.0);
    for layer in others {
        let new = Address::new(Thing::Item(first(&mut bench, layer)), "radius");
        assert_eq!(bench.window().desk.app.value_now(&new), Some(Value::Number(77.0)));
    }
}
