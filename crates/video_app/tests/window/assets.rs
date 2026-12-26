//! His library as he sees it: the panel, what he keeps, where it lands, and newer versions.

use crate::bench::{Bench, Seen};
use app_commands::App;
use app_commands::assets::SaveAs;
use app_commands::keys::Panel;
use app_labels::{filled, text};
use app_project::{Address, LayerKind, Thing};
use egui::{Key, Modifiers, Pos2, Rect, pos2};
use std::sync::Arc;

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn run(bench: &mut Bench, commands: &[&str]) {
    for command in commands {
        bench.window().desk.run(command);
        bench.settle();
    }
}

fn room(bench: &mut Bench, panel: Panel) -> Rect {
    bench.window().shell.panels().into_iter().find(|(p, _)| *p == panel).map(|(_, r)| r).unwrap()
}

fn keep(bench: &mut Bench, panel: Panel, name: &str) -> Arc<str> {
    let app = app(bench);
    app.enter_panel(Some(panel));
    let sources = app.to_save().unwrap();
    app.save_assets(&sources, &SaveAs { name: Some(name.to_owned()), ..SaveAs::default() }).unwrap();
    app.library.iter().find(|(_, k)| k.name() == name).map(|(n, _)| Arc::clone(n)).unwrap()
}

/// A comp of three solids, an effect with a blur, and the blur as a group, all kept, in a project with one solid.
fn with_library() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"]);
    keep(&mut bench, Panel::Timeline, "Titles");
    run(&mut bench, &["layer.delete", "layer.new_solid", "nodes.open_panel"]);
    app(&mut bench).enter_panel(Some(Panel::Nodes));
    run(&mut bench, &["nodes.new_graph"]);
    let start = app(&mut bench).open_graph().unwrap().nodes().iter().next().unwrap().id;
    app(&mut bench).pick_nodes([start]);
    run(&mut bench, &["nodes.add_gaussian_blur"]);
    let blur = Address::new(Thing::Item(app(&mut bench).picked_nodes()[0].id), "radius");
    app(&mut bench).set_value(&blur, |v| v.map(|_, _| 60.0)).unwrap();
    keep(&mut bench, Panel::Nodes, "Soft");
    app(&mut bench).enter_panel(Some(Panel::Nodes));
    run(&mut bench, &["nodes.group"]);
    keep(&mut bench, Panel::Nodes, "Soft group");
    app(&mut bench).pick([]);
    run(&mut bench, &["asset.open_panel"]);
    app(&mut bench).enter_panel(Some(Panel::Assets));
    bench
}

fn picture(bench: &mut Bench, name: &str) -> Seen {
    // They are made one at a time.
    for _ in 0..8 {
        bench.settle();
    }
    bench.picture(name)
}

/// The picture of the one with this name in the panel.
fn tile(bench: &mut Bench, name: &str) -> Pos2 {
    let room = room(bench, Panel::Assets);
    let all = bench.find_all_left_of(name, f32::MAX);
    let at = all.into_iter().find(|p| room.contains(*p)).unwrap_or_else(|| panic!("{name} is not in the panel"));
    pos2(at.x, at.y - 40.0)
}

#[test]
fn the_panel_shows_what_he_has_and_finds_it() {
    let mut bench = with_library();
    let seen = picture(&mut bench, "assets");
    let at = tile(&mut bench, "Soft");
    let around = |x: f32| seen.at((at.x + x) as u32, at.y as u32);
    assert_ne!(around(-40.0), around(40.0), "an effect is shown on a picture");
    bench.press(at.x, at.y);
    assert_eq!(app(&mut bench).picked_assets().len(), 1);
    picture(&mut bench, "assets_picked");
    bench.press_right(at.x, at.y);
    bench.picture("assets_menu");
    bench.choose("in_menu.asset.edit");
    bench.settle();
    picture(&mut bench, "assets_edit");
    app(&mut bench).session.assets.words = "titl".to_owned();
    bench.settle();
    assert_eq!(app(&mut bench).shown_assets().len(), 1);
    bench.picture("assets_found");
}

#[test]
fn three_at_a_time_go_in_a_folder_and_out_again() {
    let mut bench = with_library();
    let folder = app(&mut bench).new_asset_folder(None);
    app(&mut bench).rename_asset_folder(&folder, "Mine");
    app(&mut bench).session.assets.view.place = app_commands::assets::AssetPlace::All;
    bench.settle();
    let first = tile(&mut bench, "Titles");
    bench.press(first.x, first.y);
    bench.held(Modifiers::CTRL);
    for name in ["Soft", "Soft group"] {
        let at = tile(&mut bench, name);
        bench.press(at.x, at.y);
    }
    bench.held(Modifiers::NONE);
    assert_eq!(app(&mut bench).picked_assets().len(), 3);
    let room = room(&mut bench, Panel::Assets);
    let to = bench.find_all_left_of("Mine", f32::MAX).into_iter().find(|p| room.contains(*p)).unwrap();
    bench.carry([first.x, first.y], [to.x, to.y]);
    bench.picture("assets_into_folder");
    bench.let_go([to.x, to.y]);
    bench.settle();
    let library = &app(&mut bench).library;
    assert!(library.iter().all(|(_, k)| k.about.folder.as_ref() == Some(&folder)));
}

#[test]
fn picked_layers_are_kept_with_a_name_and_the_window_goes_away() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"]);
    app(&mut bench).enter_panel(Some(Panel::Timeline));
    run(&mut bench, &["asset.save"]);
    bench.picture("asset_save");
    bench.write("Lower third");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    let kept = app(&mut bench).library.iter().next().map(|(_, k)| k.clone()).unwrap();
    assert_eq!((kept.name().as_str(), kept.comp().unwrap().layers().count()), ("Lower third", 3));
    bench.picture("asset_saved");
    // The same name again: a new one, or the next version of that.
    app(&mut bench).enter_panel(Some(Panel::Timeline));
    run(&mut bench, &["layer.new_solid", "asset.save"]);
    bench.write("Lower third");
    bench.picture("asset_save_again");
    let at = bench.find(text("assets.update")).unwrap();
    bench.press(at.x, at.y);
    let kept = app(&mut bench).library.iter().next().map(|(_, k)| k.clone()).unwrap();
    assert_eq!((app(&mut bench).library.iter().count(), kept.about.versions.len()), (1, 2));
}

#[test]
fn it_is_dragged_in_linked_or_his_own_and_updated_when_he_says_so() {
    let mut bench = with_library();
    let to = room(&mut bench, Panel::Viewer).center();
    app(&mut bench).session.assets.view.linked = true;
    let from = tile(&mut bench, "Titles");
    bench.carry([from.x, from.y], [to.x, to.y]);
    bench.picture("asset_over_viewer");
    bench.let_go([to.x, to.y]);
    bench.settle();
    let layer = app(&mut bench).selected()[0].clone();
    let LayerKind::Comp { comp } = layer.kind else { panic!("a comp becomes a layer") };
    assert!(app(&mut bench).is_locked_comp(comp));

    // On the layer under the pointer.
    let from = tile(&mut bench, "Soft");
    bench.carry([from.x, from.y], [to.x, to.y]);
    bench.picture("asset_over_layer");
    bench.let_go([to.x, to.y]);
    bench.settle();
    let layer = app(&mut bench).comp().unwrap().layer(layer.id).unwrap().clone();
    assert_eq!(layer.items.all().count(), 1, "the effect is on it");

    // The library gets another version of the comp.
    let number =
        app(&mut bench).library.iter().find(|(_, k)| k.name() == "Titles").map(|(n, _)| Arc::clone(n)).unwrap();
    let mut newer = App::default();
    newer.library = app(&mut bench).library.clone();
    newer.edit_asset(&number).unwrap();
    let registry = app_commands::Registry::default();
    registry.run("layer.new_solid", &mut newer).unwrap();
    let own = Thing::Comp(newer.session.comp.unwrap());
    let sources = [app_commands::assets::library::Source::Thing(own)];
    newer.save_assets(&sources, &SaveAs { over: true, ..SaveAs::default() }).unwrap();
    app(&mut bench).library = newer.library.clone();
    app(&mut bench).pick([layer.id]);
    bench.settle();
    picture(&mut bench, "asset_newer");
    let count = |bench: &mut Bench| {
        let inner = app(bench).store.project().layer(layer.id).unwrap().shown_comp().unwrap();
        app(bench).store.project().comp(inner).unwrap().layers().count()
    };
    assert_eq!(count(&mut bench), 3, "never by itself");
    let at = bench.find(&filled("assets.update_in_project", "1")).unwrap();
    bench.press(at.x, at.y);
    assert_eq!(count(&mut bench), 4);
    run(&mut bench, &["edit.undo"]);
    assert_eq!(count(&mut bench), 3, "one step");
}

#[test]
fn his_own_copy_in_nodes_can_be_changed_and_search_finds_assets() {
    let mut bench = with_library();
    app(&mut bench).session.assets.view.linked = false;
    let layer = app(&mut bench).comp().unwrap().layers().next().unwrap().id;
    app(&mut bench).pick([layer]);
    let to = room(&mut bench, Panel::Assets).center();
    let before = app(&mut bench).open_graph().unwrap().nodes().len();
    let from = tile(&mut bench, "Soft group");
    // Nodes lies behind: it comes forward when he rests on its tab.
    let tab = bench.find(text("editor.nodes")).unwrap();
    bench.carry([from.x, from.y], [tab.x, tab.y]);
    std::thread::sleep(std::time::Duration::from_millis(400));
    bench.settle();
    assert!(bench.window().shell.panels().iter().any(|(p, _)| *p == Panel::Nodes));
    bench.point(to.x, to.y + 60.0);
    bench.picture("asset_over_nodes");
    bench.let_go([to.x, to.y + 60.0]);
    bench.settle();
    assert_eq!(app(&mut bench).open_graph().unwrap().nodes().len(), before + 1);
    let node = app(&mut bench).picked_nodes()[0].id;
    let app_now = app(&mut bench);
    let node = app_now.picked_nodes().into_iter().find(|n| n.id == node).unwrap();
    let group = app_now.store.project().graph_of(node).unwrap();
    assert!(!app(&mut bench).is_locked_graph(group));
    bench.picture("asset_in_nodes");
    let over = room(&mut bench, Panel::Viewer).center();
    bench.point(over.x, over.y);
    run(&mut bench, &["app.search"]);
    bench.write("titles");
    bench.picture("asset_search");
    bench.key(Modifiers::NONE, Key::Enter);
    let layer = app(&mut bench).selected()[0].clone();
    assert!(layer.shown_comp().is_some(), "the comp is put in from search");
}

#[test]
fn the_folder_of_the_library_stands_in_settings() {
    let mut bench = Bench::with(&["comp.new"]);
    app(&mut bench).library_folder = Some("C:\\Users\\magnus\\Documents\\Create Assets".into());
    run(&mut bench, &["app.settings"]);
    let files = bench.find_all_left_of(text("settings_page.files"), 600.0).last().copied().unwrap();
    bench.press(files.x, files.y);
    bench.picture("settings_library");
    let at = bench.find(text("settings.choose")).unwrap();
    bench.press(at.x, at.y);
    bench.settle();
    bench.picture("settings_library_choose");
}
