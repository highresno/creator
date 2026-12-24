//! Fields where he does something else before he is done: a click beside, Esc, a drag by the name.

use crate::bench::Bench;
use app_path::{Form, NewShape, add_shape};
use app_project::content::Path;
use app_project::{Address, LayerId, Thing, Value};
use egui::{Key, Modifiers};

/// The names and the boxes of two rows of Transform.
const OPACITY: [f32; 2] = [1420.0, 205.0];
const ROTATION: [f32; 2] = [1420.0, 396.0];
const BOX: f32 = 1560.0;

fn active(bench: &mut Bench) -> LayerId {
    bench.window().desk.app.session.active.unwrap()
}

fn number(bench: &mut Bench, layer: LayerId, param: &str) -> f64 {
    let value = bench.window().desk.app.value_now(&Address::layer(layer, param));
    value.and_then(|v| v.number()).unwrap()
}

#[test]
fn a_number_he_typed_is_kept_on_its_layer_when_he_clicks_another() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    let layer = active(&mut bench);
    bench.press(BOX, OPACITY[1]);
    bench.write("40");
    bench.picture("typed_before_the_click");
    bench.press(30.0, 300.0);
    assert!(bench.window().desk.app.session.active.is_none(), "the click counts too");
    assert_eq!(number(&mut bench, layer, "opacity"), 40.0);
}

#[test]
fn code_that_is_pasted_works_at_once_and_esc_sends_the_words_away_first() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = active(&mut bench);
    bench.press(BOX, ROTATION[1]);
    bench.write("=10 + 2");
    bench.settle();
    assert_eq!(number(&mut bench, layer, "rotation"), 12.0);
    bench.write(" + ti");
    bench.picture("code_words");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.write("me");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(number(&mut bench, layer, "rotation"), 0.0, "Esc again leaves it as it was");
}

#[test]
fn a_number_is_dragged_by_its_name_too() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = active(&mut bench);
    let [x, y] = OPACITY;
    bench.drag([x, y], [x - 40.0, y]);
    let now = number(&mut bench, layer, "opacity");
    assert!(now < 99.0, "{now}");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(number(&mut bench, layer, "opacity"), 100.0, "one step");
}

#[test]
fn a_shape_has_its_own_rows_in_the_menu_and_a_name() {
    let mut bench = Bench::with(&["layer.new_vector"]);
    let holder = Thing::Layer(active(&mut bench));
    let app = &mut bench.window().desk.app;
    let place = app.place();
    let (form, path) = (Form::Rectangle, Path::default());
    let new = NewShape { form, path, position: [0.0; 2], size: [400.0; 2], look: Vec::new() };
    let shape = app.store.edit("set", place, |e| add_shape(e, holder, new)).unwrap();
    app.session.parts = [shape].into();
    bench.settle();
    bench.press_right(1300.0, 191.0);
    bench.picture("shape_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.window().desk.run("effect_name.rename");
    bench.settle();
    bench.write("Moon");
    bench.key(Modifiers::NONE, Key::Enter);
    let project = bench.window().desk.app.store.project().clone();
    assert_eq!(app_labels::thing(&project, Thing::Item(shape)), "Moon");
    bench.window().desk.run("shape.to_path");
    let form = bench.window().desk.app.value_now(&Address::new(Thing::Item(shape), "form"));
    assert_eq!(form, Some(Value::choice("path")));
}

#[test]
fn the_list_is_as_wide_and_as_open_as_he_left_it() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let edge = 1384.0;
    bench.drag([edge, 500.0], [edge + 40.0, 500.0]);
    let kept = |bench: &mut Bench| {
        let window = bench.window();
        window.shell.kept(&window.desk).part_list
    };
    let now = kept(&mut bench);
    assert!(now.open && now.width > 190.0, "{now:?}");
    bench.point(edge - 60.0, 500.0);
    bench.window().desk.run("properties.toggle_list");
    bench.settle();
    assert!(!kept(&mut bench).open);
}

#[test]
fn new_layers_get_their_kind_and_the_lowest_free_number_and_all_are_picked_at_once() {
    let all = ["layer.new_solid", "layer.new_empty", "layer.new_adjustment", "layer.new_vector", "layer.new_solid"];
    let mut bench = Bench::with(&all);
    bench.window().desk.run("layer.select_all");
    bench.picture("new_layers");
    let app = &bench.window().desk.app;
    let names: Vec<_> =
        app.targets().into_iter().map(|l| app_labels::thing(app.store.project(), Thing::Layer(l))).collect();
    let word = |kind: &str| app_labels::text(&format!("name.{kind}")).to_owned();
    for name in [word("solid"), word("empty"), word("adjustment"), word("vector")] {
        assert!(names.iter().any(|n| n.starts_with(&name)), "{name} in {names:?}");
    }
    assert_eq!(names.len(), 5);
}

#[test]
fn a_value_says_what_it_follows_and_the_other_one_finds_it() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    let follower = active(&mut bench);
    let app = &bench.window().desk.app;
    let all = app.comp().unwrap().layers().map(|l| l.id).collect::<Vec<_>>();
    let source = all.into_iter().find(|l| *l != follower).unwrap();
    bench.window().desk.app.pick_one(Some(source), false);
    bench.settle();
    bench.point(OPACITY[0], OPACITY[1]);
    bench.window().desk.run("value.copy_value");
    bench.window().desk.app.pick_one(Some(follower), false);
    bench.settle();
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.paste_driver");
    bench.settle();
    bench.point(BOX, ROTATION[1]);
    bench.picture("follows");
    bench.window().desk.app.pick_one(Some(source), false);
    bench.settle();
    bench.point(OPACITY[0], OPACITY[1]);
    bench.picture("is_followed");
    bench.window().desk.run("value.select_driven");
    bench.settle();
    assert_eq!(active(&mut bench), follower);
}

#[test]
fn picked_layers_are_numbered_from_the_menu_of_the_name() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_empty", "layer.select_all", "layer.rename"]);
    bench.settle();
    bench.write("Sky");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.press_right(1300.0, 85.0);
    bench.picture("name_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.window().desk.run("name.number");
    let app = &bench.window().desk.app;
    let mut names: Vec<_> =
        app.targets().into_iter().map(|l| app_labels::thing(app.store.project(), Thing::Layer(l))).collect();
    names.sort();
    assert_eq!(names, ["Sky 1", "Sky 2"]);
}
