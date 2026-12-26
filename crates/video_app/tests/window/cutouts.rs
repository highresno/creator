//! The roto brush in the window. With `CUTOUT_TEST` it is the real models (docs/decisions/0023-cutouts.md); without it
//! only what must work before they are there is tested.

use crate::bench::Bench;
use app_commands::{App, CutoutState, ExportProgress, ViewTool};
use app_cutout::{CUTOUT, CutoutFault, CutoutSetup};
use app_project::{Address, Family, ItemId, Thing, Value};
use app_time::Frame;
use egui::Modifiers;
use std::path::{Path, PathBuf};

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

/// The window with this film in a comp of its own, and the roto brush in his hand.
fn open(setup: CutoutSetup, film: PathBuf) -> Bench {
    let mut bench = Bench::open();
    bench.window().link_cutouts(setup);
    bench.window().dropped(vec![film]);
    bench.until("the film is in", |bench| app(bench).store.project().media().count() == 1);
    let app = app(&mut bench);
    let media = app.store.project().media().next().unwrap().id;
    app.session.media.pick([Thing::Media(media)]);
    bench.window().desk.run("media.new_comp");
    bench.window().desk.run("layer.select_all");
    bench.window().desk.run("tool.cutout");
    bench.settle();
    bench
}

fn setup(folder: &Path) -> CutoutSetup {
    CutoutSetup::new(folder.join("cutouts"), 1 << 30, Some(env!("CARGO_BIN_EXE_video_app").into()))
}

fn part(app: &App) -> Option<ItemId> {
    let mask = app.store.project().comps().flat_map(|c| c.masks()).next()?;
    mask.items.of(Family::Shape).iter().find(|i| i.kind.as_str() == CUTOUT).map(|i| i.id)
}

fn state(app: &App) -> Option<CutoutState> {
    app.cutouts.state(part(app)?)
}

#[test]
fn he_is_told_when_it_can_not_be_made_and_gets_his_stroke_back_with_undo() {
    let folder = tempfile::tempdir().unwrap();
    let film = concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files/film_rate.mp4");
    // Nothing is there, so nothing is fetched either.
    let (runtime, models) = (Some(folder.path().join("none")), Some(folder.path().join("none")));
    let mut bench = open(CutoutSetup { runtime, models, ..setup(folder.path()) }, film.into());
    assert_eq!(app(&mut bench).session.view_tool, ViewTool::Cutout);
    bench.carry([560.0, 300.0], [640.0, 350.0]);
    bench.picture_now("cutout_stroke");
    bench.let_go([640.0, 350.0]);
    let is_failed = |a: &App| matches!(state(a), Some(CutoutState::Failed(CutoutFault::Runtime(_))));
    bench.until("he is told", |bench| is_failed(app(bench)) && !bench.window().shell.messages().is_empty());
    bench.picture("cutout_failed");
    bench.window().desk.run("edit.undo");
    bench.settle();
    assert_eq!(part(app(&mut bench)), None);
    assert_eq!(state(app(&mut bench)), None);
}

#[test]
fn what_he_paints_on_is_cut_out_in_every_frame_and_in_the_export() {
    let Some(test) = std::env::var_os("CUTOUT_TEST").map(PathBuf::from) else {
        eprintln!("no CUTOUT_TEST: not tested with the real models");
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let real = CutoutSetup {
        runtime: Some(test.join("runtime")),
        models: Some(test.join("models")),
        longest: Some(480),
        ..setup(folder.path())
    };
    let mut bench = open(real, test.join("film.mp4"));
    let layer = app(&mut bench).selected()[0].id;
    let place = app(&mut bench).place();
    let comp = app(&mut bench).session.comp.unwrap();
    app(&mut bench)
        .store
        .edit("trim", place, |e| {
            e.trim_end(layer, Frame(6))?;
            e.comp(comp).map(|c| c.range.end = Frame(6))
        })
        .unwrap();
    bench.settle();
    let whole = bench.picture("cutout_before");
    bench.drag([470.0, 260.0], [470.0, 340.0]);
    bench.picture_now("cutout_begun");
    bench.until("it is followed to the end", |bench| state(app(bench)) == Some(CutoutState::Ready));
    let tinted = bench.picture("cutout_tinted");
    assert_ne!(whole.at(465, 300), tinted.at(465, 300), "what is found has a colour while he paints");
    assert_eq!(whole.at(800, 200), tinted.at(800, 200), "the rest is as it was");

    app(&mut bench).session.view_tool = ViewTool::Select;
    let cut = bench.picture("cutout_cut");
    assert_eq!(whole.at(465, 300), cut.at(465, 300));
    assert_ne!(whole.at(800, 200), cut.at(800, 200));

    let edge = Address::new(Thing::Item(part(app(&mut bench)).unwrap()), "cutout_edge");
    app(&mut bench).set_value(&edge, |_| Value::Choice("sharp".into())).unwrap();
    bench.until("the other edge", |bench| state(app(bench)) == Some(CutoutState::Ready));
    bench.picture("cutout_sharp");
    app(&mut bench).export.choice.folder = Some(folder.path().to_path_buf());
    bench.window().desk.run("file.export");
    bench.settle();
    bench.press(960.0, 570.0);
    bench.until("the film", |bench| matches!(app(bench).export.progress, ExportProgress::Done(_)));
    let film = app_media::look_into(&app(&mut bench).export.path.clone()).unwrap();
    assert_eq!(film.picture.unwrap().frames, 6);

    bench.window().desk.run("tool.cutout");
    bench.settle();
    bench.held(Modifiers::ALT);
    bench.carry([440.0, 460.0], [430.0, 490.0]);
    let taking = bench.picture_now("cutout_take_away");
    assert_eq!(whole.at(800, 200), taking.at(800, 200), "he sees the whole film while he paints");
    bench.let_go([430.0, 490.0]);
    bench.held(Modifiers::NONE);
    bench.picture_now("cutout_again");
}
