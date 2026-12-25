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
    bench.until("the file is in", |bench| count(bench) == (1, 1));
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
    // Media came in front of it.
    bench.settle();
    bench.press(60.0, 640.0);
    bench.until("the file is in", |bench| count(bench) == (1, 1));
    let app = &mut bench.window().desk.app;
    let media = app.store.project().media().next().unwrap().id;
    app.session.media.picked = [Thing::Media(media)].into();
    bench.window().desk.run("media.new_comp");
    // On the clip, far from its name.
    let clip = |bench: &mut Bench| bench.picture("timeline_own_color").at(1200, 790);
    let is_red = |[r, g, b]: [u8; 3]| r > g + 25 && r > b + 15;
    bench.until("the clip is red", |bench| is_red(clip(bench)));
    bench.window().desk.app.preferences.auto_layer_colors = false;
    bench.settle();
    assert!(!is_red(clip(&mut bench)));
}

/// Until the project is there, or in its new file.
fn moved(bench: &mut Bench) {
    assert!(bench.window().is_moving(), "the window does not wait for the disk");
    bench.until("the project is there", |b| !b.window().is_moving());
    bench.settle();
}

#[test]
fn projects_are_opened_and_saved_beside_the_window() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = Bench::open_in(Some(folder.path().join("app")));
    let film = folder.path().join("film.create");
    let layers = |path: &std::path::Path| {
        let store = app_format::open(path).unwrap().store;
        store.project().comps().map(|c| c.layers().count()).sum::<usize>()
    };
    bench.window().desk.run("layer.new_solid");
    bench.window().save_project_as(&film);
    moved(&mut bench);
    assert_eq!(layers(&film), 1);
    bench.window().desk.run("layer.new_solid");
    bench.window().desk.run("file.new_project");
    bench.harness.step();
    moved(&mut bench);
    assert_eq!((layers(&film), bench.window().desk.app.store.project().comps().count()), (2, 0));
    bench.window().open_project(&film);
    // Nobody can press anything now, but if something is changed all the same it is kept.
    bench.window().desk.run("layer.new_solid");
    moved(&mut bench);
    assert_eq!(bench.window().desk.app.comp().unwrap().layers().count(), 2);
    let kept: Vec<_> = std::fs::read_dir(folder.path().join("app/projects")).unwrap().collect();
    assert_eq!((kept.len(), layers(&kept[0].as_ref().unwrap().path())), (1, 1));
    // One that can not be read leaves him where he was.
    let broken = folder.path().join("broken.create");
    std::fs::write(&broken, "half a proj").unwrap();
    bench.window().open_project(&broken);
    moved(&mut bench);
    assert_eq!(bench.window().desk.app.comp().unwrap().layers().count(), 2);
}

#[test]
fn what_he_presses_while_a_project_is_on_its_way_is_for_neither() {
    use eframe::egui::{Event, Key, Modifiers, PointerButton, RawInput, pos2};
    let folder = tempfile::tempdir().unwrap();
    let mut bench = Bench::open_in(Some(folder.path().to_owned()));
    let key =
        |pressed| Event::Key { key: Key::X, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let button = |pressed| Event::PointerButton {
        pos: pos2(5.0, 5.0),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let all = [key(true), key(false), button(true), button(false), Event::Text("x".into())];
    let given = |bench: &mut Bench| {
        let ctx = bench.harness.ctx.clone();
        let mut input = RawInput { events: all.to_vec(), ..RawInput::default() };
        eframe::App::raw_input_hook(bench.window(), &ctx, &mut input);
        input.events
    };
    assert_eq!(given(&mut bench).len(), 5);
    bench.window().desk.run("file.new_project");
    bench.harness.step();
    assert!(bench.window().is_moving());
    assert_eq!(given(&mut bench), [key(false), button(false)]);
}
