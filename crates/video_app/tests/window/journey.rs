//! A whole small job, from an empty window to a finished film: what each part does alone is tested elsewhere.

use crate::bench::Bench;
use app_commands::{App, ExportProgress, ViewTool};
use app_project::{Address, LayerKind};
use app_time::Frame;
use egui::{Key, Modifiers};
use std::path::PathBuf;

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn run(bench: &mut Bench, command: &str) {
    assert_eq!(bench.window().desk.why_not(command), None, "{command}");
    bench.window().desk.run(command);
    bench.settle();
}

#[test]
fn files_become_a_moving_star_that_is_saved_opened_again_and_exported() {
    let folder = std::env::temp_dir().join(format!("video_app_journey_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let films = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files"));
    let mut bench = Bench::open();
    bench.window().dropped(vec![films.join("h264_groups.mov"), films.join("voice.ogg")]);
    bench.until("the files are in", |b| app(b).store.project().media().count() == 2);
    let media = app(&mut bench).store.project().media().map(|m| app_project::Thing::Media(m.id)).collect();
    app(&mut bench).session.media.picked = media;
    run(&mut bench, "media.new_comp");
    bench.picture("journey_1_comp");
    app(&mut bench).session.view_tool = ViewTool::Star;
    bench.drag([450.0, 150.0], [650.0, 350.0]);
    app(&mut bench).session.view_tool = ViewTool::Select;
    bench.picture("journey_2_star");
    // Nothing picked in it: what he does is done to the whole layer.
    app(&mut bench).pick_shapes([]);
    // Two keys on its place, ten frames apart.
    let star = app(&mut bench).selected()[0].id;
    let place = Address::layer(star, "position");
    run(&mut bench, "key.position");
    app(&mut bench).go_to(Frame(10));
    bench.settle();
    bench.point(600.0, 300.0);
    bench.key(Modifiers::NONE, Key::G);
    bench.point(700.0, 340.0);
    bench.press(700.0, 340.0);
    bench.picture("journey_3_moved");
    let keys = |b: &mut Bench| app(b).store.project().prop(&place).map_or(0, |p| p.keys.len());
    assert_eq!(keys(&mut bench), 1, "auto key is off");
    bench.key(Modifiers::NONE, Key::I);
    assert_eq!(keys(&mut bench), 2, "I gives what he changed here its key");
    bench.key(Modifiers::CTRL, Key::Space);
    bench.write(app_labels::text("effect.glow"));
    bench.key(Modifiers::NONE, Key::Enter);
    let before = bench.picture("journey_4_effect");
    let saved = folder.join("star.create");
    bench.window().save_project_as(&saved);
    bench.settle();
    run(&mut bench, "file.new_project");
    assert_eq!(app(&mut bench).store.project().comps().count(), 0);
    bench.window().dropped(vec![saved]);
    bench.until("the project is open", |b| app(b).comp().is_some());
    app(&mut bench).go_to(Frame(10));
    // Not to the last bit: the film may be shown from its light copy by now.
    bench.until("it looks as it did", |b| {
        let now = b.picture("journey_5_opened");
        let apart = |x| (0..3).map(move |n| (x, n));
        let apart = (200..1000).step_by(50).flat_map(apart);
        let apart = apart.map(|(x, n)| now.at(x, 320)[n].abs_diff(before.at(x, 320)[n])).max();
        println!("{apart:?} apart");
        apart < Some(12)
    });
    assert!(app(&mut bench).comp().unwrap().layers().any(|l| l.kind == LayerKind::Vector));
    app(&mut bench).export.choice.folder = Some(folder.clone());
    run(&mut bench, "file.export");
    let film = app(&mut bench).export.path.clone();
    bench.press(960.0, 554.0);
    bench.until("the film is made", |b| matches!(app(b).export.progress, ExportProgress::Done(_)));
    bench.picture("journey_6_film");
    let made = app_media::look_into(&film).unwrap();
    assert!(made.picture.is_some() && made.sound.is_some());
    std::fs::remove_dir_all(&folder).unwrap();
}
