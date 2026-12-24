//! New comps, layers and effects.

use crate::{ActsOn, App, Command, Need};
use app_project::{Edit, EditError, Family, LayerId, LayerKind, Name, Thing, schema};
use app_time::{Fps, Frame};

/// What the prototype starts with.
const NEW_COMP_SIZE: [u32; 2] = [3840, 2160];

pub fn commands() -> Vec<Command> {
    let mut out = vec![Command::new("comp.new", Need::Always, ActsOn::NotLayers, new_comp)];
    for (id, kind) in [
        ("layer.new_solid", LayerKind::Solid),
        ("layer.new_empty", LayerKind::Empty),
        ("layer.new_adjustment", LayerKind::Adjustment),
        ("layer.new_vector", LayerKind::Vector),
    ] {
        out.push(Command::new(id, Need::Always, ActsOn::NotLayers, move |app| new_layer(app, &kind, |_, _| Ok(()))));
    }
    for effect in schema::items(Family::Effect) {
        let id = format!("{}.{}", Family::Effect.code(), effect.key);
        out.push(Command::new(id, Need::Targets, ActsOn::AllSelected, |app| add_effect(app, effect.key)));
    }
    out
}

fn new_comp(app: &mut App) -> Result<(), EditError> {
    let comp = app.store.edit("comp.new", app.place(), |e| {
        let name = Name::next("comp", e.project().comps().map(|c| &c.name));
        Ok(e.add_comp(name, NEW_COMP_SIZE, Fps::FPS_25, Frame(250)))
    })?;
    app.session.comp = Some(comp);
    app.session.frame = Frame(0);
    app.pick([]);
    Ok(())
}

/// Right above the active layer, else on top, as long as the comp. No comp yet: one is made, in the same step. `then`
/// gives it what its kind starts with.
pub(crate) fn new_layer(
    app: &mut App,
    kind: &LayerKind,
    then: impl FnOnce(&mut Edit<'_>, LayerId) -> Result<(), EditError>,
) -> Result<(), EditError> {
    let (open, active) = (app.comp().map(|c| c.id), app.session.active);
    let (comp, layer) = app.store.edit("layer.new", app.place(), |e| {
        let comp = match open {
            Some(comp) => comp,
            None => {
                let name = Name::next("comp", e.project().comps().map(|c| &c.name));
                e.add_comp(name, NEW_COMP_SIZE, Fps::FPS_25, Frame(250))
            }
        };
        let home = e.project().comp(comp).cloned().ok_or(EditError::Missing("the comp"))?;
        let below = active.and_then(|a| home.layer(a)).map(|l| l.track);
        let track = match home.tracks.first() {
            Some(first) if home.layers().next().is_none() && !first.locked => first.id,
            _ => e.add_track(comp, below)?,
        };
        let name = Name::next(kind.code(), home.layers().map(|l| &l.name));
        let layer = e.add_layer(comp, track, home.range, kind.clone(), name)?;
        then(e, layer)?;
        Ok((comp, layer))
    })?;
    app.session.comp = Some(comp);
    app.pick([layer]);
    Ok(())
}

fn add_effect(app: &mut App, kind: &str) -> Result<(), EditError> {
    let targets = app.targets();
    let new = app.store.edit("effect.add", app.place(), |e| {
        targets.iter().map(|layer| e.add_item(Thing::Layer(*layer), Family::Effect, kind)).collect::<Result<_, _>>()
    })?;
    // Its values are what he wants next.
    app.session.parts = new;
    Ok(())
}
