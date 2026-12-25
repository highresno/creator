//! What goes wrong is said, and leaves nothing behind.

use crate::common::{Painter, Scene, export, span, start, waiting};
use app_export::{ExportError, ExportState, Holes, PictureFault};
use app_media::{FilmKind, MediaError};
use app_project::{LayerKind, Name};
use app_time::{Fps, Frame};
use std::path::PathBuf;

fn scene() -> Scene {
    let mut scene = Scene::new(Fps::FPS_25, 60);
    scene.sound("a.wav", span(0, 60));
    scene
}

#[test]
fn canceling_leaves_nothing_and_does_not_touch_the_old_film() {
    let scene = scene();
    std::fs::write(scene.path("film.mov"), "the old film").unwrap();
    let mut plan = scene.plan();
    plan.replace = true;
    for by_dropping in [false, true] {
        let (painter, is_here, go) = waiting(20);
        let export = start(plan.clone(), painter).unwrap();
        is_here.recv().unwrap();
        assert_eq!(scene.films(), ["film.mov", "film.mov.part"]);
        if by_dropping {
            drop(go); // the painter goes on by itself, and the drop waits for it
            drop(export);
        } else {
            export.cancel();
            go.send(()).unwrap();
            assert_eq!(export.wait(), Err(ExportError::Canceled));
        }
        assert_eq!(scene.films(), ["film.mov"]);
        assert_eq!(std::fs::read(scene.path("film.mov")).unwrap(), b"the old film");
    }
}

#[test]
fn a_picture_or_sound_that_fails_stops_the_film_and_says_where() {
    let mut scene = scene();
    let fails = |plan, painter| start(plan, painter).unwrap().wait().unwrap_err();

    let error = fails(scene.plan(), Painter { fault_at: Some(31), ..Painter::default() });
    assert_eq!(
        error,
        ExportError::Picture {
            frame: Frame(31),
            fault: PictureFault::Engine("no memory left on the graphics card".into())
        }
    );
    let error = fails(scene.plan(), Painter { wrong_size: true, ..Painter::default() });
    assert!(matches!(error, ExportError::Film(MediaError::Impossible(_))), "{error:?}");
    let error = fails(scene.plan(), Painter { panic_at: Some(7), ..Painter::default() });
    assert_eq!(error, ExportError::Stopped);

    scene.sound("bad.wav", span(0, 60));
    let ExportError::Sound { path, error } = export(scene.plan()).unwrap_err() else { panic!("no fault in the sound") };
    assert_eq!(PathBuf::from(path), scene.path("bad.wav"));
    assert!(matches!(error, MediaError::Damaged(_)));
    assert!(scene.films().is_empty(), "{:?}", scene.films());
}

#[test]
fn a_breakdown_is_seen_without_waiting_for_it() {
    let scene = scene();
    let export = start(scene.plan(), Painter { panic_at: Some(0), ..Painter::default() }).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while let ExportState::Working { .. } = export.state() {
        assert!(std::time::Instant::now() < until, "it never ends");
        std::thread::yield_now();
    }
    assert_eq!(export.state(), ExportState::Failed(ExportError::Stopped));
}

#[test]
fn a_film_never_takes_the_place_of_another_file_by_itself() {
    let mut scene = scene();
    let film = scene.path("film.mov");
    std::fs::write(&film, "the old film").unwrap();
    assert!(matches!(export(scene.plan()), Err(ExportError::Exists(_))));

    // A file of the project is not replaced even when he says so, however its path is written.
    let around = scene.path("inside");
    std::fs::create_dir(&around).unwrap();
    scene.file(&around.join("..").join("film.mov"));
    let mut plan = scene.plan();
    plan.replace = true;
    assert!(matches!(export(plan), Err(ExportError::InUse(_))));
    assert_eq!(std::fs::read(&film).unwrap(), b"the old film");
}

#[test]
fn a_film_that_may_go_is_replaced() {
    let scene = scene();
    let mut plan = scene.plan();
    plan.replace = true;
    std::fs::write(&plan.path, "the old film").unwrap();
    assert_eq!(export(plan.clone()).unwrap(), plan.path);
    assert!(app_media::look_into(&plan.path).is_ok());
    assert_eq!(scene.films(), ["film.mov"]);
}

#[test]
fn numbered_pictures_with_a_hole_are_exported_and_the_hole_is_told() {
    let mut scene = scene();
    let pictures = ["s_1.png", "s_2.png", "s_5.png"].map(|n| scene.path(n));
    pictures.iter().for_each(|p| std::fs::write(p, "a picture").unwrap());
    let path = scene.path("s_[1-5].png");
    let media = scene.file(&path);
    scene.layer(scene.comp, LayerKind::Video { media }, span(0, 5));
    let film = start(scene.plan(), Painter::default()).unwrap();
    let holes = Holes { path: path.to_str().unwrap().to_owned(), numbers: "3-4".to_owned() };
    assert_eq!(film.holes(), [holes]);
    // Without its last one it is not all there.
    std::fs::remove_file(&pictures[2]).unwrap();
    assert!(matches!(start(scene.plan(), Painter::default()), Err(ExportError::FilesMissing(_))));
}

#[test]
fn files_that_are_gone_are_all_named_before_anything_is_made() {
    let mut scene = scene();
    let comp = scene.comp;
    let away = |scene: &mut Scene, name: &str| {
        let media = scene.file(&scene.path(name));
        LayerKind::Audio { media }
    };
    let one = away(&mut scene, "one.wav");
    scene.layer(comp, one, span(5, 10));
    let inner = scene.edit(|e| Ok(e.add_comp(Name::own("Inner"), [64, 64], Fps::FPS_25, Frame(50))));
    let two = away(&mut scene, "two.wav");
    scene.layer(inner, two, span(0, 10));
    scene.layer(comp, LayerKind::Comp { comp: inner }, span(10, 20));
    // Not in the film: muted, or outside the range.
    let muted = away(&mut scene, "muted.wav");
    let muted = scene.layer(comp, muted, span(20, 30));
    scene.edit(|e| {
        e.layer(muted)?.muted = true;
        Ok(())
    });
    let outside = away(&mut scene, "outside.wav");
    scene.layer(comp, outside, span(40, 60));

    let mut plan = scene.plan();
    plan.range = Some(span(0, 40));
    let gone = ["one.wav", "two.wav"].map(|n| scene.path(n).to_str().unwrap().to_owned());
    assert_eq!(export(plan), Err(ExportError::FilesMissing(gone.to_vec())));
    assert!(scene.films().is_empty());
}

#[test]
fn a_plan_that_can_not_be_carried_out_is_refused_at_once() {
    let scene = scene();
    let mut nothing = scene.plan();
    nothing.range = Some(span(10, 10));
    assert_eq!(export(nothing), Err(ExportError::NoFrames));

    let mut ending = scene.plan();
    ending.path = scene.path("film.mp4");
    assert!(matches!(export(ending), Err(ExportError::Film(MediaError::Impossible(_)))));

    let mut alpha = scene.plan();
    alpha.kind = FilmKind::Prores422;
    assert!(matches!(export(alpha), Err(ExportError::Film(MediaError::Impossible(_)))));

    let mut folder = scene.plan();
    folder.path = scene.path("nowhere").join("film.mov");
    assert!(matches!(export(folder), Err(ExportError::Film(MediaError::Missing(_)))));

    let mut plan = scene.plan();
    plan.project = Default::default();
    assert_eq!(export(plan), Err(ExportError::NoComp));
}
