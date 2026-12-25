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
fn a_mode_has_its_own_layouts_colour_and_open_tracks_and_changes_nothing_in_the_project() {
    let (mut bench, [_, middle, ..]) = piled();
    bench.window().desk.app.pick([middle]);
    let revision = bench.window().desk.app.store.revision();
    assert_eq!(names(&mut bench), ["layout.cut", "layout.look"].map(app_labels::text));
    assert!(bench.find_left_of("Middle", 280.0).is_none(), "tracks are closed");
    track_row(&bench, 2);
    assert_eq!(lit(&mut bench, "mode_edit", Mode::Composite), 0);
    assert!(lit(&mut bench, "mode_edit", Mode::Edit) > 300);
    enter(&mut bench, Mode::Composite);
    assert_eq!(bench.window().desk.app.mode(), Mode::Composite);
    assert_eq!(names(&mut bench), ["layout.animate", "layout.place", "layout.viewer"].map(app_labels::text));
    assert_eq!(lit(&mut bench, "mode_composite", Mode::Edit), 0);
    assert!(lit(&mut bench, "mode_composite", Mode::Composite) > 40);
    assert!(bench.find_left_of("Middle", 280.0).is_some(), "each layer has a row");
    assert!(bench.find_left_of("High", 280.0).is_some(), "a track with one layer is called what that is called");
    // Another layout here, and the first one there.
    bench.choose("layout.place");
    enter(&mut bench, Mode::Edit);
    bench.choose("layout.look");
    bench.picture("mode_edit_look");
    let shown = |bench: &mut Bench| {
        bench.window().shell.panels().iter().map(|(p, r)| (*p, r.left() < 100.0)).collect::<Vec<_>>()
    };
    let there = shown(&mut bench);
    enter(&mut bench, Mode::Composite);
    bench.picture("mode_composite_place");
    assert_ne!(shown(&mut bench), there);
    enter(&mut bench, Mode::Edit);
    assert_eq!(shown(&mut bench), there);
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
