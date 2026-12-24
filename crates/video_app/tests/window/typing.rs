//! Typing in the picture, with the keyboard and the pointer.

use crate::bench::Bench;
use app_commands::{App, ViewTool};
use app_project::{Address, Family, Thing, Value};
use app_time::Frame;
use egui::{CursorIcon, Event, Key, Modifiers, PointerButton, Pos2};

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn words(bench: &mut Bench) -> String {
    let app = app(bench);
    let at = Address::layer(app.session.active.unwrap(), "text");
    match app.store.project().value(&at, Frame(0)) {
        Some(Value::StyledText(text)) => text.text.clone(),
        other => panic!("{other:?}"),
    }
}

/// As the window gives it: the key and the letters it makes.
fn type_keys(bench: &mut Bench, words: &str) {
    for letter in words.chars() {
        if let Some(key) = Key::from_name(&letter.to_uppercase().to_string()) {
            bench.harness.key_press(key);
        }
        bench.harness.event(Event::Text(letter.to_string()));
        bench.harness.step();
    }
    bench.settle();
}

#[test]
fn he_writes_faster_than_the_picture() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(620.0, 330.0);
    bench.key(Modifiers::NONE, Key::T);
    bench.press(480.0, 300.0);
    for letter in "award".chars() {
        let key = Key::from_name(&letter.to_uppercase().to_string()).unwrap();
        let press = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        bench.harness.input_mut().events.extend([press, Event::Text(letter.to_string())]);
    }
    bench.harness.step();
    assert_eq!(words(&mut bench), "award", "one letter in each picture");
}

#[test]
fn he_writes_in_the_picture_and_no_key_does_anything_else() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(620.0, 330.0);
    bench.key(Modifiers::NONE, Key::T);
    bench.press(480.0, 300.0);
    type_keys(&mut bench, "mask pen");
    bench.key(Modifiers::NONE, Key::Enter);
    type_keys(&mut bench, "x");
    assert_eq!(words(&mut bench), "mask pen\nx");
    assert_eq!(app(&mut bench).comp().unwrap().layers().count(), 1);
    bench.key(Modifiers::SHIFT, Key::ArrowUp);
    bench.picture("typing");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_ne!(words(&mut bench), "mask pen\nx");
    bench.key(Modifiers::CTRL | Modifiers::SHIFT, Key::Z);
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(app(&mut bench).typing().is_none());
    assert_eq!(app(&mut bench).selected().len(), 1, "Esc only ends the typing");
    assert_eq!(words(&mut bench), "mask pen\nx");
}

#[test]
fn no_key_reaches_a_command_while_he_marks_with_the_button_held() {
    let mut bench = Bench::with(&["text.new"]);
    bench.write("Hello");
    bench.point(612.0, 345.0);
    bench.button(PointerButton::Primary, Pos2::new(612.0, 345.0), true);
    bench.point(640.0, 345.0);
    type_keys(&mut bench, "x");
    bench.button(PointerButton::Primary, Pos2::new(640.0, 345.0), false);
    bench.settle();
    assert_eq!(app(&mut bench).comp().unwrap().layers().count(), 1);
    assert!(words(&mut bench).contains('x'));
}

#[test]
fn a_right_click_puts_the_text_tool_away() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(620.0, 330.0);
    bench.key(Modifiers::NONE, Key::T);
    bench.press_right(620.0, 330.0);
    assert_eq!(app(&mut bench).session.view_tool, ViewTool::Select);
}

#[test]
fn a_box_is_dragged_out_written_in_and_pulled_at_the_edge() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(620.0, 330.0);
    bench.key(Modifiers::NONE, Key::T);
    bench.drag([420.0, 200.0], [800.0, 300.0]);
    bench.write("Words that need more than one line");
    bench.picture("text_box");
    let width = |bench: &mut Bench| {
        let at = Address::layer(app(bench).session.active.unwrap(), "box_width");
        app(bench).store.project().value(&at, Frame(0)).unwrap().number().unwrap()
    };
    let was = width(&mut bench);
    bench.drag([800.0, 240.0], [700.0, 240.0]);
    let now = width(&mut bench);
    assert!((now / was - 280.0 / 380.0).abs() < 0.02, "{was} {now}");
    assert!(app(&mut bench).typing().is_some(), "he goes on writing");
}

#[test]
fn a_double_click_opens_a_text_and_a_press_beside_it_ends_it() {
    let mut bench = Bench::with(&["text.new"]);
    bench.write("Hello");
    bench.point(300.0, 150.0);
    bench.press(300.0, 150.0);
    assert!(app(&mut bench).typing().is_none());
    let [x, y] = [612.0, 345.0];
    bench.press_twice(x, y);
    assert!(app(&mut bench).typing().is_some());
    assert_eq!(bench.harness.output().platform_output.cursor_icon, CursorIcon::Text);
    bench.harness.event(Event::Paste("!".to_owned()));
    bench.settle();
    assert_eq!(words(&mut bench).len(), 6);
}

#[test]
fn the_range_of_an_animator_is_seen_over_the_letters_and_typing_can_go_on_in_properties() {
    let mut bench = Bench::with(&["text.new"]);
    bench.write("Letters");
    bench.point(612.0, 345.0);
    // A press in Properties leaves him in the text.
    bench.press(1300.0, 500.0);
    assert!(app(&mut bench).typing().is_some());
    // One in the timeline does not.
    bench.press(900.0, 860.0);
    assert!(app(&mut bench).typing().is_none());
    let id = app(&mut bench).comp().unwrap().layers().next().unwrap().id;
    app(&mut bench).pick([id]);
    bench.window().desk.run("text.animate_op");
    let animator = app(&mut bench).selected()[0].items.of(Family::Animator)[0].id;
    let at = |param| Address::new(Thing::Item(animator), param);
    app(&mut bench).set_value(&at("timing"), |_| Value::Choice("range".into())).unwrap();
    app(&mut bench).set_value(&at("start"), |_| Value::Number(30.0)).unwrap();
    bench.picture("text_range");
}
