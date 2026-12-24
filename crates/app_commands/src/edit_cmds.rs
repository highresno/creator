//! Undo, redo and what is picked.

use crate::keys::Panel;
use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need};
use app_project::{Place, Store};
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("edit.undo", Need::Undo, ActsOn::NotLayers, |app| {
            step(app, app_project::Store::undo);
            Ok(())
        }),
        Command::new("edit.redo", Need::Redo, ActsOn::NotLayers, |app| {
            step(app, app_project::Store::redo);
            Ok(())
        }),
        Command::new("edit.deselect", Need::Check(something_picked), ActsOn::NotLayers, |app| {
            if app.panel != Some(Panel::Media) {
                app.pick([]);
            } else if app.is_search_new() {
                app.clear_media_search();
            } else {
                app.session.media.pick([]);
            }
            Ok(())
        }),
        Command::new("layer.select_all", Need::Check(something_unpicked), ActsOn::NotLayers, |app| {
            let all: Vec<_> = app.comp().into_iter().flat_map(|c| c.layers().map(|l| l.id)).collect();
            app.pick(all);
            Ok(())
        }),
    ]
}

/// What changed is always on screen: undo opens the comp it happened in, and the graph if that is what changed.
fn step(app: &mut App, go: fn(&mut Store) -> Option<Place>) {
    let before = Arc::clone(app.store.project());
    let place = go(&mut app.store);
    show(app, place);
    let graph = place.and_then(|p| p.graph);
    if let Some(graph) = graph.filter(|g| app.store.project().graph(*g) != before.graph(*g)) {
        app.reveal_graph(graph);
    }
}

fn show(app: &mut App, place: Option<Place>) {
    let there = |comp: &app_project::CompId| app.store.project().comp(*comp).is_some();
    let comp = place.and_then(|p| p.comp).filter(there);
    if let Some(comp) = comp {
        app.open_comp(comp);
    }
    // The open comp itself may be what was taken back.
    if app.comp().is_none() {
        app.session.comp = None;
        if let Some(other) = app.open_comps().last() {
            app.open_comp(*other);
        }
    }
}

fn something_picked(app: &App) -> Result<(), Reason> {
    if app.panel == Some(Panel::Media) {
        return when(app.is_search_new() || !app.picked_media().is_empty(), "nothing_selected");
    }
    let nothing = app.session.picked.is_empty() && app.session.view.picked_guide.is_none();
    if nothing { Err(Reason("nothing_selected")) } else { Ok(()) }
}

fn something_unpicked(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    let all = app.comp().is_some_and(|c| c.layers().all(|l| app.session.picked.contains(&l.id)));
    if all { Err(Reason("already_selected")) } else { Ok(()) }
}
