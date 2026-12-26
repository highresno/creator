//! Another project is to take the place of one that has no file: he is asked, and nothing is lost whatever he says.

use crate::bench::Bench;
use app_commands::{Unsaved, WhyStay};
use eframe::egui::{Key, Modifiers};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// With his work kept in the folder `app`, and a solid in a project without a file.
fn begun() -> (TempDir, Bench) {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = Bench::open_in(Some(folder.path().join("app")));
    bench.window().desk.run("layer.new_solid");
    bench.settle();
    (folder, bench)
}

fn layers_in(path: &Path) -> usize {
    app_format::open(path).unwrap().store.project().comps().map(|c| c.layers().count()).sum()
}

fn layers(bench: &mut Bench) -> usize {
    bench.window().desk.app.store.project().comps().map(|c| c.layers().count()).sum()
}

fn aside(folder: &TempDir) -> Vec<PathBuf> {
    std::fs::read_dir(folder.path().join("app/projects")).unwrap().map(|e| e.unwrap().path()).collect()
}

fn asks(bench: &mut Bench) -> bool {
    bench.window().desk.app.asks_to_save
}

fn asked(bench: &mut Bench) {
    bench.until("he is asked", asks);
    bench.settle();
}

fn press(bench: &mut Bench, code: &str) {
    let words = app_labels::text(code);
    let at = bench.find(words).unwrap_or_else(|| panic!("{words} is not on screen"));
    bench.press(at.x, at.y);
    bench.until("no project is on its way", |b| !b.window().is_moving());
    bench.settle();
}

fn new(bench: &mut Bench) {
    bench.window().desk.run("file.new_project");
    asked(bench);
}

#[test]
fn he_stays_in_the_project_when_he_cancels() {
    let (folder, mut bench) = begun();
    new(&mut bench);
    bench.picture("unsaved_question");
    bench.key(Modifiers::NONE, Key::Delete);
    assert_eq!((asks(&mut bench), layers(&mut bench)), (true, 1), "keys are for the question");
    press(&mut bench, "unsaved.stay");
    assert!(!asks(&mut bench));
    new(&mut bench);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.settle();
    assert_eq!((asks(&mut bench), layers(&mut bench), aside(&folder).len()), (false, 1, 0));
}

#[test]
fn what_he_does_not_save_is_found_at_the_side_when_he_opens() {
    let (folder, mut bench) = begun();
    new(&mut bench);
    press(&mut bench, "unsaved.let_go");
    assert_eq!((layers(&mut bench), aside(&folder).len()), (0, 1));
    // An empty one is nothing to ask about.
    bench.window().desk.run("file.new_project");
    bench.settle();
    assert!(!asks(&mut bench));
    bench.window().desk.run("file.open_project");
    bench.until("the window is open", |b| b.window().desk.app.browse.open.is_some());
    bench.settle();
    press(&mut bench, "browse.unsaved");
    bench.until("the folder is read", |b| !b.window().desk.app.browse.reader.items.is_empty());
    bench.picture("unsaved_projects");
    let own = folder.path().join("app/projects");
    assert_eq!(bench.window().desk.app.browse.open.as_ref().unwrap().folder(), own);
}

#[test]
fn he_goes_on_only_when_it_is_saved() {
    let (folder, mut bench) = begun();
    new(&mut bench);
    press(&mut bench, "unsaved.save");
    assert!(bench.window().desk.app.browse.open.is_some(), "he chooses a place");
    bench.window().desk.app.browse.close();
    bench.settle();
    assert_eq!((layers(&mut bench), asks(&mut bench), aside(&folder).len()), (1, false, 0), "he changed his mind");
    // Saving it later by himself does not bring the new project after all.
    let film = folder.path().join("film.create");
    bench.window().save_project_as(&film);
    bench.until("it is saved", |b| !b.window().is_moving());
    bench.settle();
    assert_eq!((layers(&mut bench), layers_in(&film)), (1, 1));
    // It has a file now, so nobody asks.
    bench.window().desk.run("file.new_project");
    bench.until("a new one", |b| layers(b) == 0);
    assert!(!asks(&mut bench));
}

#[test]
fn the_project_he_lets_go_over_the_window_comes_after_the_question() {
    let (folder, mut bench) = begun();
    let other = folder.path().join("other.create");
    app_format::save(&Default::default(), &other).unwrap();
    let red = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/red.png"));
    bench.window().dropped(vec![other.clone(), red]);
    asked(&mut bench);
    bench.window().answer_unsaved(Unsaved::Save);
    // A place that can not be written to: he stays.
    bench.window().desk.app.browse.close();
    bench.window().save_project_as(&other.join("no folder.create"));
    bench.until("it was tried", |b| !b.window().is_moving());
    bench.settle();
    assert_eq!((layers(&mut bench), layers_in(&other)), (1, 0));
    // And with one that can.
    bench.window().dropped(vec![other]);
    asked(&mut bench);
    bench.window().answer_unsaved(Unsaved::Save);
    bench.window().desk.app.browse.close();
    let film = folder.path().join("film.create");
    bench.window().save_project_as(&film);
    bench.until("the other one is open", |b| layers(b) == 0);
    assert_eq!((layers_in(&film), aside(&folder).len()), (1, 0));
}

#[test]
fn what_he_cancelled_does_not_come_later() {
    let (folder, mut bench) = begun();
    let home = folder.path().canonicalize().unwrap();
    for name in ["Export", "Sound"] {
        std::fs::create_dir(home.join(name)).unwrap();
    }
    new(&mut bench);
    bench.window().answer_unsaved(Unsaved::Save);
    let app = &mut bench.window().desk.app;
    app.move_files_to(vec![home.join("Export")], home.join("Sound"));
    app.browse.close();
    bench.harness.step();
    bench.window().save_project_as(&home.join("film.create"));
    bench.until("all is done", |b| !b.window().is_moving() && !b.window().desk.app.browse.is_moving_files());
    bench.settle();
    assert_eq!(layers(&mut bench), 1);
}

#[test]
fn closing_the_app_is_asked_about_first() {
    let (_folder, mut bench) = begun();
    new(&mut bench);
    bench.window().desk.app.stays = Some(WhyStay::MakingFilm);
    bench.settle();
    assert!(bench.find(app_labels::text("unsaved.question")).is_none());
    assert!(bench.find(app_labels::text("closing.making_film")).is_some());
    bench.key(Modifiers::NONE, Key::Escape);
    bench.settle();
    assert!(asks(&mut bench) && bench.find(app_labels::text("unsaved.question")).is_some());
}
