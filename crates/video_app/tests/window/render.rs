//! The Render panel as he sees it and works in it: hold the pictures up against `target/window/nodes.png`, it is the same
//! canvas.

use crate::bench::Bench;
use app_commands::assets::library::{Source, pack};
use app_commands::keys::Panel;
use app_commands::{App, ExportProgress};
use app_project::graph::{FilmId, kind};
use app_project::{Address, CompId, ItemId, Thing, Value};
use app_time::Frame;
use egui::{Key, Modifiers, Rect, pos2};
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

/// The films there will be, from the top.
fn films(bench: &mut Bench) -> Vec<FilmId> {
    bench.window().desk.app.planned().iter().map(|p| p.film.clone()).collect()
}

/// The first node of this kind.
fn node(bench: &mut Bench, kind: &str) -> ItemId {
    let app = &bench.window().desk.app;
    let graph = app.shown_in(Panel::Render).and_then(|s| app.store.project().graph(s.graph)).unwrap();
    graph.nodes().iter().find(|n| n.kind.as_str() == kind).unwrap().id
}

fn set(bench: &mut Bench, kind: &str, key: &str, value: Value) {
    let at = Address::new(Thing::Item(node(bench, kind)), key);
    let app = &mut bench.window().desk.app;
    app.store.edit("set", app.place(), |e| e.change_value(&at, Frame(0), &value, false)).unwrap();
}

fn progress(bench: &mut Bench, film: &FilmId) -> ExportProgress {
    bench.window().desk.app.films.of(film).map(|f| f.progress.clone()).unwrap_or_default()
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
    let film = films(&mut bench).remove(0);
    let encode = node(&mut bench, kind::ENCODE);
    bench.window().desk.app.pick_nodes([encode]);
    bench.window().desk.run("nodes.frame_selected");
    let room = panel(&mut bench);
    bench.point(room.center().x, room.center().y);
    bench.wheel(4.0, egui::Modifiers::NONE);
    bench.picture("render_near");
    go_there(&mut bench);
    set(&mut bench, kind::ENCODE, "film_kind", Value::choice("prores_4444"));
    set(&mut bench, kind::ENCODE, "film_rate", Value::choice("50"));
    let comps = node(&mut bench, kind::COMP);
    bench.window().desk.app.pick_nodes([comps]);
    // Not on the pointer, so it goes after what is picked.
    bench.window().desk.app.session.nodes.pointer = None;
    bench.window().desk.run("nodes.add_resize");
    set(&mut bench, kind::RESIZE, "canvas_size", Value::Pair([160.0, 160.0]));
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_own_size");
    press_export_all(&mut bench);
    bench.until("the film is made", |b| matches!(progress(b, &film), ExportProgress::Done(_)));
    bench.picture("render_done");
    let ExportProgress::Done(path) = progress(&mut bench, &film) else { panic!("not done") };
    assert!(path.starts_with(&folder));
    let picture = app_media::look_into(&path).unwrap().picture.unwrap();
    let frames = 12.0 * 50.0 / bench.window().desk.app.comp().unwrap().fps.per_second();
    assert_eq!((picture.stored_size, picture.frames), ([160, 160], frames.ceil() as i64));
    // Once more: the first film stays.
    let before = std::fs::read(&path).unwrap();
    press_export_all(&mut bench);
    bench.until("it is made again", |b| matches!(progress(b, &film), ExportProgress::Done(_)));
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
    let films = films(&mut bench);
    press_export_all(&mut bench);
    bench.until("the first has begun", |b| matches!(progress(b, &films[0]), ExportProgress::Working { done: 1.., .. }));
    assert_eq!(progress(&mut bench, &films[1]), ExportProgress::Waiting);
    go_there(&mut bench);
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_line");
    // The first one is stopped: nothing is left of it, and the next one begins.
    bench.window().desk.app.stop_film(0);
    bench.until("the second is made", |b| matches!(progress(b, &films[1]), ExportProgress::Done(_)));
    assert_eq!(progress(&mut bench, &films[0]), ExportProgress::None);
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
    assert_eq!(
        graph.nodes().iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(),
        [kind::COMP, kind::ENCODE, kind::FILE]
    );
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
    let film = films(&mut bench).remove(0);
    bench.window().desk.app.start_films(std::slice::from_ref(&film));
    let trouble = |app: &App| app.film_trouble(&app.planned()[0]);
    bench.until("it has failed", |bench| trouble(&bench.window().desk.app).is_some());
    bench.picture("render_failed");
    let app = &bench.window().desk.app;
    assert!(app.notices.iter().any(|n| Some(n.text()) == trouble(app)) || !app.is_making_films());
}

/// Adds a node after the picked one.
fn add_after(bench: &mut Bench, before: &str, command: &str) {
    let before = node(bench, before);
    let app = &mut bench.window().desk.app;
    app.pick_nodes([before]);
    app.session.nodes.pointer = None;
    bench.window().desk.run(command);
    bench.settle();
}

/// A whole workflow: cropped, packed small, named, and in folders by the date.
fn workflow(bench: &mut Bench) {
    go_there(bench);
    add_after(bench, kind::COMP, "nodes.add_crop_frame");
    set(bench, kind::ENCODE, "film_kind", Value::choice("h264"));
    add_after(bench, kind::ENCODE, "nodes.add_film_name");
    let (name, output) = (node(bench, kind::NAME), node(bench, kind::FILE));
    let app = &mut bench.window().desk.app;
    // A name of his own, so that no name the app gives is in a file name here.
    let comp = Thing::Comp(app.session.comp.unwrap());
    app.store.edit("name", app.place(), |e| e.rename(comp, "Opening")).unwrap();
    app.add_menu_lines(&[name]).unwrap();
    app.add_menu_lines(&[output]).unwrap();
    let lines: Vec<Address> = [name, output]
        .map(|n| {
            app.open_graph().unwrap().list(n).last().map(|l| Address::new(Thing::Item(n), l.key.as_str())).unwrap()
        })
        .to_vec();
    for (at, rule) in lines.iter().zip(["text", "date"]) {
        app.set_value(at, |_| Value::choice(rule)).unwrap();
    }
    let words = Address::new(Thing::Item(name), &format!("{}.words", lines[0].param.as_str()));
    app.set_value(&words, |_| Value::Text("_reels".into())).unwrap();
    app.pick_nodes([]);
    bench.settle();
}

#[test]
fn a_workflow_becomes_a_group_that_is_linked_and_told_when_the_library_has_a_newer_one() {
    let folder = folder("render_workflow");
    let mut bench = bench(&folder, 12);
    workflow(&mut bench);
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_workflow");
    let shown = bench.window().desk.app.planned()[0].shown.to_string_lossy().into_owned();
    assert!(shown.ends_with("Opening_reels.mp4") && shown.starts_with("20"), "{shown}");

    let all = [kind::CROP, kind::ENCODE, kind::NAME, kind::FILE].map(|k| node(&mut bench, k));
    bench.window().desk.app.pick_nodes(all);
    bench.window().desk.run("nodes.group");
    bench.settle();
    bench.window().desk.app.enter_panel(Some(Panel::Render));
    bench.window().desk.run("asset.save");
    bench.settle();
    bench.picture("render_save_asset");
    bench.key(Modifiers::NONE, Key::Enter);
    let app = &mut bench.window().desk.app;
    let (number, kept) = app.library.iter().next().map(|(n, k)| (n.clone(), k.clone())).unwrap();
    let graph = app.store.project().graph_of(app.picked_nodes()[0]).unwrap();
    app.store.edit("link", app.place(), |e| e.link_asset(Thing::Graph(graph), true)).unwrap();
    bench.settle();
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_linked");
    assert!(!bench.window().desk.app.has_newer(Thing::Graph(graph)));

    // The library gets another version, from another project.
    let newer = pack(&kept.project, &Source::Thing(kept.thing), (&number, &"newer".into()), None, None).unwrap();
    bench.window().desk.app.library.put(number, newer);
    bench.settle();
    bench.picture("render_newer");
    // The sign at the end of its head.
    bench.press(1028.0, 741.0);
    bench.settle();
    assert!(!bench.window().desk.app.has_newer(Thing::Graph(graph)), "one press takes them all in");
    bench.window().desk.run("nodes.enter");
    bench.settle();
    bench.window().desk.run("nodes.frame_all");
    bench.picture("render_linked_inside");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_frame_of_a_crop_is_moved_in_the_viewer_for_that_comp_alone() {
    let folder = folder("render_crop");
    let mut bench = bench(&folder, 12);
    workflow(&mut bench);
    let crop = node(&mut bench, kind::CROP);
    bench.window().desk.app.pick_nodes([crop]);
    bench.settle();
    let corner = |b: &mut Bench| b.window().desk.app.crop_seen().map(|c| (c.frame[0].round(), c.is_own)).unwrap();
    let begins = corner(&mut bench);
    assert!(!begins.1);
    let panels = bench.window().shell.panels();
    let room = panels.into_iter().find(|(p, _)| *p == Panel::Viewer).map(|(_, r)| r).unwrap();
    let at = room.center() + egui::vec2(0.0, 20.0);
    bench.carry([at.x, at.y], [at.x + 40.0, at.y]);
    bench.picture("render_crop_moving");
    bench.let_go([at.x + 40.0, at.y]);
    let moved = corner(&mut bench);
    assert!(moved.0 > begins.0 && moved.1, "{moved:?}");
    bench.press_right(at.x + 40.0, at.y);
    bench.settle();
    bench.picture("render_crop_menu");
    bench.choose("command.render.share_frame");
    bench.settle();
    assert_eq!(corner(&mut bench), begins);
    bench.window().desk.run("edit.undo");
    assert_eq!(corner(&mut bench), moved);
    // A click without a drag is for what lies under.
    bench.press(at.x + 40.0, at.y);
    bench.settle();
    assert!(bench.window().desk.app.crop_seen().is_none());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn rules_are_moved_and_the_main_folder_is_chosen_in_the_apps_own_window() {
    let folder = folder("render_folder").canonicalize().unwrap();
    std::fs::create_dir_all(folder.join("Reels")).unwrap();
    let mut bench = bench(&folder, 12);
    workflow(&mut bench);
    let name = node(&mut bench, kind::NAME);
    bench.window().desk.app.pick_nodes([name]);
    bench.window().desk.run("nodes.frame_selected");
    bench.settle();
    let shown = |b: &mut Bench| b.window().desk.app.planned()[0].path.clone();
    assert!(shown(&mut bench).ends_with("Opening_reels.mp4"));
    let rules = |b: &mut Bench| {
        let app = &b.window().desk.app;
        app.open_graph().unwrap().list(name).iter().map(|l| l.key.clone()).collect::<Vec<_>>()
    };
    let before = rules(&mut bench);
    bench.picture("render_rules");
    // The arrow up of the second line. It is above the finished name, which ends where the lines do.
    let made = bench.find("Opening_reels").unwrap();
    bench.press(made.x - 4.0, made.y - 69.0);
    bench.settle();
    let after = rules(&mut bench);
    assert_eq!((after.len(), after[0].clone()), (2, before[1].clone()), "it moved up, and none is gone");
    assert!(shown(&mut bench).ends_with("_reelsOpening.mp4"));

    let output = node(&mut bench, kind::FILE);
    bench.window().desk.app.pick_nodes([output]);
    bench.window().desk.app.browse.kept.last = vec![folder.clone()];
    bench.window().desk.run("render.choose_place");
    bench.until("the window is open", |b| b.window().desk.app.browse.open.is_some());
    bench.until("the folder is read", |b| b.window().desk.app.browse.reader.state != app_browse::State::Reading);
    bench.settle();
    let reels = bench.find("Reels").unwrap();
    bench.press(reels.x, reels.y);
    bench.picture("render_choose_folder");
    let choose = bench.find(app_labels::get("browse_do.folder").map(|l| l.text.as_str()).unwrap()).unwrap();
    bench.press(choose.x, choose.y);
    bench.until("it is chosen", |b| b.window().desk.app.browse.open.is_none());
    bench.settle();
    assert!(shown(&mut bench).starts_with(folder.join("Reels")), "{:?}", shown(&mut bench));
    std::fs::remove_dir_all(&folder).unwrap();
}
