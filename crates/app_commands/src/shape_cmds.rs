//! What is done to picked shapes, on layers and in masks.

use crate::drawing::{Middle, is_outline};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_path::{Form, Modifier, change_points, convert_to_path, reverse, set_closed, set_modifier};
use app_project::{Edit, EditError, Expressions, Family, Item, ItemId, LayerId, LayerKind, Thing, Value};
use std::collections::BTreeSet;

pub fn commands() -> Vec<Command> {
    let shape = |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, run)
    };
    let points =
        |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
            Command::new(id, Need::Check(need), ActsOn::One("points are picked in what is open in the viewer"), run)
        };
    vec![
        points("shape.make_corner", |app| some_point(app, false), |app| app.turn_points(false)),
        points("shape.make_smooth", |app| some_point(app, true), |app| app.turn_points(true)),
        points("shape.delete_points", |app| when(app.has_picked_points(), "no_points_picked"), App::delete_points),
        shape("shape.offset", some_meant, |app| switch(app, "shape.offset", Modifier::Offset)),
        shape("shape.trim", some_meant, |app| switch(app, "shape.trim", Modifier::Trim)),
        shape("shape.repeat", some_meant, |app| switch(app, "shape.repeat", Modifier::Repeat)),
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
        shape("shape.duplicate", some, |app| {
            let shapes = ids(app, |_| true);
            let copies = app.store.edit("shape.duplicate", app.place(), |e| {
                shapes.iter().map(|s| e.copy_item(*s)).collect::<Result<Vec<_>, _>>()
            })?;
            app.pick_shapes(copies);
            Ok(())
        }),
        shape("shape.move_up", |app| can_shift(app, Shift::Up), |app| shift(app, "shape.move_up", Shift::Up)),
        shape("shape.move_down", |app| can_shift(app, Shift::Down), |app| shift(app, "shape.move_down", Shift::Down)),
        shape("shape.delete", some, App::delete_shapes),
    ]
}

fn some(app: &App) -> Result<(), Reason> {
    when(!app.target_parts(Family::Shape).is_empty(), "no_shape_selected")
}

fn some_point(app: &App, corner: bool) -> Result<(), Reason> {
    when(app.has_picked_points(), "no_points_picked")?;
    when(app.any_picked_point(corner), "already_so")
}

/// The way in the list, where the first shape lies under the others.
#[derive(Clone, Copy, PartialEq)]
enum Shift {
    Up,
    Down,
}

/// Every list with picked shapes, and its order after each of them has gone one step past one that is not picked.
fn shifted(app: &App, way: Shift) -> Vec<(Thing, Vec<ItemId>)> {
    let (picked, project) = (ids(app, |_| true), app.store.project());
    let holders: BTreeSet<Thing> = picked.iter().filter_map(|s| project.holder(*s)).collect();
    let moved = |holder: Thing| {
        let was: Vec<ItemId> = app.shape_items(holder).iter().map(|i| i.id).collect();
        let mut order = was.clone();
        if way == Shift::Down {
            order.reverse();
        }
        for i in 1..order.len() {
            if picked.contains(&order[i]) && !picked.contains(&order[i - 1]) {
                order.swap(i - 1, i);
            }
        }
        if way == Shift::Down {
            order.reverse();
        }
        (order != was).then_some((holder, order))
    };
    holders.into_iter().filter_map(moved).collect()
}

fn can_shift(app: &App, way: Shift) -> Result<(), Reason> {
    some(app)?;
    when(!shifted(app, way).is_empty(), "already_there")
}

fn shift(app: &mut App, step: &'static str, way: Shift) -> Result<(), EditError> {
    let orders = shifted(app, way);
    app.store.edit(step, app.place(), |e| {
        orders.iter().try_for_each(|(holder, order)| {
            let place = |i: &Item| order.iter().position(|o| *o == i.id);
            e.items(*holder)?.of_mut(Family::Shape).sort_by_key(place);
            Ok(())
        })
    })
}

impl App {
    /// The one that lay after them is picked, so he can go on.
    pub(crate) fn delete_shapes(&mut self) -> Result<(), EditError> {
        let (gone, frame) = (ids(self, |_| true), self.session.frame);
        let list = self.holder().map(|h| self.shape_items(h).iter().map(|i| i.id).collect::<Vec<_>>());
        let things: Vec<Thing> = gone.iter().copied().map(Thing::Item).collect();
        let middles = Middle::of_shapes(self, &gone);
        self.store.edit("shape.delete", self.place(), |e| {
            e.remove(&things, frame)?;
            middles.iter().try_for_each(|m| m.keep(e))
        })?;
        let next = list.and_then(|list| {
            let at = list.iter().position(|s| gone.contains(s))?;
            let stays = |s: &&ItemId| !gone.contains(s);
            list.iter().skip(at).find(stays).or_else(|| list.iter().rev().find(stays)).copied()
        });
        self.pick_shapes(next);
        Ok(())
    }
}

fn is_path(shape: &Item) -> bool {
    let form = shape.params.get("form").map(|p| &p.base);
    is_outline(shape) && matches!(form, Some(Value::Choice(form)) if &**form == Form::Path.code())
}

fn is_form(shape: &Item) -> bool {
    is_outline(shape) && !is_path(shape)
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
    some_shape(app, is_outline, "not_a_drawn_shape")
}

fn some_form(app: &App) -> Result<(), Reason> {
    some_drawn(app)?;
    some_shape(app, is_form, "already_a_path")
}

fn some_path(app: &App) -> Result<(), Reason> {
    some_shape(app, is_path, "not_a_path")
}

/// The picked outlines, and all of those on a picked layer where none is.
fn meant(app: &App) -> Vec<&Item> {
    let (picked, project) = (app.target_parts(Family::Shape), app.store.project());
    // A picked shape in a mask: then he is not thinking of the layer it is on.
    let in_masks = picked.iter().any(|s| !matches!(project.holder(s.id), Some(Thing::Layer(_))));
    let holders: BTreeSet<_> = picked.iter().filter_map(|s| project.holder(s.id)).collect();
    let is_whole = |l: &LayerId| !in_masks && !holders.contains(&Thing::Layer(*l));
    let layers = app.targets().into_iter().filter(is_whole).filter_map(|l| project.layer(l));
    let whole = layers.filter(|l| l.kind == LayerKind::Vector).flat_map(|l| l.items.of(Family::Shape));
    picked.into_iter().chain(whole).filter(|s| is_outline(s)).collect()
}

fn some_meant(app: &App) -> Result<(), Reason> {
    if meant(app).is_empty() { some_drawn(app) } else { Ok(()) }
}

/// On all = off; else on.
fn switch(app: &mut App, step: &'static str, modifier: Modifier) -> Result<(), EditError> {
    let is_on = |s: &&Item| s.params.get(modifier.switch()).is_some_and(|p| p.base == Value::Bool(true));
    let (shapes, frame) = (meant(app), app.session.frame);
    let on = !shapes.iter().all(is_on);
    let shapes: Vec<_> = shapes.into_iter().map(|s| s.id).collect();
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
