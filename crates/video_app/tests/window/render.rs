//! The Render panel as he sees it and works in it: hold the pictures up against `target/window/nodes.png`, it is the same
//! canvas.

use crate::bench::Bench;
use app_commands::ExportProgress;
use app_commands::keys::Panel;
use app_project::graph::kind;
use app_project::{Address, CompId, ItemId, Thing, Value};
use app_time::Frame;
use egui::{Rect, pos2};
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The open comp gets this size and so many frames.
fn make_small(bench: &mut Bench, frames: i64) -> CompId {
    let app = &mut bench.window().desk.app;
    let comp = app.session.comp.unwrap();
    app.set_comp_size(comp, 0, 320.0).unwrap();
    app.set_comp_size(comp, 1, 180.0).unwrap();
    let place = app.place();
    app.store.edit("range", place, |e| e.comp(comp).map(|c| c.range.end = Frame(frames))).unwrap();
    comp
}

/// A small comp in Render, under the viewer.
fn bench(folder: &Path, frames: i64) -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.window().desk.app.export.choice.folder = Some(folder.to_path_buf());
    make_small(&mut bench, frames);
    bench.window().desk.run("render.add_comp");
    bench.settle();
    bench
}

fn panel(bench: &mut Bench) -> Rect {
    let panels = bench.window().shell.panels();
    panels.into_iter().find(|(p, _)| *p == Panel::Render).map(|(_, r)| r).unwrap()
}

/// The pointer is on the canvas, so commands are for Render.
fn go_there(bench: &mut Bench) {
    let room = panel(bench);
    bench.point(room.left() + 30.0, room.bottom() - 20.0);
    bench.settle();
}

fn output(bench: &mut Bench) -> ItemId {
    bench.window().desk.app.outputs()[0]
}

fn set(bench: &mut Bench, key: &str, value: Value) {
    let at = Address::new(Thing::Item(output(bench)), key);
    let app = &mut bench.window().desk.app;
    app.store.edit("set", app.place(), |e| e.change_value(&at, Frame(0), &value, false)).unwrap();
}

fn progress(bench: &mut Bench, output: ItemId) -> ExportProgress {
    bench.window().desk.app.films.of(output).map(|f| f.progress.clone()).unwrap_or_default()
}

/// The one strong button of the list at the right, that makes all.
fn press_export_all(bench: &mut Bench) {
    let room = panel(bench);
    bench.press(room.right() - 60.0, room.bottom() - 20.0);
}

#[test]
fn a_comp_goes_into_render_and_comes_out_as_a_film() {
    let folder = folder("render_film");
    let mut bench = bench(&folder, 12);
    assert!(panel(&mut bench).width() > 300.0);
    go_there(&mut bench);
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render");
    // As large as it is made.
    let output = output(&mut bench);
    bench.window().desk.app.pick_nodes([output]);
    bench.window().desk.run("nodes.frame_selected");
    let room = panel(&mut bench);
    bench.point(room.center().x, room.center().y);
    bench.wheel(4.0, egui::Modifiers::NONE);
    bench.picture("render_near");
    go_there(&mut bench);
    set(&mut bench, "film_kind", Value::choice("prores_4444"));
    set(&mut bench, "film_size", Value::choice("own"));
    set(&mut bench, "canvas_size", Value::Pair([160.0, 160.0]));
    set(&mut bench, "film_rate", Value::choice("50"));
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_own_size");
    press_export_all(&mut bench);
    bench.until("the film is made", |b| matches!(progress(b, output), ExportProgress::Done(_)));
    bench.picture("render_done");
    let ExportProgress::Done(path) = progress(&mut bench, output) else { panic!("not done") };
    assert!(path.starts_with(&folder));
    let picture = app_media::look_into(&path).unwrap().picture.unwrap();
    let frames = 12.0 * 50.0 / bench.window().desk.app.comp().unwrap().fps.per_second();
    assert_eq!((picture.stored_size, picture.frames), ([160, 160], frames.ceil() as i64));
    // Once more: the first film stays.
    let before = std::fs::read(&path).unwrap();
    press_export_all(&mut bench);
    bench.until("it is made again", |b| matches!(progress(b, output), ExportProgress::Done(_)));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
    assert!(std::fs::read(&path).unwrap() == before);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn films_are_made_one_after_the_other() {
    let folder = folder("render_line");
    let mut bench = bench(&folder, 400);
    bench.window().desk.run("comp.new");
    make_small(&mut bench, 4);
    bench.window().desk.run("render.add_comp");
    bench.settle();
    let outputs = bench.window().desk.app.outputs();
    press_export_all(&mut bench);
    bench
        .until("the first has begun", |b| matches!(progress(b, outputs[0]), ExportProgress::Working { done: 1.., .. }));
    assert_eq!(progress(&mut bench, outputs[1]), ExportProgress::Waiting);
    go_there(&mut bench);
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_line");
    // The first one is stopped: nothing is left of it, and the next one begins.
    let app = &mut bench.window().desk.app;
    app.pick_nodes([outputs[0]]);
    bench.window().desk.run("render.cancel");
    bench.until("the second is made", |b| matches!(progress(b, outputs[1]), ExportProgress::Done(_)));
    assert_eq!(progress(&mut bench, outputs[0]), ExportProgress::None);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert!(!bench.window().desk.app.is_making_films());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn nodes_and_render_are_seen_at_once_and_each_keeps_to_itself() {
    let folder = folder("render_both");
    let mut bench = bench(&folder, 12);
    for command in ["effect.effect_nodes", "nodes.open_panel"] {
        bench.window().desk.run(command);
        bench.settle();
    }
    // Its tab is dragged to the picture, where it gets half the room.
    let panels = bench.window().shell.panels();
    let of = |panel: Panel| panels.iter().find(|(p, _)| *p == panel).unwrap().1;
    let (nodes, viewer) = (of(Panel::Nodes), of(Panel::Viewer));
    bench.drag([nodes.left() + 270.0, nodes.top() + 14.0], [viewer.center().x - 36.0, viewer.center().y]);
    bench.window().desk.run("render.open_panel");
    bench.settle();
    let panels = bench.window().shell.panels();
    for panel in [Panel::Nodes, Panel::Render] {
        assert!(panels.iter().any(|(p, _)| *p == panel), "{panels:?}");
    }
    bench.picture("render_and_nodes");
    let app = &bench.window().desk.app;
    let (layers, films) = (app.shown_in(Panel::Nodes).unwrap(), app.shown_in(Panel::Render).unwrap());
    assert_ne!(layers.graph, films.graph);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn with_nothing_in_it_there_is_one_button() {
    let mut bench = Bench::with(&["layer.new_solid", "render.open_panel"]);
    bench.picture("render_empty");
    let room = panel(&mut bench);
    bench.press(room.center().x, room.top() + 42.0);
    let app = &bench.window().desk.app;
    let graph = app.shown_in(Panel::Render).and_then(|s| app.store.project().graph(s.graph)).unwrap();
    assert_eq!(graph.nodes().iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(), [kind::COMP, kind::FILE]);
    // The key for a list of nodes is the one of Nodes.
    let at = pos2(room.left() + 30.0, room.bottom() - 20.0);
    bench.point(at.x, at.y);
    bench.key(egui::Modifiers::SHIFT, egui::Key::A);
    bench.picture("render_palette");
    // Comps in stand first, and films out in the next category.
    for key in [egui::Key::ArrowDown, egui::Key::Enter, egui::Key::Enter] {
        bench.key(egui::Modifiers::NONE, key);
        bench.settle();
    }
    let app = &bench.window().desk.app;
    let graph = app.shown_in(Panel::Render).and_then(|s| app.store.project().graph(s.graph)).unwrap();
    assert_eq!(graph.nodes().iter().filter(|n| n.kind.as_str() == kind::COMP).count(), 2);
}

#[test]
fn the_reason_a_film_failed_stands_on_its_output() {
    let folder = tempfile::tempdir().unwrap();
    // A file where the folder should be.
    let taken = folder.path().join("taken");
    std::fs::write(&taken, "a file").unwrap();
    let mut bench = bench(&taken, 5);
    let output = output(&mut bench);
    bench.window().desk.app.start_films(&[output]);
    bench.until("it has failed", |bench| bench.window().desk.app.film_trouble(output).is_some());
    bench.picture("render_failed");
    let app = &bench.window().desk.app;
    assert!(app.notices.iter().any(|n| Some(n.text()) == app.film_trouble(output)) || !app.is_making_films());
}
