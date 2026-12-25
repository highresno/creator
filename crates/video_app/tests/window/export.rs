//! From the button to a film on the disk. The window is 460 x 288 and opens in the middle: from 570, 306.

use crate::bench::Bench;
use app_commands::ExportProgress;
use app_time::Frame;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A small comp of some frames, with the window for export open.
fn ready(folder: &Path, frames: i64) -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let comp = app.session.comp.unwrap();
    app.set_comp_size(comp, 0, 320.0).unwrap();
    app.set_comp_size(comp, 1, 180.0).unwrap();
    let place = app.place();
    app.store
        .edit("range", place, |e| {
            e.comp(comp)?.range.end = Frame(frames);
            Ok(())
        })
        .unwrap();
    app.export.choice.folder = Some(folder.to_path_buf());
    bench.window().desk.run("file.export");
    bench.settle();
    bench
}

fn press_the_button(bench: &mut Bench) {
    bench.press(960.0, 570.0);
}

fn progress(bench: &mut Bench) -> ExportProgress {
    bench.window().desk.app.export.progress.clone()
}

#[test]
fn a_comp_becomes_a_film() {
    let folder = folder("export_film");
    let mut bench = ready(&folder, 12);
    bench.picture("export");
    let path = bench.window().desk.app.export.path.clone();
    press_the_button(&mut bench);
    bench.until("the film is made", |bench| matches!(progress(bench), ExportProgress::Done(_)));
    bench.picture("export_done");
    let film = app_media::look_into(&path).unwrap();
    let picture = film.picture.unwrap();
    assert_eq!((picture.stored_size, picture.frames), ([320, 180], 12));
    assert_eq!(bench.window().shell.messages().len(), 1, "he is told, also when he is somewhere else in the app");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_film_can_be_a_quarter_of_the_size() {
    let folder = folder("export_small");
    let mut bench = ready(&folder, 6);
    bench.press(960.0, 410.0);
    bench.picture("export_sizes");
    bench.press(990.0, 512.0);
    assert_eq!(bench.window().desk.app.export.choice.divide(), 4);
    let path = bench.window().desk.app.export.path.clone();
    press_the_button(&mut bench);
    bench.until("the film is made", |bench| matches!(progress(bench), ExportProgress::Done(_)));
    let picture = app_media::look_into(&path).unwrap().picture.unwrap();
    assert_eq!((picture.stored_size, picture.frames), ([80, 45], 6));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_window_shows_the_film_also_when_its_comp_is_gone() {
    let folder = folder("export_gone");
    let mut bench = ready(&folder, 5000);
    let facts = bench.window().desk.app.film_facts().unwrap();
    press_the_button(&mut bench);
    bench.until("it has begun", |bench| matches!(progress(bench), ExportProgress::Working { done: 1.., .. }));
    bench.window().desk.run("file.new_project");
    bench.settle();
    assert!(bench.window().desk.app.comp().is_none());
    assert_eq!(bench.window().desk.app.film_facts(), Some(facts));
    assert!(bench.window().desk.why_not("file.export").is_none(), "he can always come to it");
    bench.picture("export_gone");
    press_the_button(&mut bench);
    bench.until("it has stopped", |bench| progress(bench) == ExportProgress::None);
    bench.settle();
    assert_eq!(bench.window().desk.app.film_facts(), None);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn why_a_film_stopped_stands_there_until_he_tries_again() {
    let folder = folder("export_failed");
    let mut bench = ready(&folder, 12);
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, "not a folder").unwrap();
    press_the_button(&mut bench);
    bench.until("it has failed", |bench| matches!(progress(bench), ExportProgress::Failed(..)));
    let red = bench.picture("export_failed");
    let is_red = |x| red.at(x, 570)[0] > 180 && red.at(x, 570)[2] < 140;
    assert!((580..840).any(is_red), "the reason is beside the button");
    std::fs::remove_file(&folder).unwrap();
}

#[test]
fn a_film_that_is_stopped_leaves_nothing() {
    let folder = folder("export_stopped");
    let mut bench = ready(&folder, 5000);
    press_the_button(&mut bench);
    bench.until("it has begun", |bench| matches!(progress(bench), ExportProgress::Working { done: 1.., .. }));
    bench.picture("export_working");
    press_the_button(&mut bench);
    bench.until("it has stopped", |bench| progress(bench) == ExportProgress::None);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(&folder).unwrap();
}
