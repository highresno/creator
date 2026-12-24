//! From the button to a film on the disk. The window is 460 x 256 and opens in the middle: from 570, 322.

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
    bench.press(960.0, 554.0);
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
    let done = (0..200).any(|_| {
        bench.settle();
        matches!(progress(&mut bench), ExportProgress::Done(_))
    });
    assert!(done, "{:?} {:?}", progress(&mut bench), bench.window().shell.messages());
    bench.picture("export_done");
    let film = app_media::look_into(&path).unwrap();
    let picture = film.picture.unwrap();
    assert_eq!((picture.stored_size, picture.frames), ([320, 180], 12));
    assert_eq!(bench.window().shell.messages().len(), 1, "he is told, also when he is somewhere else in the app");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_film_that_is_stopped_leaves_nothing() {
    let folder = folder("export_stopped");
    let mut bench = ready(&folder, 5000);
    press_the_button(&mut bench);
    let going = (0..100).any(|_| {
        bench.settle();
        matches!(progress(&mut bench), ExportProgress::Working { done: 1.., .. })
    });
    assert!(going, "{:?}", progress(&mut bench));
    bench.picture("export_working");
    press_the_button(&mut bench);
    let stopped = (0..100).any(|_| {
        bench.settle();
        progress(&mut bench) == ExportProgress::None
    });
    assert!(stopped, "{:?}", progress(&mut bench));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(&folder).unwrap();
}
