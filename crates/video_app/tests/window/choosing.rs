//! The window where files and places are chosen.

use crate::bench::Bench;
use app_commands::browse::NameState;
use eframe::egui::{Key, Modifiers};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const RED: &[u8] = include_bytes!("red.png");
const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::CTRL };

/// `Coast film` with a project, notes and pictures in folders.
fn films() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    // Without the links some systems have in the way to it.
    let home = folder.path().canonicalize().unwrap().join("Coast film");
    for within in ["Footage/Phone", "Export", "Sound"] {
        fs::create_dir_all(home.join(within)).unwrap();
    }
    for n in 1..=12 {
        fs::write(home.join(format!("Footage/Harbour {n}.png")), RED).unwrap();
    }
    let film = concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files/h264_groups.mov");
    fs::copy(film, home.join("Footage/Boat.mov")).unwrap();
    fs::write(home.join("Footage/Notes.txt"), "sunrise at 5").unwrap();
    app_format::save(&Default::default(), &home.join("Coast film v01.create")).unwrap();
    (folder, home)
}

/// The window of the app with the one for files over it, in this folder.
fn choosing(command: &str, folder: &Path) -> Bench {
    let mut bench = Bench::with(&["comp.new"]);
    bench.window().desk.app.browse.kept.last = vec![folder.to_path_buf()];
    bench.window().desk.run(command);
    opened(&mut bench);
    bench
}

/// It opens in the next picture, and then the folder is read.
fn opened(bench: &mut Bench) {
    bench.until("the window is open", |b| b.window().desk.app.browse.open.is_some());
    read(bench);
}

fn read(bench: &mut Bench) {
    bench.until("the folder is read", |b| {
        let browse = &b.window().desk.app.browse;
        browse.open.is_none() || browse.reader.state != app_browse::State::Reading
    });
    bench.settle();
}

fn folder(bench: &mut Bench) -> PathBuf {
    bench.window().desk.app.browse.open.as_ref().unwrap().folder().to_path_buf()
}

fn press_on(bench: &mut Bench, words: &str) {
    let at = bench.find(words).unwrap_or_else(|| panic!("{words} is not on screen"));
    bench.press(at.x, at.y);
}

fn twice_on(bench: &mut Bench, words: &str) {
    let at = bench.find(words).unwrap_or_else(|| panic!("{words} is not on screen"));
    bench.press_twice(at.x, at.y);
    read(bench);
}

fn label(code: &str) -> &'static str {
    app_labels::get(code).map(|l| l.text.as_str()).unwrap()
}

#[test]
fn he_goes_to_a_folder_and_takes_files_from_it() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home);
    bench.picture("files_import_list");
    twice_on(&mut bench, "Footage");
    assert_eq!(folder(&mut bench), home.join("Footage"));
    bench.until("the pictures are looked into", |b| b.window().desk.app.browse.reader.items.len() == 15);
    std::thread::sleep(std::time::Duration::from_millis(600));
    bench.settle();
    bench.picture("files_import_pictures");
    press_on(&mut bench, "Harbour 2.png");
    let at = bench.find("Harbour 4.png").unwrap();
    bench.held(Modifiers::SHIFT);
    bench.press(at.x, at.y);
    bench.held(Modifiers::NONE);
    bench.picture("files_import_picked");
    press_on(&mut bench, label("browse_do.import"));
    bench.until("they are in the project", |b| b.window().desk.app.store.project().media().count() == 3);
    let browse = &bench.window().desk.app.browse;
    assert!(browse.open.is_none());
    assert_eq!(browse.kept.last.first(), Some(&home.join("Footage")), "it is under Last used");
}

#[test]
fn a_name_that_is_taken_is_only_replaced_by_a_click() {
    let (_temp, home) = films();
    let mut bench = choosing("file.save_project_as", &home);
    // The home of an empty project is the folder he used last.
    bench.window().desk.app.browse.go(&home);
    read(&mut bench);
    bench.write("Coast film v01");
    let state = |b: &mut Bench| b.window().desk.app.browse.name_state();
    assert_eq!(state(&mut bench), NameState::Taken);
    bench.picture("files_save_taken");
    bench.key(Modifiers::NONE, Key::Enter);
    assert!(bench.window().desk.app.browse.open.is_some(), "Enter replaces nothing");
    let before = fs::read(home.join("Coast film v01.create")).unwrap();
    bench.window().desk.app.browse.change_version(true);
    bench.settle();
    assert_eq!(state(&mut bench), NameState::Free);
    bench.picture("files_save_new_version");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.until("it is saved", |_| home.join("Coast film v02.create").exists());
    assert_eq!(fs::read(home.join("Coast film v01.create")).unwrap(), before);
    bench.until("the window is free", |b| !b.window().is_moving());
    bench.window().desk.run("file.save_project_as");
    opened(&mut bench);
    bench.write("Coast film v01");
    press_on(&mut bench, label("browse.replace"));
    bench.until("it is replaced", |_| fs::read(home.join("Coast film v01.create")).unwrap() != before);
}

#[test]
fn keys_and_letters_in_the_window_are_about_the_files() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home.join("Footage"));
    bench.write("harbour 1");
    read(&mut bench);
    let count = |b: &mut Bench| b.window().desk.app.browse.reader.items.len();
    assert_eq!(count(&mut bench), 4, "1, 10, 11 and 12");
    bench.picture("files_search");
    bench.key(Modifiers::NONE, Key::Escape);
    read(&mut bench);
    assert_eq!(count(&mut bench), 15);
    bench.key(Modifiers::NONE, Key::Backspace);
    read(&mut bench);
    assert_eq!(folder(&mut bench), home);
    let picked = |b: &mut Bench| b.window().desk.app.browse.picked().iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    assert_eq!(picked(&mut bench), ["Footage"], "where he came from");
    bench.key(Modifiers::ALT, Key::ArrowLeft);
    read(&mut bench);
    assert_eq!(folder(&mut bench), home.join("Footage"));
    bench.key(Modifiers::CTRL, Key::A);
    assert_eq!(picked(&mut bench).len(), 15);
    press_on(&mut bench, "Harbour 1.png");
    bench.key(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(picked(&mut bench), ["Harbour 2.png"]);
    bench.key(Modifiers::NONE, Key::Space);
    std::thread::sleep(std::time::Duration::from_millis(400));
    bench.settle();
    bench.picture("files_large");
    assert!(!bench.window().desk.app.session.playing, "the app hears no keys meanwhile");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.key(Modifiers::CTRL, Key::L);
    bench.write(&home.join("Export").display().to_string());
    bench.key(Modifiers::NONE, Key::Enter);
    read(&mut bench);
    assert_eq!(folder(&mut bench), home.join("Export"));
    bench.picture("files_empty");
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(bench.window().desk.app.browse.open.is_none());
}

#[test]
fn a_folder_is_made_and_named_and_files_go_into_it() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home);
    bench.key(CTRL_SHIFT, Key::N);
    bench.until("it is made", |_| home.join(label("browse.new_folder")).is_dir());
    bench.until("it can be named", |b| b.window().desk.app.browse.open.as_ref().is_some_and(|o| o.rename.is_none()));
    read(&mut bench);
    bench.picture("files_new_folder");
    bench.write("Day 1");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.until("it has its name", |_| home.join("Day 1").is_dir());
    read(&mut bench);
    bench.window().desk.app.browse.show_pictures(false);
    bench.settle();
    let (from, to) = (bench.find("Export").unwrap(), bench.find("Day 1").unwrap());
    bench.carry(from.into(), to.into());
    bench.picture_now("files_carried");
    bench.let_go(to.into());
    bench.until("it is moved", |_| home.join("Day 1/Export").is_dir());
    read(&mut bench);
    bench.picture("files_moved");
    press_on(&mut bench, label("browse.undo"));
    bench.until("it is back", |_| home.join("Export").is_dir());
}

#[test]
fn the_project_finds_a_film_that_is_moved_or_renamed_here() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home.join("Footage"));
    twice_on(&mut bench, "Harbour 3.png");
    bench.until("it is in", |b| b.window().desk.app.store.project().media().count() == 1);
    let path = |b: &mut Bench| b.window().desk.app.store.project().media().next().unwrap().path.to_string();
    bench.window().desk.run("file.import");
    opened(&mut bench);
    press_on(&mut bench, "Harbour 3.png");
    bench.key(Modifiers::NONE, Key::F2);
    bench.write("Ferry");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.until("it is renamed", |b| path(b) == home.join("Footage/Ferry.png").display().to_string());
    bench.key(Modifiers::NONE, Key::Backspace);
    read(&mut bench);
    bench.key(Modifiers::NONE, Key::F2);
    bench.write("Film");
    bench.key(Modifiers::NONE, Key::Enter);
    let there = home.join("Film/Ferry.png");
    bench.until("its folder is renamed", |b| path(b) == there.display().to_string());
    assert!(there.is_file());
    read(&mut bench);
    bench.key(Modifiers::NONE, Key::Delete);
    let asks = bench.window().desk.app.browse.open.as_ref().unwrap().asks.clone();
    assert_eq!(asks.map(|a| a.used), Some(1));
    bench.picture("files_asks");
    press_on(&mut bench, label("browse.cancel"));
    assert!(there.is_file());
}

#[test]
fn folders_are_pinned_in_the_project_and_in_the_app() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home);
    let at = bench.find("Sound").unwrap();
    bench.press_right(at.x, at.y);
    bench.picture("files_menu");
    bench.choose("browse.pin_in_project");
    let at = bench.find("Export").unwrap();
    bench.press_right(at.x, at.y);
    bench.choose("browse.pin_in_create");
    bench.picture("files_pins");
    let app = &mut bench.window().desk.app;
    assert_eq!(app.store.project().pinned_folders().len(), 1);
    assert_eq!(app.browse.kept.pins, [home.join("Export")]);
    let at = bench.find_left_of("Sound", 500.0).unwrap();
    bench.press(at.x, at.y);
    read(&mut bench);
    assert_eq!(folder(&mut bench), home.join("Sound"));
    bench.window().desk.run("edit.undo");
    assert_eq!(bench.window().desk.app.store.project().pinned_folders().len(), 0);
}

#[test]
fn a_name_he_leaves_unfinished_never_gets_to_the_file() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home);
    press_on(&mut bench, "Export");
    bench.key(Modifiers::NONE, Key::F2);
    bench.write("Exp");
    // He goes on to another folder with the field open.
    bench.window().desk.app.browse.go(&home.join("Sound"));
    read(&mut bench);
    bench.key(Modifiers::NONE, Key::Backspace);
    read(&mut bench);
    assert_eq!(folder(&mut bench), home, "the keys are about the files again");
    bench.press(700.0, 600.0);
    bench.settle();
    assert!(home.join("Export").is_dir() && !home.join("Exp").exists());
}

#[test]
fn he_stays_in_the_project_until_its_files_are_moved() {
    let (_temp, home) = films();
    let mut bench = choosing("file.import", &home);
    let app = &mut bench.window().desk.app;
    app.move_files_to(vec![home.join("Export")], home.join("Sound"));
    assert!(app.browse.is_moving_files());
    let comps = app.store.project().comps().count();
    bench.window().open_project(&home.join("Coast film v01.create"));
    assert!(!bench.window().is_moving(), "not the other project");
    bench.until("they are there", |b| !b.window().desk.app.browse.is_moving_files());
    assert_eq!(bench.window().desk.app.store.project().comps().count(), comps);
    assert!(home.join("Sound/Export").is_dir());
    bench.window().open_project(&home.join("Coast film v01.create"));
    bench.until("now it is", |b| b.window().desk.app.store.project().comps().count() == 0);
}
