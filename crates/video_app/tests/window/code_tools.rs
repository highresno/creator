//! Expressions without writing: numbers that are dragged, lines that are pulled, and finding and copying code.

use crate::bench::Bench;
use crate::code::{CODE, ROTATION, code, enter, open_with, rotation};
use app_commands::value_rows::ValueRow;
use app_project::{Address, Thing, Value};
use egui::{Key, Modifiers};

fn now(bench: &mut Bench, at: &Address) -> Value {
    bench.window().desk.app.value_now(at).unwrap()
}

fn write(bench: &mut Bench, at: &Address, code: &str) {
    bench.window().desk.app.write_code(at, code).unwrap();
    bench.settle();
}

/// The values that are open under all clips.
fn open(bench: &mut Bench) -> Vec<Address> {
    let app = &bench.window().desk.app;
    let rows = app.comp().unwrap().layers().flat_map(|l| app.rows_of(l)).collect::<Vec<_>>();
    rows.into_iter().filter_map(|r| if let ValueRow::Value { at, .. } = r { Some(at) } else { None }).collect()
}

#[test]
fn a_number_in_code_is_dragged_where_it_stands() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "30 + 2");
    enter(&mut bench);
    bench.carry([1442.0, CODE[1]], [1482.0, CODE[1]]);
    bench.picture("number_in_code");
    let dragged = now(&mut bench, &at).number().unwrap();
    assert!(dragged > 45.0, "the picture follows: {dragged}");
    bench.let_go([1482.0, CODE[1]]);
    let made = code(&mut bench, &at);
    assert!(made.ends_with(" + 2") && !made.starts_with("30"), "{made}");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(code(&mut bench, &at), "30 + 2", "one step");
    bench.carry([1442.0, CODE[1]], [1482.0, CODE[1]]);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([1482.0, CODE[1]]);
    assert_eq!(code(&mut bench, &at), "30 + 2", "taken back");
    bench.press(1442.0, CODE[1]);
    bench.write("0");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "30 + 20", "a click opens it");
}

#[test]
fn a_number_with_a_name_has_a_row_of_its_own() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "var speed = 2; speed * 10");
    enter(&mut bench);
    bench.picture("named_number");
    let row = 457.0;
    bench.press(1560.0, row);
    bench.write("5");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "var speed = 5; speed * 10");
    assert_eq!(now(&mut bench, &at), Value::Number(50.0));
    bench.drag([1560.0, row], [1590.0, row]);
    assert!(now(&mut bench, &at).number().unwrap() > 55.0);
}

#[test]
fn a_line_from_a_value_makes_it_follow_the_number_it_is_let_go_on() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = Thing::Layer(bench.window().desk.app.session.active.unwrap());
    let at = |param| Address::new(layer, param);
    let (turn, anchor) = (at("rotation"), at("anchor"));
    bench.point(1430.0, ROTATION[1]);
    bench.picture("row_whip");
    let from = [1459.0, ROTATION[1]];
    bench.carry(from, [1560.0, 333.0]);
    bench.picture("row_whip_pulled");
    bench.let_go([1560.0, 333.0]);
    assert!(code(&mut bench, &turn).ends_with("position[1]"), "{}", code(&mut bench, &turn));
    assert_eq!(now(&mut bench, &turn), Value::Number(1080.0));
    bench.carry([1459.0, 301.0], [1498.0, 333.0]);
    bench.let_go([1498.0, 333.0]);
    let made = code(&mut bench, &anchor);
    assert!(made.contains("position[0]") && made.contains("value[1]"), "only X: {made}");
}

#[test]
fn code_is_copied_to_the_same_value_of_all_picked_layers() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid"]);
    let at = rotation(&mut bench);
    write(&mut bench, &at, "time + 7");
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.copy_expression");
    assert!(bench.window().desk.why_not("value.paste_expression").is_some(), "it is there already");
    bench.window().desk.run("layer.select_all");
    bench.settle();
    bench.press_right(ROTATION[0], ROTATION[1]);
    bench.picture("copy_code_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.paste_expression");
    let app = &bench.window().desk.app;
    let all: Vec<_> = app.comp().unwrap().layers().map(|l| Address::layer(l.id, "rotation")).collect();
    assert_eq!(all.iter().map(|at| code(&mut bench, at)).collect::<Vec<_>>(), ["time + 7"; 3]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(all.iter().filter(|at| !code(&mut bench, at).is_empty()).count(), 1, "one step");
}

#[test]
fn values_with_code_open_in_the_timeline_with_what_they_become() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = Thing::Layer(bench.window().desk.app.session.active.unwrap());
    let at = |param| Address::new(layer, param);
    for (param, code) in
        [("rotation", "wiggle(1, 30)"), ("position", "[time * 100, 50 * time * time]"), ("opacity", "nothing")]
    {
        write(&mut bench, &at(param), code);
    }
    bench.point(700.0, 800.0);
    bench.key(Modifiers::NONE, Key::U);
    (0..30).for_each(|_| bench.harness.step());
    let seen = bench.picture("code_curves");
    assert_eq!(open(&mut bench).len(), 3);
    let red = |x: u32| (815..885).any(|y| seen.at(x, y)[0] > 180 && seen.at(x, y)[2] < 150);
    assert!(red(800), "where the code does not work");
    // The sign on the row opens the code.
    bench.press(90.0, 870.0);
    bench.write(" + 5");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at("rotation")), "wiggle(1, 30) + 5");
    bench.point(700.0, 800.0);
    bench.key(Modifiers::NONE, Key::U);
    assert!(open(&mut bench).is_empty());
}

#[test]
fn a_search_for_expression_finds_the_values_that_have_one() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    let at = rotation(&mut bench);
    write(&mut bench, &at, "nothing");
    let app = &mut bench.window().desk.app;
    let other = app.comp().unwrap().layers().map(|l| l.id).find(|l| Thing::Layer(*l) != at.owner).unwrap();
    app.pick_one(Some(other), false);
    write(&mut bench, &Address::layer(other, "opacity"), "50");
    bench.window().desk.app.pick([]);
    bench.point(700.0, 800.0);
    bench.key(Modifiers::SHIFT, Key::A);
    bench.write(app_labels::text("section.expression"));
    bench.picture("find_code");
    enter(&mut bench);
    let found = open(&mut bench);
    assert!(
        !found.is_empty() && found.iter().all(|a| ["rotation", "opacity"].contains(&a.param.as_str())),
        "{found:?}"
    );
}
