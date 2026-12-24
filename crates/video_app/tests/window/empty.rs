//! What he begins with when there is nothing yet: the comp comes by itself, and what he writes or draws is not lost.

use crate::bench::Bench;
use app_commands::ViewTool;
use app_project::{Address, Value};
use app_time::Frame;
use egui::{Event, Key, Modifiers};

#[test]
fn a_new_text_is_written_in_at_once() {
    let mut bench = Bench::open();
    bench.point(500.0, 300.0);
    bench.window().desk.run("text.new");
    bench.settle();
    for letter in ["A", "b"] {
        bench.harness.event(Event::Text(letter.to_owned()));
        bench.harness.step();
    }
    bench.settle();
    let app = &bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "text");
    let Some(Value::StyledText(text)) = app.store.project().value(&at, Frame(0)) else { panic!("a text") };
    assert_eq!(text.text, "Ab");
}

#[test]
fn a_shape_drawn_where_there_is_no_comp_makes_one() {
    let mut bench = Bench::open();
    bench.window().desk.app.session.view_tool = ViewTool::Ellipse;
    bench.drag([400.0, 180.0], [600.0, 300.0]);
    let app = &bench.window().desk.app;
    assert_eq!(app.comp().map(|c| c.layers().count()), Some(1));
    bench.picture("drawn_in_nothing");
}

#[test]
fn the_tools_are_there_before_there_is_a_comp() {
    let mut bench = Bench::open();
    bench.point(500.0, 300.0);
    bench.key(Modifiers::NONE, Key::Q);
    bench.picture("tools_in_nothing");
    assert!(app_ui_kit::pie::any_open(&bench.harness.ctx));
}

#[test]
fn deleted_layers_that_come_back_are_picked_again() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"]);
    let picked = |bench: &mut Bench| bench.window().desk.app.session.picked.clone();
    let all = picked(&mut bench);
    bench.point(500.0, 300.0);
    bench.key(Modifiers::NONE, Key::X);
    assert!(picked(&mut bench).is_empty());
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(all.len(), 3);
    assert_eq!(picked(&mut bench), all);
}

#[test]
fn an_empty_timeline_makes_nothing_by_itself() {
    let mut bench = Bench::open();
    bench.press(800.0, 750.0);
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(bench.window().desk.app.comp().is_none());
}

#[test]
fn he_is_told_what_was_taken_back() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    let layers = |bench: &mut Bench| bench.window().desk.app.comp().map_or(0, |c| c.layers().count());
    bench.point(500.0, 300.0);
    for (held, left) in [(Modifiers::CTRL, 1), (Modifiers::CTRL | Modifiers::SHIFT, 2)] {
        // Not until the picture is here too: on a slow machine that takes longer than the message stays.
        bench.harness.key_press_modifiers(held, Key::Z);
        (0..3).for_each(|_| bench.harness.step());
        assert_eq!(layers(&mut bench), left);
        assert_eq!(bench.window().shell.messages().len(), 1, "only the last one");
    }
    (0..30).for_each(|_| bench.harness.step());
    assert!(bench.window().shell.messages().is_empty());
}

#[test]
fn media_is_found_by_its_name_in_search_and_hangs_at_the_pointer_until_he_clicks() {
    let mut bench = Bench::with(&["layer.new_solid", "comp.new"]);
    let layers = |bench: &mut Bench| bench.window().desk.app.comp().unwrap().draw_order().len();
    let name = app_labels::text("editor.media").to_owned();
    let find = |bench: &mut Bench| {
        bench.window().desk.run("app.search");
        bench.settle();
        bench.write(&format!("{name} 1"));
        bench.settle();
        bench.key(Modifiers::NONE, Key::Enter);
        bench.point(700.0, 780.0);
    };
    bench.point(700.0, 780.0);
    find(&mut bench);
    bench.picture("media_from_search");
    assert!(app_ui_kit::carry::carried(&bench.harness.ctx).is_some());
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(app_ui_kit::carry::carried(&bench.harness.ctx).is_none());
    assert_eq!(layers(&mut bench), 0);
    find(&mut bench);
    bench.press(700.0, 780.0);
    assert_eq!(layers(&mut bench), 1, "it was put down in the timeline");
    assert!(app_ui_kit::carry::carried(&bench.harness.ctx).is_none());
}
