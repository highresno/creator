//! Files from outside: dropped on the window, and project files.

use crate::bench::Bench;
use app_project::Thing;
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
    bench.settle();
    assert_eq!((count(&mut bench), bench.window().shell.messages().len()), ((1, 1), 1), "he stays where he was");
}

#[test]
fn a_clip_has_the_colour_of_its_picture_until_he_turns_that_off() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.window().dropped(vec![red()]);
    assert!((0..100).any(|_| {
        bench.settle();
        count(&mut bench) == (1, 1)
    }));
    let app = &mut bench.window().desk.app;
    let media = app.store.project().media().next().unwrap().id;
    app.session.media.picked = [Thing::Media(media)].into();
    bench.window().desk.run("media.new_comp");
    // On the clip, far from its name.
    let clip = |bench: &mut Bench| bench.picture("timeline_own_color").at(1200, 790);
    let is_red = |[r, g, b]: [u8; 3]| r > g + 25 && r > b + 15;
    assert!((0..50).any(|_| is_red(clip(&mut bench))), "{:?}", clip(&mut bench));
    bench.window().desk.app.preferences.auto_layer_colors = false;
    bench.settle();
    assert!(!is_red(clip(&mut bench)));
}
