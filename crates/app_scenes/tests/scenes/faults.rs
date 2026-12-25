use crate::bench::{Bench, at, counted, exact, film, near, seen, viewer, wait};
use app_media::MediaError;
use app_project::ScenePass;
use app_render::MediaPictures;
use app_scenes::{SceneFault, SceneLink, SceneProgram, SceneSetup};
use app_time::Frame;
use std::sync::Arc;

fn code(answer: Result<Arc<app_media::Picture>, MediaError>) -> &'static str {
    answer.unwrap_err().code()
}

#[test]
fn a_crash_costs_one_picture_and_not_more() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let item = bench.count(None, ScenePass::Picture);
    let window = viewer(&link);
    seen(&window, &item, 0).unwrap();
    assert!(bench.crash());
    near(at(&seen(&window, &item, 1).unwrap(), 5, 5), counted(102));
    // Also when it is in the middle of one that a film waits for.
    let (own, film_item) = (link.clone(), item.clone());
    let waits = std::thread::spawn(move || film(&own).picture(&film_item, Frame(2)).unwrap());
    std::thread::sleep(std::time::Duration::from_millis(30));
    bench.crash();
    exact(at(&waits.join().unwrap().unwrap(), 5, 5), counted(103));
}

#[test]
fn what_is_wrong_is_said_and_can_be_tried_again() {
    let Some(bench) = Bench::new() else { return };
    let item = bench.count(None, ScenePass::Picture);
    let none = SceneSetup { program: Some(SceneProgram::at("/no/such/program")), ..bench.setup() };
    let link = Arc::new(SceneLink::start(none).unwrap());
    assert_eq!(code(seen(&viewer(&link), &item, 0)), "error.scene.not_started");
    assert_eq!(code(film(&link).picture(&item, Frame(0)).unwrap()), "error.scene.not_started");
    drop(link);

    let link = bench.link();
    let window = viewer(&link);
    assert_eq!(code(seen(&window, &bench.count(Some("Gone"), ScenePass::Picture), 0)), "error.scene.no_camera");
    near(at(&seen(&window, &item, 0).unwrap(), 5, 5), counted(101));
    let gone = bench.dir.path().join("gone.blend");
    std::fs::rename(&bench.file, &gone).unwrap();
    wait("the file to be missed", || {
        matches!(window.picture(&item, Frame(0)), Some(Err(MediaError::Missing(_)))).then_some(())
    });
    std::fs::rename(&gone, &bench.file).unwrap();
    wait("the file to be back", || matches!(window.picture(&item, Frame(0)), Some(Ok(_))).then_some(()));
    std::fs::write(&bench.file, "not a scene").unwrap();
    assert!(matches!(link.look_into(&bench.file), Err(SceneFault::Damaged(_) | SceneFault::Changed(_))));
}

#[test]
fn he_can_stop_a_film_that_waits() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let item = bench.count(None, ScenePass::Picture);
    let (own, film_item) = (link.clone(), item.clone());
    let waits = std::thread::spawn(move || film(&own).picture(&film_item, Frame(2)).unwrap());
    std::thread::sleep(std::time::Duration::from_millis(300));
    link.interrupt();
    assert_eq!(waits.join().unwrap().unwrap_err(), MediaError::Canceled);
    near(at(&seen(&viewer(&link), &item, 0).unwrap(), 5, 5), counted(101));
}

#[test]
fn a_scene_without_a_camera_and_with_pictures_that_are_gone_says_both() {
    let Some(bench) = Bench::new() else { return };
    let file = bench.dir.path().join("empty.blend");
    let make = format!(
        "import bpy\nfor o in list(bpy.data.objects):\n  bpy.data.objects.remove(o)\nbpy.context.scene.camera = None\n\
         image = bpy.data.images.new('Wood', 4, 4)\nimage.source = 'FILE'\nimage.filepath = '//gone/wood.png'\n\
         image.use_fake_user = True\nbpy.ops.wm.save_as_mainfile(filepath={:?})",
        file.display().to_string()
    );
    std::process::Command::new(&bench.python).args(["-c", &make]).output().unwrap();
    let link = bench.link();
    let facts = link.look_into(&file).unwrap().remove(0);
    assert!(facts.cameras.is_empty());
    let missing = link.take_missing();
    assert!(missing.iter().any(|(_, names)| names.iter().any(|n| n.contains("wood.png"))), "{missing:?}");
    assert!(link.take_missing().is_empty(), "he is told once");
    let item = {
        let mut store = app_project::Store::default();
        let new = facts.media(&file, None, ScenePass::Picture);
        let add = |e: &mut app_project::Edit<'_>| Ok(e.add_scenes(vec![new], None, 0)[0]);
        let id = store.edit("media.import", app_project::Place::default(), add).unwrap();
        store.project().media_item(id).unwrap().clone()
    };
    assert_eq!(code(film(&link).picture(&item, Frame(1)).unwrap()), "error.scene.without_camera");
}

#[test]
fn a_film_that_waits_says_for_which_picture_and_how_long() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    assert!(link.making().is_none());
    let item = bench.count(None, ScenePass::Picture);
    let (own, film_item) = (link.clone(), item.clone());
    let waits = std::thread::spawn(move || film(&own).picture(&film_item, Frame(2)).unwrap());
    let making = wait("it is being made", || link.making());
    assert_eq!((making.scene.as_ref(), making.frame), ("Count", 103));
    waits.join().unwrap().unwrap();
    wait("it is made", || link.making().is_none().then_some(()));
}
