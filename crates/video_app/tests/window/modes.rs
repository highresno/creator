//! Edit and Composite: two ways of working on the same project.

use crate::bench::Bench;
use crate::timeline_open::{piled, track_row};
use app_commands::Mode;
use app_ui_kit::tokens;
use egui::{Key, Modifiers};

/// On the button of this mode, the first two at the top.
fn enter(bench: &mut Bench, mode: Mode) {
    let composite = bench.find(app_labels::text("in_menu.mode.composite")).unwrap();
    let edit = bench.find_left_of(app_labels::text("in_menu.mode.edit"), composite.x).unwrap();
    let at = if mode == Mode::Edit { edit } else { composite };
    bench.press(at.x, at.y);
}

fn names(bench: &mut Bench) -> Vec<String> {
    bench.window().shell.layouts()
}

/// How much of the screen has the colour of this mode, under the line with the sign of the app.
fn lit(bench: &mut Bench, name: &str, mode: Mode) -> usize {
    let seen = bench.picture(name);
    let color = tokens::accent_of(mode).to_array();
    let is = |(x, y): &(u32, u32)| seen.at(*x, *y).iter().zip(color).all(|(a, b)| a.abs_diff(b) < 4);
    (0..1600).flat_map(|x| (44..900).step_by(2).map(move |y| (x, y))).filter(is).count()
}

#[test]
fn a_mode_has_its_own_colour_and_open_tracks_and_changes_neither_the_panels_nor_the_project() {
    let (mut bench, [_, middle, ..]) = piled();
    bench.window().desk.app.pick([middle]);
    let revision = bench.window().desk.app.store.revision();
    let all = ["layout.cut", "layout.animate", "layout.place", "layout.viewer"].map(app_labels::text);
    assert_eq!(names(&mut bench), all);
    assert!(bench.find_left_of("Middle", 280.0).is_none(), "tracks are closed");
    track_row(&bench, 2);
    assert_eq!(lit(&mut bench, "mode_edit", Mode::Composite), 0);
    assert!(lit(&mut bench, "mode_edit", Mode::Edit) > 40);
    enter(&mut bench, Mode::Composite);
    assert_eq!(bench.window().desk.app.mode(), Mode::Composite);
    assert_eq!(names(&mut bench), all);
    assert_eq!(lit(&mut bench, "mode_composite", Mode::Edit), 0);
    assert!(lit(&mut bench, "mode_composite", Mode::Composite) > 40);
    assert!(bench.find_left_of("Middle", 280.0).is_some(), "each layer has a row");
    assert!(bench.find_left_of("High", 280.0).is_some(), "a track with one layer is called what that is called");
    // The panels stay as he has them, also those he has moved without saving.
    let shown = |bench: &mut Bench| bench.window().shell.panels();
    bench.choose("layout.place");
    enter(&mut bench, Mode::Edit);
    bench.picture("mode_edit_place");
    let place = shown(&mut bench);
    enter(&mut bench, Mode::Composite);
    bench.picture("mode_composite_place");
    assert_eq!(shown(&mut bench), place);
    bench.choose("layout.cut");
    assert_ne!(shown(&mut bench), place);
    let app = &bench.window().desk.app;
    assert_eq!((app.store.revision(), app.session.picked.len()), (revision, 1));
}

#[test]
fn it_opens_in_the_mode_he_left() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = Bench::open_in(Some(folder.path().to_owned()));
    bench.settle();
    enter(&mut bench, Mode::Edit);
    bench.window().desk.run("layout.save_as_new");
    bench.settle();
    bench.key(Modifiers::NONE, Key::Enter);
    let before = names(&mut bench);
    eframe::App::on_exit(bench.window());
    drop(bench);
    let mut bench = Bench::open_in(Some(folder.path().to_owned()));
    bench.settle();
    assert_eq!((bench.window().desk.app.mode(), names(&mut bench)), (Mode::Edit, before));
    drop(bench);
}

#[test]
fn in_edit_a_clip_has_no_row_for_its_keyframes_but_one_for_its_volume() {
    let mut bench = Bench::with(&["layer.new_solid", "key.position"]);
    let position = app_labels::text("param.position");
    bench.window().desk.run("km.show_keyed");
    bench.settle();
    assert!(bench.find_left_of(position, 280.0).is_some());
    enter(&mut bench, Mode::Edit);
    bench.picture("edit_without_keyframes");
    assert!(bench.find_left_of(position, 280.0).is_none());
    bench.window().desk.run("km.show_keyed");
    bench.settle();
    assert!(bench.find_left_of(position, 280.0).is_none());
    enter(&mut bench, Mode::Composite);
    assert!(bench.find_left_of(position, 280.0).is_some(), "as he left it");
}
