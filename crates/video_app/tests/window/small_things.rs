//! Small things that were a little wrong, one test for each.

use crate::bench::Bench;
use app_project::{Address, Value};
use app_time::Frame;
use egui::{Key, Modifiers, PointerButton, pos2};
use std::path::PathBuf;

const NONE: Modifiers = Modifiers::NONE;
/// The middle of the comp in the viewer, and a corner of a layer half as large.
const MIDDLE: [f32; 2] = [608.0, 345.0];
const CORNER: [f32; 2] = [824.0, 466.0];

fn red() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/red.png").into()
}

fn pair(bench: &mut Bench, param: &str) -> [f64; 2] {
    let app = &bench.window().desk.app;
    app.value_now(&Address::layer(app.session.active.unwrap(), param)).unwrap().pair().unwrap()
}

fn set_scale(bench: &mut Bench, scale: [f64; 2]) {
    let app = &mut bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "scale");
    app.set_value(&at, |_| Value::Pair(scale)).unwrap();
    bench.settle();
}

fn type_keys(bench: &mut Bench, keys: &[Key]) {
    keys.iter().for_each(|key| bench.key(NONE, *key));
}

fn media(bench: &mut Bench) -> usize {
    bench.window().desk.app.store.project().media().count()
}

#[test]
fn a_click_on_a_handle_picks_the_layer_that_lies_there() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    set_scale(&mut bench, [50.0; 2]);
    let small = bench.window().desk.app.session.active;
    bench.press(CORNER[0], CORNER[1]);
    let app = &bench.window().desk.app;
    assert!(app.session.active != small && app.session.picked.len() == 1);
    assert!(!app.store.is_dragging() && app.store.next_undo().unwrap().name != "step.scale");
}

#[test]
fn a_flat_layer_stands_still_when_he_asks_for_a_way_it_does_not_have() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(MIDDLE[0] + 100.0, MIDDLE[1]);
    type_keys(&mut bench, &[Key::S, Key::Z]);
    bench.write("200");
    bench.picture("viewer_no_depth");
    assert_eq!(pair(&mut bench, "scale"), [100.0; 2]);
    // Again takes it back.
    type_keys(&mut bench, &[Key::Z, Key::Enter]);
    assert_eq!(pair(&mut bench, "scale"), [200.0; 2]);
}

#[test]
fn a_layer_of_no_size_is_pulled_up_again() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    set_scale(&mut bench, [0.0; 2]);
    bench.point(MIDDLE[0] + 100.0, MIDDLE[1]);
    bench.key(NONE, Key::S);
    bench.point(MIDDLE[0] + 200.0, MIDDLE[1]);
    let [x, y] = pair(&mut bench, "scale");
    assert!((x - 100.0).abs() < 2.0 && x == y, "twice as far from the middle: {x} {y}");
    bench.button(PointerButton::Primary, pos2(MIDDLE[0] + 200.0, MIDDLE[1]), true);
    bench.button(PointerButton::Primary, pos2(MIDDLE[0] + 200.0, MIDDLE[1]), false);
    assert!(!bench.window().desk.app.store.is_dragging());
}

#[test]
fn a_new_length_is_seen_whole() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let comp = app.session.comp.unwrap();
    app.store.edit("test", app.place(), |e| e.comp(comp).map(|c| c.range.end = Frame(1000))).unwrap();
    bench.settle();
    // Near the end of the ruler.
    bench.press(1550.0, 670.0);
    let frame = bench.window().desk.app.session.frame.0;
    assert!(frame > 900, "{frame}");
}

#[test]
fn a_colour_he_has_written_is_kept_and_the_picker_closes() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let at = Address::layer(bench.window().desk.app.targets()[0], "solid_color");
    bench.press(1565.0, 237.0);
    bench.press(1350.0, 474.0);
    bench.write("ff8a3d");
    bench.key(NONE, Key::Enter);
    let app = &bench.window().desk.app;
    assert!(!app.store.is_dragging());
    assert_eq!(app.shelf.recent.len(), 1);
    bench.key(NONE, Key::Escape);
    let app = &bench.window().desk.app;
    assert_ne!(app.value_now(&at), Some(Value::Color([1.0; 4])));
}

#[test]
fn a_project_and_films_let_go_together_are_all_there() {
    let folder = tempfile::tempdir().unwrap();
    let film = folder.path().join("film.CREATE");
    let mut bench = Bench::with(&["comp.new"]);
    bench.window().save_project_as(&film);
    bench.settle();
    bench.window().desk.run("file.new_project");
    bench.settle();
    bench.window().dropped(vec![red(), film]);
    bench.until("both are in", |bench| media(bench) == 1);
    assert_eq!(bench.window().desk.app.store.project().comps().count(), 1);
}

#[test]
fn he_is_told_which_file_it_was_and_why() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = Bench::with(&["comp.new"]);
    for (name, text, why) in
        [("letter.txt", "Dear", "unknown"), ("half.mov", "ftyp", "damaged"), ("none.mov", "", "empty")]
    {
        let path = folder.path().join(name);
        std::fs::write(&path, text).unwrap();
        bench.window().dropped(vec![path]);
        let words = app_labels::text(&format!("error.media.{why}")).replace("{}", "");
        bench.until("he is told", |bench| {
            let said = bench.window().shell.messages();
            said.iter().any(|m| m.contains(name) && m.contains(words.trim()))
        });
    }
}

#[test]
fn a_picture_that_can_not_be_read_any_more_has_a_warning() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.png");
    std::fs::copy(red(), &path).unwrap();
    let mut bench = Bench::with(&[]);
    bench.window().dropped(vec![path.clone()]);
    bench.show_media(640.0);
    bench.until("it is in", |bench| media(bench) == 1);
    std::fs::write(&path, "no picture").unwrap();
    bench.window().desk.app.session.media.pick([]);
    let danger = app_ui_kit::tokens::DANGER.to_array();
    bench.until("the warning", |bench| {
        let seen = bench.picture("media_broken");
        let near = |[r, g, b]: [u8; 3]| [r, g, b].iter().zip(danger).all(|(is, wanted)| is.abs_diff(wanted) < 12);
        (240..380).any(|x| (670..770).any(|y| near(seen.at(x, y))))
    });
}

#[test]
fn a_new_layout_is_named_at_once() {
    let mut bench = Bench::open();
    bench.window().desk.run("layout.save_as_new");
    bench.settle();
    bench.picture("layout_named");
    bench.write("Cutting");
    bench.key(NONE, Key::Enter);
    bench.picture("layout_named_done");
    assert!(bench.window().shell.layouts().contains(&"Cutting".to_owned()));
}

#[test]
fn in_a_narrow_window_the_names_of_values_stay() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let name = app_labels::text("param.position");
    assert!(bench.find(name).is_some());
    bench.harness.set_size(egui::vec2(1100.0, 900.0));
    bench.picture("properties_narrow");
    assert!(bench.find(name).is_some(), "the list gives way and not the names");
    // As small as it gets, with the comp in it.
    bench.window().desk.app.pick([]);
    bench.harness.set_size(egui::vec2(640.0, 420.0));
    bench.picture("properties_least");
    let size = bench.find(app_labels::text("param.comp_size")).unwrap();
    let first = bench.find("3840").unwrap();
    assert!(first.x > size.x + 20.0, "the number stands beside its name and not over it");
}

#[test]
fn backspace_works_over_the_whole_row_of_a_value() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let color = Address::layer(app.targets()[0], "solid_color");
    app.set_value(&color, |_| Value::Color([1.0, 0.0, 0.0, 1.0])).unwrap();
    bench.settle();
    // Between the name and the colour.
    bench.point(1532.0, 237.0);
    bench.key(NONE, Key::Backspace);
    let app = &bench.window().desk.app;
    assert_eq!(app.value_now(&color), Some(Value::Color([1.0; 4])));
}

#[test]
fn a_bin_let_go_on_empty_ground_comes_out_of_the_one_it_is_in() {
    let mut bench = Bench::with(&["comp.new"]);
    let app = &mut bench.window().desk.app;
    let [outer, inner] = app
        .store
        .edit("test", app.place(), |e| {
            let outer = e.add_bin(None);
            let inner = e.add_bin(Some(outer));
            e.rename(app_project::Thing::Bin(outer), "Outer")?;
            e.rename(app_project::Thing::Bin(inner), "Inner")?;
            Ok([outer, inner])
        })
        .unwrap();
    bench.show_media(640.0);
    // The arrow beside the outer one.
    bench.press(20.0, 727.0);
    bench.picture("media_bins");
    let parent = |bench: &mut Bench| {
        let bins = bench.window().desk.app.store.project();
        bins.bins().find(|b| b.id == inner).unwrap().parent
    };
    assert_eq!(parent(&mut bench), Some(outer));
    let at = bench.find("Inner").unwrap();
    bench.drag([at.x, at.y], [at.x, 860.0]);
    assert_eq!(parent(&mut bench), None);
}
