//! Putting picked layers back in place, and their anchors in the middle.

use crate::needs::{Reason, some_value, when};
use crate::{ActsOn, App, Command, Need};
use app_project::{Address, EditError, Thing, Value};

pub fn commands() -> Vec<Command> {
    vec![
        reset("layer.reset_position", "position", |a| any_away(a, "position")),
        reset("layer.reset_scale", "scale", |a| any_away(a, "scale")),
        reset("layer.reset_rotation", "rotation", |a| any_away(a, "rotation")),
        Command::new("layer.center_anchor", Need::Check(has_off_center), ActsOn::AllSelected, App::center_anchors),
    ]
}

/// As if each default was typed: an animated value gets a key here and keeps its others.
fn reset(id: &'static str, param: &'static str, need: fn(&App) -> Result<(), Reason>) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| -> Result<(), EditError> {
        let (frame, auto) = (app.session.frame, app.session.auto_key);
        let away = app.target_values(param).into_iter().filter(|at| is_away(app, at));
        let all: Vec<_> = away.filter_map(|at| Some((default(app, &at)?, at))).collect();
        app.store
            .edit(id, app.place(), |e| all.iter().try_for_each(|(value, at)| e.change_value(at, frame, value, auto)))
    })
}

fn default(app: &App, at: &Address) -> Option<Value> {
    let project = app.store.project();
    let Thing::Layer(layer) = at.owner else { return None };
    let (comp, layer) = (project.comp_of(at.owner)?, project.layer(layer)?);
    Some(project.spec(at)?.default_value(project.sizes(comp, layer)))
}

/// What he wrote or keyed is not the default. A value that follows another shows what that one is, so there is nothing
/// to put back.
fn is_away(app: &App, at: &Address) -> bool {
    let Some(prop) = app.store.project().prop(at) else { return false };
    let follows = prop.drivers.iter().any(|d| d.component.is_none());
    !follows && Some(prop.keyed_value(app.session.frame.0 as f64)) != default(app, at)
}

fn any_away(app: &App, param: &str) -> Result<(), Reason> {
    some_value(app, param, |at| is_away(app, at), "already_there")
}

fn has_off_center(app: &App) -> Result<(), Reason> {
    some_value(app, "anchor", |_| true, "not_for_this_layer")?;
    when(!app.off_center().is_empty(), "already_there")
}
