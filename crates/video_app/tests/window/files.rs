//! Files from outside: dropped on the window, and project files.

use crate::bench::Bench;
use std::path::PathBuf;

fn red() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/red.png").into()
}

/// How many files and comps the project has.
fn count(bench: &mut Bench) -> (usize, usize) {
    let project = bench.window().desk.app.store.project();
    (project.media().count(), project.comps().count())
}

#[test]
fn files_let_go_over_the_window_go_into_the_media_and_a_project_is_opened() {
    let folder = std::env::temp_dir().join(format!("video_app_files_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let film = folder.join("film.create");
    let mut bench = Bench::with(&["comp.new"]);
    bench.window().dropped(vec![red()]);
    let there = (0..100).any(|_| {
        bench.settle();
        count(&mut bench) == (1, 1)
    });
    assert!(there, "the file did not come in");
    bench.window().save_project_as(&film);
    for id in ["comp.new", "file.new_project"] {
        bench.window().desk.run(id);
        bench.settle();
    }
    assert_eq!(count(&mut bench), (0, 0));
    bench.window().dropped(vec![film]);
    bench.settle();
    assert_eq!(count(&mut bench), (1, 1));
    assert!(bench.window().desk.app.comp().is_some(), "the comp in it is shown");
    bench.window().dropped(vec![folder.join("not there.create")]);
    assert_eq!((count(&mut bench), bench.window().desk.app.notices.len()), ((1, 1), 1), "he stays where he was");
    bench.settle();
    assert_eq!((count(&mut bench), bench.window().shell.messages().len()), ((1, 1), 1), "he stays where he was");
}
