//! His library: what he keeps, how it comes into another project, and what happens when he keeps it again.

#![cfg(test)]

use app_commands::assets::{AssetKind, AssetPlace, SaveAs};
use app_commands::keys::Panel;
use app_commands::{App, Registry};
use app_project::{Address, LayerKind, Thing, Value};
use app_time::Frame;
use std::sync::Arc;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn grey(app: &App, id: &str) -> Option<&'static str> {
    Registry::default().why_not(id, app).map(|r| r.0)
}

fn start(commands: &[&str]) -> App {
    let mut app = App::default();
    commands.iter().for_each(|c| run(&mut app, c));
    app
}

fn keep(app: &mut App, name: &str) -> Arc<str> {
    let sources = app.to_save().unwrap();
    app.save_assets(&sources, &SaveAs { name: Some(name.to_owned()), ..SaveAs::default() }).unwrap();
    app.library.iter().find(|(_, k)| k.name() == name).map(|(n, _)| Arc::clone(n)).unwrap()
}

/// A project with a comp of three layers, and the same three kept as "Titles".
fn with_titles() -> (App, Arc<str>) {
    let mut app = start(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"]);
    app.enter_panel(Some(Panel::Timeline));
    let before = Arc::clone(app.store.project());
    let number = keep(&mut app, "Titles");
    assert!(app.store.project().same_content(&before), "the layers stay as they are");
    (app, number)
}

fn there(library: &App) -> App {
    let mut app = start(&["comp.new"]);
    app.library = library.library.clone();
    app.enter_panel(Some(Panel::Timeline));
    app
}

#[test]
fn picked_layers_become_a_comp_in_the_library_and_a_layer_in_another_project() {
    let (app, number) = with_titles();
    let kept = app.library.get(&number).unwrap();
    assert_eq!(kept.kind(), AssetKind::Comp);
    let Thing::Comp(comp) = kept.thing else { panic!() };
    assert_eq!(kept.project.comp(comp).unwrap().layers().count(), 3);

    let mut other = there(&app);
    other.insert_assets(&[Arc::clone(&number)]).unwrap();
    let layer = other.selected()[0].clone();
    let inner = layer.shown_comp().unwrap();
    assert!(other.is_locked_comp(inner));
    assert_eq!(other.session.assets.view.recent, [number]);
    // Inside it nothing can be changed.
    other.open_comp(inner);
    run(&mut other, "layer.select_all");
    assert_eq!(other.selected().len(), 3);
    assert!(other.targets().is_empty());
    assert_eq!(grey(&other, "layer.delete"), Some("locked"));
    run(&mut other, "edit.undo");
    assert_eq!(other.store.project().comps().count(), 1, "one step");
}

#[test]
fn what_he_makes_his_own_is_only_his() {
    let (app, number) = with_titles();
    let mut other = there(&app);
    for _ in 0..3 {
        other.insert_assets(&[Arc::clone(&number)]).unwrap();
    }
    assert_eq!(other.store.project().comps().count(), 2, "it is there once");
    let layers: Vec<_> = other.comp().unwrap().layers().map(|l| l.id).collect();
    other.pick([layers[0], layers[1]]);
    run(&mut other, "asset.make_own");
    let shown = |app: &App| {
        layers.iter().map(|l| app.store.project().layer(*l).unwrap().shown_comp().unwrap()).collect::<Vec<_>>()
    };
    let now = shown(&other);
    assert!(now[0] == now[1] && now[1] != now[2]);
    assert!(!other.is_locked_comp(now[0]) && other.is_locked_comp(now[2]));
    other.pick([layers[2]]);
    run(&mut other, "asset.make_own");
    assert_eq!(shown(&other), now, "nobody else shows it, so it stays where it is");
    assert_eq!(grey(&other, "asset.make_own"), Some("not_from_library"));
}

#[test]
fn a_new_version_comes_only_when_he_asks_and_editing_the_asset_makes_one() {
    let (app, number) = with_titles();
    let mut other = there(&app);
    other.insert_assets(&[Arc::clone(&number)]).unwrap();
    let (outer, layer) = (other.session.comp.unwrap(), other.selected()[0].id);
    assert_eq!(grey(&other, "asset.update"), Some("is_newest"));
    run(&mut other, "asset.edit");
    let own = other.session.comp.unwrap();
    assert!(own != outer && !other.is_locked_comp(own));
    run(&mut other, "layer.select_all");
    run(&mut other, "layer.delete");
    let sources = other.to_save().unwrap();
    let over = other.asset_before(&sources[0], "whatever").cloned();
    assert_eq!(over, Some(Arc::clone(&number)));
    other.save_assets(&sources, &SaveAs { over: true, ..SaveAs::default() }).unwrap();
    assert_eq!(other.library.get(&number).unwrap().about.versions.len(), 2);
    other.save_assets(&sources, &SaveAs { over: true, ..SaveAs::default() }).unwrap();
    assert_eq!(other.library.get(&number).unwrap().about.versions.len(), 2, "nothing was new");

    other.open_comp(outer);
    other.pick([layer]);
    let count = |app: &App| {
        let comp = app.store.project().layer(layer).unwrap().shown_comp().unwrap();
        app.store.project().comp(comp).unwrap().layers().count()
    };
    assert_eq!((count(&other), other.outdated().len()), (3, 1));
    run(&mut other, "asset.update");
    assert_eq!((count(&other), other.outdated().len()), (0, 0));
    run(&mut other, "edit.undo");
    assert_eq!(count(&other), 3);
}

#[test]
fn an_effect_goes_on_all_picked_layers_as_he_has_the_switch() {
    let mut app = start(&["layer.new_solid", "nodes.new_graph"]);
    app.enter_panel(Some(Panel::Nodes));
    let number = keep(&mut app, "Glow");
    for linked in [true, false] {
        let mut other = start(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.new_solid"]);
        other.library = app.library.clone();
        other.session.assets.view.linked = linked;
        let layers: Vec<_> = other.comp().unwrap().layers().map(|l| l.id).collect();
        other.pick(layers[..3].iter().copied());
        other.effect_assets_on(Some(layers[3]), &[Arc::clone(&number)]).unwrap();
        let has = |app: &App, n: usize| {
            app.store.project().layer(layers[n]).unwrap().items.of(app_project::Family::Effect).len()
        };
        assert_eq!([0, 1, 2, 3].map(|n| has(&other, n)), [0, 0, 0, 1], "it is not among the picked");
        other.pick(layers[..3].iter().copied());
        other.effect_assets_on(Some(layers[0]), &[Arc::clone(&number)]).unwrap();
        assert_eq!([0, 1, 2, 3].map(|n| has(&other, n)), [1, 1, 1, 1]);
        let graphs: Vec<_> = other.store.project().assets().collect();
        assert_eq!(graphs.len(), if linked { 1 } else { 2 });
        assert!(graphs.iter().all(|(_, link)| link.linked == linked));
    }
}

#[test]
fn folders_favorites_and_what_he_deletes() {
    let (mut app, number) = with_titles();
    let outer = app.new_asset_folder(None);
    let inner = app.new_asset_folder(Some(Arc::clone(&outer)));
    assert_eq!(app.library.folder(&inner).unwrap().name, format!("{} 2", app_labels::text("name.folder")));
    app.move_assets(&[Arc::clone(&number)], Some(&inner));
    assert_eq!(app.assets_in(&AssetPlace::Folder(Arc::clone(&outer))), [Arc::clone(&number)], "also what lies deeper");
    app.remove_asset_folder(&inner);
    assert_eq!(app.library.get(&number).unwrap().about.folder, Some(outer));
    app.session.assets.words = "tit".to_owned();
    app.session.assets.picked = [Arc::clone(&number)].into();
    app.session.assets.view.place = AssetPlace::All;
    app.enter_panel(Some(Panel::Assets));
    run(&mut app, "asset.favorite");
    assert_eq!(app.assets_in(&AssetPlace::Favorites).len(), 1);
    app.rename_asset(&number, "Names").unwrap();
    assert!(app.picked_assets().is_empty(), "the search hides it");
    app.session.assets.words.clear();
    run(&mut app, "asset.delete");
    assert!(app.library.is_empty());
    run(&mut app, "asset.restore");
    let kept = app.library.get(&number).unwrap();
    assert!(kept.about.favorite && kept.name() == "Names");
}

#[test]
fn a_value_that_follows_something_outside_is_kept_as_it_moved() {
    let mut app = start(&["layer.new_solid", "layer.new_solid"]);
    app.enter_panel(Some(Panel::Timeline));
    let layers: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
    let (from, to) = (Address::layer(layers[0], "rotation"), Address::layer(layers[1], "rotation"));
    app.store
        .edit("setup", app.place(), |e| {
            e.set_key(&from, Frame(0), &Value::Number(0.0))?;
            e.set_key(&from, Frame(20), &Value::Number(40.0))
        })
        .unwrap();
    app.pick([layers[1]]);
    app.session.copied = Some(app_commands::Copied { value: Value::Number(0.0), from: from.clone(), component: None });
    app.session.pointed.value = Some(to);
    run(&mut app, "value.paste_driver");
    let number = keep(&mut app, "Turning");
    let kept = app.library.get(&number).unwrap();
    let Thing::Comp(comp) = kept.thing else { panic!() };
    let inner = kept.project.comp(comp).unwrap().layers().next().unwrap();
    assert!(matches!(inner.kind, LayerKind::Solid));
    let value = |frame| kept.project.value(&Address::layer(inner.id, "rotation"), Frame(frame));
    assert_eq!([value(0), value(20)], [Some(Value::Number(0.0)), Some(Value::Number(40.0))]);
}
