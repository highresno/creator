//! Writing expressions: the field under a value, the list of words, and pulling a line to another value.

use crate::bench::Bench;
use app_project::{Address, Thing, Value};
use egui::{Key, Modifiers};

pub const ROTATION: [f32; 2] = [1490.0, 397.0];
/// The code under it, and the button at its end that is pulled.
pub const CODE: [f32; 2] = [1450.0, 427.0];
const WHIP: [f32; 2] = [1571.0, 429.0];

pub fn rotation(bench: &mut Bench) -> Address {
    Address::layer(bench.window().desk.app.session.active.unwrap(), "rotation")
}

/// The code on it as he sees it.
pub fn code(bench: &mut Bench, at: &Address) -> String {
    let project = bench.window().desk.app.store.project();
    let code = project.prop(at).unwrap().expression.as_ref();
    code.map(|c| app_expr::shown(project, at, c)).unwrap_or_default()
}

pub fn open_with(commands: &[&str], begun: &str) -> (Bench, Address) {
    let mut bench = Bench::with(commands);
    let at = rotation(&mut bench);
    bench.point(ROTATION[0], ROTATION[1]);
    bench.window().desk.run("value.expression");
    bench.settle();
    bench.write(begun);
    (bench, at)
}

pub fn enter(bench: &mut Bench) {
    bench.key(Modifiers::NONE, Key::Enter);
}

#[test]
fn enter_takes_a_begun_word_and_ends_a_whole_one() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "wigg");
    bench.picture("code_list");
    enter(&mut bench);
    bench.write("(2, 30)");
    enter(&mut bench);
    let made = code(&mut bench, &at);
    assert!(made.starts_with("wiggle(2, 30)"), "{made}");
    assert!(!bench.window().desk.app.store.is_dragging());

    let (mut bench, at) = open_with(&["layer.new_solid"], "time");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "time", "a word that is there is not made longer");
    let (mut bench, at) = open_with(&["layer.new_solid"], "loop");
    bench.key(Modifiers::NONE, Key::ArrowDown);
    enter(&mut bench);
    enter(&mut bench);
    let made = code(&mut bench, &at);
    assert!(made.starts_with("loop") && made.len() > 4, "the one he went to: {made}");
}

#[test]
fn escape_first_closes_the_list_and_he_writes_on() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "time + wig");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.picture("code_list_closed");
    for _ in 0..3 {
        bench.key(Modifiers::NONE, Key::Backspace);
    }
    bench.write("7");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "time + 7");
    bench.press(CODE[0], CODE[1]);
    bench.write("1");
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(code(&mut bench, &at), "time + 7", "and then it takes back what he wrote");
}

#[test]
fn a_line_can_be_pulled_to_a_value_above_and_to_none() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "5 + ");
    bench.carry(WHIP, [1497.0, 205.0]);
    bench.picture("whip_up");
    bench.let_go([1497.0, 205.0]);
    enter(&mut bench);
    let made = code(&mut bench, &at);
    assert!(made.starts_with("5 + ") && made.contains("opacity"), "{made}");
    let value = bench.window().desk.app.value_now(&at);
    assert_eq!(value, Some(Value::Number(105.0)));

    let (mut bench, at) = open_with(&["layer.new_solid"], "1");
    enter(&mut bench);
    bench.carry(WHIP, [700.0, 300.0]);
    bench.let_go([700.0, 300.0]);
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "1", "nothing there, nothing put in");
}

#[test]
fn the_picture_keeps_the_last_code_that_worked() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "30");
    let value = |bench: &mut Bench| bench.window().desk.app.value_now(&at);
    bench.write(" + ");
    assert_eq!(value(&mut bench), Some(Value::Number(30.0)), "in the middle of it");
    bench.picture("code_half");
    bench.write("12");
    assert_eq!(value(&mut bench), Some(Value::Number(42.0)));
    bench.write(" + nothing");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "30 + 12 + nothing", "what he wrote is kept, wrong or not");
    bench.picture("code_wrong");
}

#[test]
fn long_code_is_seen_and_moves_with_the_caret() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "a = 0;");
    for i in 1..34 {
        bench.key(Modifiers::SHIFT, Key::Enter);
        bench.write(&format!("a = {i};"));
    }
    bench.picture("code_long");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at).lines().count(), 34);
    assert_eq!(bench.window().desk.app.value_now(&at), Some(Value::Number(33.0)));
}

#[test]
fn another_layer_ends_the_writing_and_keeps_it() {
    let (mut bench, at) = open_with(&["layer.new_solid", "layer.new_solid"], "12");
    let app = &mut bench.window().desk.app;
    let comp = app.store.project().comp_of(at.owner).unwrap().clone();
    let other = comp.layers().map(|l| l.id).find(|l| Thing::Layer(*l) != at.owner).unwrap();
    app.pick_one(Some(other), false);
    bench.settle();
    bench.picture("code_other_layer");
    assert_eq!(code(&mut bench, &at), "12");
    assert!(!bench.window().desk.app.store.is_dragging());
}

#[test]
fn a_text_has_a_row_and_can_have_code() {
    let mut bench = Bench::with(&["text.new"]);
    bench.write("Hello");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press(1300.0, 189.0);
    let at = Address::layer(bench.window().desk.app.session.active.unwrap(), "text");
    bench.picture("text_row");
    bench.press(1565.0, 174.0);
    assert!(bench.window().desk.app.typing().is_some(), "a press writes in the picture");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_right(1565.0, 174.0);
    bench.picture("text_row_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.point(1565.0, 174.0);
    bench.window().desk.run("value.expression");
    bench.settle();
    bench.write("\"Take \" + 3");
    enter(&mut bench);
    bench.picture("text_code");
    assert_eq!(code(&mut bench, &at), "\"Take \" + 3");
    let Some(Value::StyledText(now)) = bench.window().desk.app.value_now(&at) else { panic!() };
    assert_eq!(now.text, "Take 3");
    bench.point(1565.0, 174.0);
    let wide = Address::layer(bench.window().desk.app.session.active.unwrap(), "rotation");
    bench.window().desk.app.write_code(&wide, "thisLayer.width").unwrap();
    let Some(Value::Number(wide)) = bench.window().desk.app.value_now(&wide) else { panic!() };
    assert!((400.0..800.0).contains(&wide), "as wide as what the code makes of it: {wide}");
    let bake = bench.window().desk.why_not("value.expression_bake");
    assert!(bake.is_some(), "a text can not have keyframes");
}

#[test]
fn an_equals_sign_begins_code_in_the_timeline_and_is_no_part_of_it() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let at = rotation(&mut bench);
    bench.point(ROTATION[0], ROTATION[1]);
    bench.key(Modifiers::NONE, Key::I);
    bench.point(700.0, 800.0);
    bench.key(Modifiers::NONE, Key::U);
    bench.press_twice(183.0, 827.0);
    bench.write("=");
    bench.write("12");
    bench.picture("code_timeline");
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), "12");
}

const OPACITY: [f32; 2] = [1497.0, 205.0];

fn pull(bench: &mut Bench) {
    bench.carry(WHIP, OPACITY);
    bench.let_go(OPACITY);
}

#[test]
fn a_line_pulled_again_takes_the_place_of_the_last_one() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "");
    for _ in 0..3 {
        pull(&mut bench);
    }
    enter(&mut bench);
    let one = code(&mut bench, &at);
    assert_eq!(one.matches("opacity").count(), 1, "{one}");

    bench.press(CODE[0], CODE[1]);
    pull(&mut bench);
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), one, "opened, and not written in");

    bench.press(CODE[0], CODE[1]);
    bench.write(" + ");
    pull(&mut bench);
    pull(&mut bench);
    enter(&mut bench);
    assert_eq!(code(&mut bench, &at), format!("{one} + {one}"), "after what he wrote, and once");
    assert_eq!(bench.window().desk.app.value_now(&at), Some(Value::Number(200.0)));
}

#[test]
fn a_line_goes_in_where_he_placed_the_caret_and_over_what_he_marked() {
    let (mut bench, at) = open_with(&["layer.new_solid"], "1 + 22");
    enter(&mut bench);
    bench.press(CODE[0], CODE[1]);
    bench.key(Modifiers::SHIFT, Key::ArrowLeft);
    bench.key(Modifiers::SHIFT, Key::ArrowLeft);
    pull(&mut bench);
    enter(&mut bench);
    let made = code(&mut bench, &at);
    assert!(made.starts_with("1 + ") && made.ends_with("opacity"), "{made}");

    let (mut bench, at) = open_with(&["layer.new_solid"], " + 5");
    bench.key(Modifiers::NONE, Key::Home);
    pull(&mut bench);
    enter(&mut bench);
    let made = code(&mut bench, &at);
    assert!(made.starts_with("transform") && made.ends_with(" + 5"), "{made}");
}

#[test]
fn code_is_one_line_until_he_writes_in_it() {
    let long = "thisComp.layer(1).transform.opacity * 2 + time";
    let (mut bench, at) = open_with(&["layer.new_solid"], long);
    bench.picture("code_open");
    enter(&mut bench);
    let before = code(&mut bench, &at);
    bench.point(700.0, 300.0);
    bench.picture("code_folded");
    // A press lower than the one line is beside it, and opens nothing.
    bench.press(CODE[0], CODE[1] + 30.0);
    bench.write("7");
    assert_eq!(code(&mut bench, &at), before);
    bench.press(CODE[0], CODE[1]);
    bench.picture("code_open_again");
    bench.write(" + 1");
    // A press beside it folds it and keeps it.
    bench.press(700.0, 300.0);
    assert_eq!(code(&mut bench, &at), format!("{before} + 1"));

    let (mut bench, _) = open_with(&["layer.new_solid"], "var a = 1;");
    bench.key(Modifiers::SHIFT, Key::Enter);
    bench.write("a + nothing");
    enter(&mut bench);
    bench.point(CODE[0], CODE[1]);
    bench.picture("code_folded_wrong");
}
