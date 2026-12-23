//! Keyframes.

use crate::needs::{Reason, some_value};
use crate::{ActsOn, App, Command, Need};
use app_project::Prop;

pub fn commands() -> Vec<Command> {
    vec![
        key("key.position", "position", |a| unkeyed(a, "position")),
        key("key.scale", "scale", |a| unkeyed(a, "scale")),
        key("key.rotation", "rotation", |a| unkeyed(a, "rotation")),
        key("key.opacity", "opacity", |a| unkeyed(a, "opacity")),
        clear("key.clear_position", "position", |a| keyed(a, "position")),
        clear("key.clear_scale", "scale", |a| keyed(a, "scale")),
        clear("key.clear_rotation", "rotation", |a| keyed(a, "rotation")),
        clear("key.clear_opacity", "opacity", |a| keyed(a, "opacity")),
        clear("key.clear_anchor", "anchor", |a| keyed(a, "anchor")),
    ]
}

type Check = fn(&App) -> Result<(), Reason>;

fn key(id: &'static str, param: &'static str, need: Check) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (values, frame) = (app.target_values(param), app.session.frame);
        app.store.edit(id, app.place(), |e| values.iter().try_for_each(|at| e.add_key(at, frame)))
    })
}

/// Takes all keys of a value away. It keeps what it shows now.
fn clear(id: &'static str, param: &'static str, need: Check) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (values, frame) = (app.target_values(param), app.session.frame);
        app.store.edit(id, app.place(), |e| {
            values.iter().try_for_each(|at| {
                let prop = e.prop(at)?;
                *prop = Prop { base: prop.keyed_value(frame), animation: Vec::new(), ..prop.clone() };
                Ok(())
            })
        })
    })
}

fn unkeyed(app: &App, param: &str) -> Result<(), Reason> {
    let frame = app.session.frame;
    some_value(app, param, |a| app.store.project().prop(a).is_some_and(|p| p.key_at(frame).is_none()), "already_keyed")
}

fn keyed(app: &App, param: &str) -> Result<(), Reason> {
    some_value(app, param, |a| app.store.project().prop(a).is_some_and(Prop::is_animated), "no_keyframes")
}
