//! What is done to picked shapes, on layers and in masks.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_path::{Form, Modifier, change_points, convert_to_path, reverse, set_closed, set_modifier};
use app_project::{Edit, EditError, Expressions, Family, Item, ItemId, Value};

pub fn commands() -> Vec<Command> {
    let shape = |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, run)
    };
    vec![
        shape("shape.offset", some_drawn, |app| switch(app, "shape.offset", Modifier::Offset)),
        shape("shape.trim", some_drawn, |app| switch(app, "shape.trim", Modifier::Trim)),
        shape("shape.repeat", some_drawn, |app| switch(app, "shape.repeat", Modifier::Repeat)),
        shape("shape.to_path", some_form, |app| {
            let (forms, code) = (ids(app, is_form), app.expressions.clone());
            let code = code.as_ref().map(|c| -> &dyn Expressions { c.as_ref() });
            app.store
                .edit("shape.to_path", app.place(), |e| forms.iter().try_for_each(|s| convert_to_path(e, *s, code)))
        }),
        shape("shape.close", some_path, |app| {
            // Any one open = close all, so they always end up the same.
            let close = app.target_parts(Family::Shape).into_iter().any(|s| is_path(s) && !is_closed(s));
            each_path(app, "shape.close", |e, s| change_points(e, s, None, |path| set_closed(path, close)))
        }),
        shape("shape.reverse", some_path, |app| {
            each_path(app, "shape.reverse", |e, s| change_points(e, s, None, reverse))
        }),
    ]
}

/// Made from numbers or points; not brush strokes, a gradient or a layer in a mask.
fn is_drawn(shape: &Item) -> bool {
    shape.kind.as_str() == "outline"
}

fn is_path(shape: &Item) -> bool {
    let form = shape.params.get("form").map(|p| &p.base);
    is_drawn(shape) && matches!(form, Some(Value::Choice(form)) if &**form == Form::Path.code())
}

fn is_form(shape: &Item) -> bool {
    is_drawn(shape) && !is_path(shape)
}

fn is_closed(shape: &Item) -> bool {
    let path = shape.params.get("path").map(|p| &p.base);
    matches!(path, Some(Value::Path(path)) if path.contours.iter().all(|c| c.closed))
}

fn ids(app: &App, wanted: fn(&Item) -> bool) -> Vec<ItemId> {
    app.target_parts(Family::Shape).into_iter().filter(|s| wanted(s)).map(|s| s.id).collect()
}

fn some_shape(app: &App, wanted: fn(&Item) -> bool, reason: &'static str) -> Result<(), Reason> {
    when(!app.target_parts(Family::Shape).is_empty(), "no_shape_selected")?;
    when(!ids(app, wanted).is_empty(), reason)
}

fn some_drawn(app: &App) -> Result<(), Reason> {
    some_shape(app, is_drawn, "not_a_drawn_shape")
}

fn some_form(app: &App) -> Result<(), Reason> {
    some_drawn(app)?;
    some_shape(app, is_form, "already_a_path")
}

fn some_path(app: &App) -> Result<(), Reason> {
    some_shape(app, is_path, "not_a_path")
}

/// On all = off; else on.
fn switch(app: &mut App, step: &'static str, modifier: Modifier) -> Result<(), EditError> {
    let is_on = |s: &&Item| s.params.get(modifier.switch()).is_some_and(|p| p.base == Value::Bool(true));
    let on = !app.target_parts(Family::Shape).iter().filter(|s| is_drawn(s)).all(is_on);
    let (shapes, frame) = (ids(app, is_drawn), app.session.frame);
    app.store.edit(step, app.place(), |e| shapes.iter().try_for_each(|s| set_modifier(e, *s, modifier, on, frame)))
}

fn each_path(
    app: &mut App,
    step: &'static str,
    change: impl Fn(&mut Edit<'_>, ItemId) -> Result<(), EditError>,
) -> Result<(), EditError> {
    let paths = ids(app, is_path);
    app.store.edit(step, app.place(), |e| paths.iter().try_for_each(|s| change(e, *s)))
}
