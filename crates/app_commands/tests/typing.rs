//! Typing in the picture, as the panel does it: press, write, let go.

#![cfg(test)]

use app_commands::{App, CaretStep, HeldKeys, Pointer, Pressed, Registry, Typed, ViewTool};
use app_project::content::StyledText;
use app_project::{Address, Family, LayerId, LayerKind, Thing, Value};
use app_time::Frame;

const NONE: HeldKeys = HeldKeys { shift: false, ctrl: false, alt: false };
const SHIFT: HeldKeys = HeldKeys { shift: true, ..NONE };

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn app(commands: &[&str]) -> App {
    let mut app = App::default();
    commands.iter().for_each(|id| run(&mut app, id));
    app
}

fn write(app: &mut App, words: &str) {
    app.type_in(Typed::Write(words.to_owned())).unwrap();
}

fn go(app: &mut App, step: CaretStep, marks: bool) {
    app.type_in(Typed::Go { step, marks }).unwrap();
}

fn side(forward: bool, by_word: bool) -> CaretStep {
    CaretStep::Side { forward, by_word }
}

fn layer(app: &App) -> LayerId {
    app.session.active.unwrap()
}

fn styled(app: &App) -> StyledText {
    match app.store.project().value(&Address::layer(layer(app), "text"), Frame(0)) {
        Some(Value::StyledText(text)) => (*text).clone(),
        other => panic!("{other:?}"),
    }
}

fn number(app: &App, param: &str) -> f64 {
    app.eval().number(Thing::Layer(layer(app)), param, app.now().unwrap())
}

fn pair(app: &App, param: &str) -> [f64; 2] {
    app.eval().value(&Address::layer(layer(app), param), app.now().unwrap()).unwrap().pair().unwrap()
}

fn pointer(at: [f64; 2], held: HeldKeys) -> Pointer {
    Pointer { at, pixel: 1.0, pressure: 1.0, held }
}

/// `true` = the press did something.
fn press(app: &mut App, at: [f64; 2], to: Option<[f64; 2]>, clicks: u8, held: HeldKeys) -> bool {
    let under = app.comp().unwrap().layers().map(|l| l.id).find(|l| app.is_in_text(*l, &pointer(at, NONE)));
    match app.text_press(pointer(at, held), under, clicks).unwrap() {
        Pressed::Drag(mut drag) => {
            if let Some(to) = to {
                drag.moved(app, pointer(to, held)).unwrap();
            }
            drag.end(app).unwrap();
            true
        }
        Pressed::Nothing => false,
        _ => true,
    }
}

/// Where the middle of a letter is in the comp. `part` = how far through it.
fn letter(app: &App, i: usize, part: f64) -> [f64; 2] {
    let (layout, layer) = (app.text_layout(layer(app)).unwrap(), layer(app));
    let letter = &layout.letters[i];
    let line = &layout.lines[letter.line];
    app.seen_matrix(layer).unwrap().point([letter.x + letter.advance * part, line.y - line.ascent / 2.0])
}

fn marked(app: &App) -> std::ops::Range<usize> {
    app.typing().unwrap().marked()
}

#[test]
fn a_new_text_is_written_and_keeps_its_anchor_in_the_middle() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One");
    app.rest_typing();
    write(&mut app, "\r\nlonger line\u{7}");
    assert_eq!(styled(&app).text, "One\nlonger line");
    let before = app.layer_corners(layer(&app)).unwrap();
    app.end_typing().unwrap();
    let [x0, y0, x1, y1] = app.layer_box(layer(&app)).unwrap();
    let [x, y] = pair(&app, "anchor");
    assert!((x - f64::midpoint(x0, x1)).abs() < 1e-6 && (y - f64::midpoint(y0, y1)).abs() < 1e-6);
    let after = app.layer_corners(layer(&app)).unwrap();
    assert!(before.iter().zip(after).all(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6), "it did not move");
    assert!(app.session.letters.is_none() && app.session.at_work.is_none());
    // What he wrote without a rest is one step, and the anchor is part of the last.
    app.store.undo();
    assert_eq!(styled(&app).text, "One");
}

#[test]
fn a_text_he_writes_nothing_in_leaves_nothing_behind() {
    let mut new = app(&["comp.new"]);
    let steps = new.store.steps();
    run(&mut new, "text.new");
    write(&mut new, "a");
    new.type_in(Typed::Erase(side(false, false))).unwrap();
    new.end_typing().unwrap();
    assert_eq!((new.store.steps(), new.comp().unwrap().layers().count()), (steps, 0));
    assert!(new.store.next_redo().is_none());

    let mut old = app(&["text.new"]);
    write(&mut old, "Old");
    old.end_typing().unwrap();
    run(&mut old, "text.edit");
    assert_eq!(marked(&old), 0..3, "all of it is marked");
    write(&mut old, "");
    old.end_typing().unwrap();
    assert_eq!(old.comp().unwrap().layers().count(), 0);
    old.store.undo();
    old.store.undo();
    assert_eq!(old.comp().unwrap().layers().count(), 1, "one that was there can be brought back");
}

#[test]
fn the_arrows_go_past_letters_words_and_lines_and_shift_marks() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One two\nfe\u{301} four\nx");
    let end = styled(&app).text.len();
    go(&mut app, CaretStep::TextEnd { forward: false }, false);
    go(&mut app, side(true, true), false);
    assert_eq!(marked(&app), 4..4);
    go(&mut app, side(true, false), true);
    go(&mut app, side(true, false), true);
    assert_eq!(marked(&app), 4..6);
    go(&mut app, side(false, false), false);
    assert_eq!(marked(&app), 4..4, "out of what was marked, to that side");
    go(&mut app, CaretStep::LineEnd { forward: true }, false);
    assert_eq!(marked(&app), 7..7);
    go(&mut app, CaretStep::Line { down: true }, false);
    go(&mut app, CaretStep::Line { down: true }, false);
    assert_eq!(marked(&app), end..end);
    go(&mut app, CaretStep::Line { down: false }, false);
    go(&mut app, CaretStep::Line { down: false }, false);
    assert_eq!(marked(&app), 7..7, "back where it was, past a shorter line");
    go(&mut app, CaretStep::Line { down: false }, false);
    assert_eq!(marked(&app), 0..0);
    go(&mut app, CaretStep::TextEnd { forward: false }, false);
    go(&mut app, CaretStep::Line { down: true }, false);
    go(&mut app, side(true, false), false);
    go(&mut app, side(true, false), true);
    assert_eq!(marked(&app), 9..12, "a letter with its accent is one");
    app.type_in(Typed::All).unwrap();
    assert_eq!(app.marked_text().unwrap().len(), end);
    app.type_in(Typed::Erase(side(true, false))).unwrap();
    assert_eq!(styled(&app).text, "");
}

#[test]
fn what_is_erased_by_word_goes_to_where_the_word_begins() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One two three");
    app.type_in(Typed::Erase(side(false, true))).unwrap();
    assert_eq!(styled(&app).text, "One two ");
    go(&mut app, CaretStep::LineEnd { forward: false }, false);
    app.type_in(Typed::Erase(side(true, true))).unwrap();
    assert_eq!(styled(&app).text, "two ");
}

#[test]
fn a_click_sets_the_caret_two_take_a_word_and_three_a_paragraph() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One two\nthree");
    let at = letter(&app, 5, 0.2);
    press(&mut app, at, None, 1, NONE);
    assert_eq!(marked(&app), 5..5);
    press(&mut app, at, None, 2, NONE);
    assert_eq!(marked(&app), 4..7);
    press(&mut app, at, None, 3, NONE);
    assert_eq!(marked(&app), 0..7);
    press(&mut app, at, None, 1, NONE);
    let to = letter(&app, 1, 0.1);
    press(&mut app, to, None, 1, SHIFT);
    assert_eq!((marked(&app), app.typing().unwrap().caret()), (1..5, 1));
    press(&mut app, to, Some(at), 1, NONE);
    assert_eq!((marked(&app), app.typing().unwrap().caret()), (1..5, 5));
    press(&mut app, at, Some(to), 2, NONE);
    assert_eq!(marked(&app), 0..7, "whole words");
}

#[test]
fn a_press_beside_the_text_ends_the_typing() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One");
    assert!(press(&mut app, [5.0, 5.0], None, 1, NONE));
    assert!(app.typing().is_none());
    let at = letter(&app, 1, 0.1);
    assert!(!press(&mut app, at, None, 1, NONE), "one click only picks");
    assert!(press(&mut app, at, None, 2, NONE));
    assert_eq!(marked(&app), 1..1);
}

#[test]
fn the_text_tool_makes_a_text_where_he_clicks_and_a_box_where_he_drags() {
    let mut app = app(&["comp.new"]);
    app.session.view_tool = ViewTool::Text;
    press(&mut app, [300.0, 400.0], None, 1, NONE);
    assert_eq!((app.typing().map(|t| t.layer), app.session.view_tool), (Some(layer(&app)), ViewTool::Select));
    write(&mut app, "Here");
    let corners = app.layer_corners(layer(&app)).unwrap();
    assert!((corners[0][0] - 300.0).abs() < 1.0, "{corners:?}");
    assert!((f64::midpoint(corners[0][1], corners[3][1]) - 400.0).abs() < 1.0, "{corners:?}");

    app.session.view_tool = ViewTool::Text;
    press(&mut app, [1000.0, 700.0], Some([400.0, 500.0]), 1, NONE);
    write(&mut app, "A text that is too long for one line");
    let corners = app.layer_corners(layer(&app)).unwrap();
    assert!((corners[0][0] - 400.0).hypot(corners[0][1] - 500.0) < 1.0, "{corners:?}");
    assert_eq!(number(&app, "box_width"), 600.0);
    assert!(app.text_layout(layer(&app)).unwrap().lines.len() > 1);
}

#[test]
fn marked_letters_get_their_own_value_and_new_ones_take_it_over() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One two");
    go(&mut app, side(false, true), true);
    let color = Address::layer(layer(&app), "text_color");
    app.set_value(&color, |_| Value::Color([1.0, 0.0, 0.0, 1.0])).unwrap();
    go(&mut app, CaretStep::TextEnd { forward: true }, false);
    write(&mut app, "s");
    let runs = styled(&app).runs;
    assert_eq!(runs.iter().map(|r| r.length).collect::<Vec<_>>(), [4, 4]);
    assert!(runs[0].style.is_empty() && runs[1].style.contains_key("text_color"));
}

fn boxed() -> App {
    let mut app = app(&["comp.new"]);
    app.session.view_tool = ViewTool::Text;
    press(&mut app, [400.0, 500.0], Some([1400.0, 700.0]), 1, NONE);
    write(&mut app, "A text that is too long for one line");
    app
}

fn pull(app: &mut App, edges: [i8; 2], by: [f64; 2]) {
    let from = [900.0, 600.0];
    let mut drag = app.pull_text_box(pointer(from, NONE), edges).unwrap();
    drag.moved(app, pointer([from[0] + by[0], from[1] + by[1]], NONE)).unwrap();
    drag.end(app).unwrap();
}

#[test]
fn an_edge_of_the_box_wraps_the_text_anew_and_the_other_edge_stays() {
    let mut app = boxed();
    let was = app.layer_corners(layer(&app)).unwrap();
    pull(&mut app, [-1, 0], [300.0, 0.0]);
    let now = app.layer_corners(layer(&app)).unwrap();
    assert_eq!(number(&app, "box_width"), 700.0);
    assert!((now[1][0] - was[1][0]).abs() < 1e-6 && (now[0][0] - was[0][0] - 300.0).abs() < 1e-6, "{now:?}");
    assert!((now[0][1] - was[0][1]).abs() < 1e-6, "the top stays when it gets more lines: {now:?}");
    pull(&mut app, [0, -1], [0.0, -500.0]);
    let higher = app.layer_corners(layer(&app)).unwrap();
    assert!((higher[2][1] - now[2][1]).abs() < 1.0 && higher[0][1] < now[0][1] - 400.0, "{higher:?}");
    let kind = app.eval().values(Thing::Layer(layer(&app)), app.now().unwrap()).choice("box").to_string();
    assert_eq!(kind, "fixed", "its height is his now");
    app.store.undo();
    assert_eq!(app.layer_corners(layer(&app)).unwrap(), now, "each pull is one step");
}

#[test]
fn the_ends_of_a_range_are_dragged_over_the_letters() {
    let mut app = app(&["text.new"]);
    write(&mut app, "abcdefghij");
    app.end_typing().unwrap();
    assert!(app.range_handles().is_empty());
    run(&mut app, "text.animate_op");
    let animator = app.selected()[0].items.of(Family::Animator)[0].id;
    let at = |param| Address::new(Thing::Item(animator), param);
    app.set_value(&at("timing"), |_| Value::Choice("range".into())).unwrap();
    let handles = app.range_handles();
    assert_eq!(handles.iter().map(|h| h.which).collect::<Vec<_>>(), ["start", "end"]);
    let pull = |app: &mut App, from: [f64; 2], to: [f64; 2], held| {
        let Pressed::Drag(mut drag) = app.tool_press(pointer(from, NONE), None).unwrap() else { panic!("nothing") };
        drag.moved(app, pointer(to, held)).unwrap();
        drag.end(app).unwrap();
    };
    let to = letter(&app, 5, 0.6);
    pull(&mut app, handles[1].line[0], to, HeldKeys { ctrl: true, ..NONE });
    assert_eq!(app.value_now(&at("end")), Some(Value::Number(60.0)));
    let to = letter(&app, 2, 0.5);
    pull(&mut app, handles[0].line[1], to, NONE);
    let start = app.value_now(&at("start")).unwrap().number().unwrap();
    assert!((start - 25.0).abs() < 1.5, "{start}");
    let track = app.comp().unwrap().layers().next().unwrap().track;
    app.store.edit("lock", app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert!(app.range_handles().is_empty(), "a locked layer has none");
}

#[test]
fn a_rest_right_before_the_end_makes_no_step_of_its_own_and_the_middle_gets_no_keys() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One");
    app.end_typing().unwrap();
    app.session.auto_key = true;
    app.begin_typing(layer(&app), None, None).unwrap();
    go(&mut app, CaretStep::Side { forward: true, by_word: false }, false);
    write(&mut app, " and two");
    app.rest_typing();
    app.end_typing().unwrap();
    let anchor = Address::layer(layer(&app), "anchor");
    assert!(app.store.project().prop(&anchor).is_none_or(|p| p.keys.is_empty()));
    app.store.undo();
    assert_eq!(styled(&app).text, "One");
}

#[test]
fn a_new_text_stays_when_he_cannot_see_where_he_writes() {
    let mut app = app(&["text.new"]);
    app.leave_typing().unwrap();
    assert!(app.typing().is_none());
    assert_eq!(app.comp().unwrap().layers().count(), 1);
}

#[test]
fn a_locked_text_is_not_typed_in_and_typing_ends_when_the_text_goes() {
    let mut app = app(&["text.new"]);
    write(&mut app, "One");
    app.store.undo();
    app.store.undo();
    app.look_after_typing().unwrap();
    assert!(app.typing().is_none());
    app.store.redo();
    app.store.redo();
    let layer = app.comp().unwrap().layers().next().unwrap();
    let (id, track) = (layer.id, layer.track);
    assert_eq!(layer.kind, LayerKind::Text);
    app.store.edit("lock", app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert!(app.begin_typing(id, None, None).is_err());
    assert!(app.typing().is_none());
}

#[test]
fn each_animate_command_adds_what_it_changes_to_the_picked_animator_of_every_picked_text() {
    let registry = Registry::default();
    let animate: Vec<_> = registry.iter().filter(|c| c.id.starts_with("text.animate_")).map(|c| c.id.clone()).collect();
    assert!(animate.len() > 10);
    for id in animate {
        let mut app = App::default();
        for _ in 0..3 {
            run(&mut app, "text.new");
            write(&mut app, "Words");
        }
        app.end_typing().unwrap();
        run(&mut app, "layer.select_all");
        if registry.why_not(&id, &app).is_some() {
            assert!(id.starts_with("text.animate_ax_"), "{id}: only an axis the font does not have is grey");
            continue;
        }
        let first = if id == "text.animate_blur" { "text.animate_rot" } else { "text.animate_blur" };
        run(&mut app, first);
        run(&mut app, &id);
        let count = |app: &App| app.selected().iter().map(|l| l.items.of(Family::Animator).len()).collect::<Vec<_>>();
        assert_eq!(count(&app), [1; 3], "{id}: both on the picked one");
        run(&mut app, &id);
        assert_eq!(count(&app), [2; 3], "{id}: it has it, so a new one");
        app.store.undo();
        assert_eq!(count(&app), [1; 3], "{id}: one step");
    }
}

#[test]
fn a_text_beside_the_playhead_is_written_in_on_its_nearest_frame() {
    let mut app = app(&["text.new"]);
    write(&mut app, "abc");
    app.end_typing().unwrap();
    app.go_to(Frame(40));
    // The playhead is now on the first frame after it.
    run(&mut app, "layer.trim_end");
    run(&mut app, "text.edit");
    assert_eq!(app.session.frame, Frame(39));
    write(&mut app, "d");
    assert_eq!(&*styled(&app).text, "d", "all of it was marked");
}
