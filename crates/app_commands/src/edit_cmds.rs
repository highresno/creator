//! Undo, redo and what is picked.

use crate::needs::Reason;
use crate::{ActsOn, App, Command, Need};
use app_project::Place;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("edit.undo", Need::Undo, ActsOn::NotLayers, |app| {
            let place = app.store.undo();
            show(app, place);
            Ok(())
        }),
        Command::new("edit.redo", Need::Redo, ActsOn::NotLayers, |app| {
            let place = app.store.redo();
            show(app, place);
            Ok(())
        }),
        Command::new("edit.deselect", Need::Check(something_picked), ActsOn::NotLayers, |app| {
            app.pick([]);
            Ok(())
        }),
        Command::new("layer.select_all", Need::Check(something_unpicked), ActsOn::NotLayers, |app| {
            let all: Vec<_> = app.comp().into_iter().flat_map(|c| c.layers.keys().copied()).collect();
            app.pick(all);
            Ok(())
        }),
    ]
}

/// What changed is always on screen: undo opens the comp it happened in.
fn show(app: &mut App, place: Option<Place>) {
    let there = |comp: &app_project::CompId| app.store.project().comp(*comp).is_some();
    let comp = place.and_then(|p| p.comp).filter(there);
    if comp.is_some() && comp != app.session.comp {
        app.session.comp = comp;
        app.pick([]);
    }
    // The open comp itself may be what was taken back.
    app.session.comp = app.comp().map(|c| c.id);
}

fn something_picked(app: &App) -> Result<(), Reason> {
    if app.session.picked.is_empty() { Err(Reason("nothing_selected")) } else { Ok(()) }
}

fn something_unpicked(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    let all = app.comp().is_some_and(|c| c.layers.keys().all(|l| app.session.picked.contains(l)));
    if all { Err(Reason("already_selected")) } else { Ok(()) }
}
