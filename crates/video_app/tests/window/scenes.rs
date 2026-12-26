//! 3D scenes in the window. With `SCENE_LIBRARY` set to a Python that has the 3D program as a library, it is the real
//! one; without it only what must work when nobody has it is tested.

use crate::bench::Bench;
use app_commands::{App, ExportProgress};
use app_project::{ScenePass, Thing};
use app_scenes::{SceneProgram, SceneSetup};
use app_time::Frame;
use std::path::{Path, PathBuf};
use std::process::Command;

fn open(folder: &Path, program: SceneProgram) -> Bench {
    let mut bench = Bench::open();
    let folder = folder.join("app");
    let setup = SceneSetup { folder, signs: None, program: Some(program), most_bytes: 1 << 28 };
    let ctx = bench.harness.ctx.clone();
    bench.window().link_scenes(&ctx, setup);
    bench
}

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn until(bench: &mut Bench, what: &str, there: impl Fn(&mut App) -> bool) {
    bench.until(what, |bench| there(app(bench)));
}

/// The scenes of the tests of the link. `None` = there is no 3D program here.
fn real(folder: &Path) -> Option<(Bench, PathBuf)> {
    let Some(python) = std::env::var_os("SCENE_LIBRARY") else {
        eprintln!("no SCENE_LIBRARY: not tested against a real 3D program");
        return None;
    };
    let file = folder.join("scenes.blend");
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../app_scenes/tests/scenes/scenes.py");
    let made = Command::new(&python).arg(script).arg(&file).output().unwrap();
    assert!(file.is_file(), "{}", String::from_utf8_lossy(&made.stderr));
    Some((open(folder, SceneProgram::library(python)), file))
}

/// The scene "Count" as a layer in a comp of its own size, with the Media panel in front.
fn count_in_a_comp(bench: &mut Bench, file: PathBuf) {
    bench.window().dropped(vec![file]);
    until(bench, "the scenes are in", |a| a.store.project().media().count() > 1);
    let app = app(bench);
    let is_count = |s: &app_project::SceneSource| s.scene == "Count";
    let count = app.store.project().media().find(|m| m.scene.as_ref().is_some_and(is_count)).unwrap().id;
    app.session.media.pick([Thing::Media(count)]);
    bench.window().desk.run("media.new_comp");
}

fn left(app: &mut App) -> Option<usize> {
    let comp = app.session.comp?;
    app.scene_list(comp).map(|all| all.iter().map(|s| s.left).sum())
}

#[test]
fn a_scene_is_seen_made_ready_and_exported() {
    let folder = tempfile::tempdir().unwrap();
    let Some((mut bench, file)) = real(folder.path()) else { return };
    count_in_a_comp(&mut bench, file);
    bench.settle();
    bench.show_media(640.0);
    until(&mut bench, "the viewer has it", |a| a.scenes.link().is_some_and(|l| l.round() > 0));
    // One more pass and camera: they lie beside the first.
    let before = app(&mut bench).store.project().media().count();
    let id = app(&mut bench).store.project().media().next().unwrap().id;
    app(&mut bench).add_scene_view(id, |s| s.pass = ScenePass::Depth).unwrap();
    assert_eq!(app(&mut bench).store.project().media().count(), before + 1);
    std::thread::sleep(std::time::Duration::from_secs(4));
    let seen = bench.picture("scene_media");
    let [r, g, b] = seen.at(560, 330);
    assert!(r > g && g > b && r > 200, "the left half of the scene shines: {:?}", [r, g, b]);

    bench.window().desk.run("scene.list");
    until(&mut bench, "what must be made is known", |a| left(a) == Some(40));
    bench.picture("scene_list");
    bench.window().desk.run("scene.make_all");
    until(&mut bench, "all frames are made", |a| left(a) == Some(0));
    bench.picture("scene_list_made");
    bench.key(egui::Modifiers::NONE, egui::Key::Escape);

    app(&mut bench).export.choice.folder = Some(folder.path().to_path_buf());
    bench.window().desk.run("file.export");
    bench.settle();
    bench.press(960.0, 570.0);
    until(&mut bench, "the film", |a| matches!(a.export.progress, ExportProgress::Done(_)));
    let film = app_media::look_into(&app(&mut bench).export.path.clone()).unwrap();
    assert_eq!(film.picture.unwrap().frames, 40);

    bench.window().desk.run("layer.select_all");
    bench.window().desk.run("scene.add_layers");
    until(&mut bench, "the camera is a layer", |a| a.comp().is_some_and(|c| c.layers().count() > 1));
    assert!(app(&mut bench).selected().iter().all(|l| l.span.start == Frame(0)));
    bench.picture("scene_layers");
}

#[test]
fn a_scene_goes_through_render_to_a_film_that_makes_its_own_frames() {
    let folder = tempfile::tempdir().unwrap();
    let Some((mut bench, file)) = real(folder.path()) else { return };
    count_in_a_comp(&mut bench, file);
    bench.settle();
    let films = folder.path().join("films");
    std::fs::create_dir(&films).unwrap();
    app(&mut bench).export.choice.folder = Some(films);
    let place = app(&mut bench).place();
    let comp = app(&mut bench).session.comp.unwrap();
    app(&mut bench).store.edit("range", place, |e| e.comp(comp).map(|c| c.range.end = Frame(6))).unwrap();
    bench.window().desk.run("render.add_comp");
    bench.settle();
    bench.window().desk.run("render.start_all");
    let film = app(&mut bench).planned()[0].film.clone();
    let state = |a: &App| a.films.of(&film).map(|f| f.progress.clone()).unwrap_or_default();
    until(&mut bench, "the film", |a| matches!(state(a), ExportProgress::Done(_)));
    let ExportProgress::Done(path) = state(app(&mut bench)) else { panic!("not done") };
    assert_eq!(app_media::look_into(&path).unwrap().picture.unwrap().frames, 6);
    until(&mut bench, "the list knows they are made", |a| left(a) == Some(0));
}

#[test]
fn without_the_3d_program_he_is_told_and_the_rest_works() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.blend");
    std::fs::write(&file, "a scene").unwrap();
    let mut bench = open(folder.path(), SceneProgram::at(folder.path().join("none")));
    bench.window().dropped(vec![file]);
    bench.until("he hears why nothing came", |bench| !bench.window().shell.messages().is_empty());
    assert_eq!(app(&mut bench).store.project().media().count(), 0);
    bench.window().desk.run("layer.new_solid");
    bench.settle();
    assert_eq!(app(&mut bench).selected().len(), 1);
}

/// A scene the 3D program never gets ready.
#[test]
#[cfg(unix)]
fn a_picture_that_is_late_has_a_mark_and_one_that_is_right_has_none() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let (program, file) = (folder.path().join("program"), folder.path().join("a.blend"));
    std::fs::write(&program, "#!/bin/sh\nexec sleep 20\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(&file, "a scene").unwrap();
    let mut bench = open(folder.path(), SceneProgram::at(&program));
    bench.window().desk.run("comp.new");
    bench.settle();
    let mark = |bench: &mut Bench, name: &str| {
        let seen = bench.picture(name);
        let bright = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
        // Wide enough for any words before it: they are the same in both pictures.
        let [left, top, right, bottom] = [150, 581, 280, 587];
        (top..bottom)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .filter(|(x, y)| bright(seen.at(*x, *y)) > 250)
            .count()
    };
    let without = mark(&mut bench, "scene_not_late");
    let facts = app_scenes::SceneFacts {
        name: "One".into(),
        cameras: vec![],
        size: [640, 360],
        fps: app_time::Fps::FPS_25,
        first: 1,
        last: 25,
        clear: false,
        agx: false,
    };
    let app = app(&mut bench);
    let (comp, place) = (app.session.comp.unwrap(), app.place());
    let new = facts.media(&file, None, ScenePass::Picture);
    app.store
        .edit("add", place, |e| {
            let media = e.add_scenes(vec![new], None, 0)[0];
            let track = e.comp(comp)?.tracks[0].id;
            let span = app_project::Span { start: Frame(0), end: Frame(25) };
            e.add_layer(comp, track, span, app_project::LayerKind::Video { media }, app_project::Name::Source)
        })
        .unwrap();
    bench.settle();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(mark(&mut bench, "scene_late") > without + 10);
}

#[test]
fn he_is_asked_about_agx_when_the_scene_uses_it() {
    use app_project::ColorView::{Agx, Standard};
    let folder = tempfile::tempdir().unwrap();
    let Some((mut bench, file)) = real(folder.path()) else { return };
    count_in_a_comp(&mut bench, file);
    let view_of = |app: &App| app.comp().unwrap().color_view;
    // Not `settle`: the time passes, and the message with it.
    let about = app_labels::text("message.scene_uses_agx");
    let is_said = |bench: &mut Bench| bench.window().shell.messages().iter().any(|m| m.contains(about));
    for _ in 0..20 {
        bench.harness.step();
    }
    assert!(is_said(&mut bench));
    assert_eq!(view_of(app(&mut bench)), Standard, "nothing changes by itself");
    bench.picture("scene_agx");
    bench.window().desk.run("comp.use_agx");
    bench.settle();
    assert_eq!(view_of(app(&mut bench)), Agx);
    // Once is enough, also when he takes it back.
    bench.window().desk.run("edit.undo");
    for _ in 0..20 {
        bench.harness.step();
    }
    assert_eq!(view_of(app(&mut bench)), Standard);
    assert!(!is_said(&mut bench));
}
