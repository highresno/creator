//! What is done to picked effects, shapes and animators: the parts of a layer that he can sort, copy and take away.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Notice, Reason};
use app_project::{Address, EditError, Family, Item, ItemId, Thing, schema};
use std::collections::BTreeSet;

const SORTED: [Family; 3] = [Family::Effect, Family::Shape, Family::Animator];

pub fn commands() -> Vec<Command> {
    let part = |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, run)
    };
    vec![
        part("part.reset", can_reset, reset),
        part("part.duplicate", some_part, duplicate),
        Command::new("part.copy", Need::Check(some_effect), ActsOn::NotLayers, |app| {
            app.copy_effects();
            Ok(())
        }),
        Command::new("part.paste", Need::Check(App::can_paste_effects), ActsOn::AllSelected, App::paste_effects),
        part("part.mute", some_part, |app| {
            // Any one on = turn all off, so they always end up the same.
            let all = picked(app);
            let on = !all.iter().any(|id| app.store.project().item(*id).is_some_and(|i| i.enabled));
            turn(app, "part.mute", &all, on)
        }),
        Command::new("part.solo", Need::Check(some_effect), ActsOn::NotLayers, solo),
        part("part.move_up", |app| can_move(app, -1), |app| shift(app, "part.move_up", -1)),
        part("part.move_down", |app| can_move(app, 1), |app| shift(app, "part.move_down", 1)),
        part("part.delete", some_part, delete),
    ]
}

pub(crate) fn picked(app: &App) -> Vec<ItemId> {
    SORTED.into_iter().flat_map(|family| app.target_parts(family)).map(|i| i.id).collect()
}

pub(crate) fn some_part(app: &App) -> Result<(), Reason> {
    when(!picked(app).is_empty(), "no_effect_selected")
}

fn some_effect(app: &App) -> Result<(), Reason> {
    when(!app.target_parts(Family::Effect).is_empty(), "no_effect_selected")
}

fn delete(app: &mut App) -> Result<(), EditError> {
    let (all, frame) = (picked(app).into_iter().map(Thing::Item).collect::<Vec<_>>(), app.session.frame);
    let names: BTreeSet<_> = all.iter().map(|part| app_labels::thing(app.store.project(), *part)).collect();
    let next = beside(app, &picked(app));
    app.store.edit("part.delete", app.place(), |e| e.remove(&all, frame))?;
    app.session.parts = next;
    let names = Vec::from_iter(names).join(", ");
    app.notices.push(Notice::done("message.deleted", names).with_undo("edit.undo"));
    Ok(())
}

/// In each list with picked parts: the one after them, or else the one before. It is picked when they are gone.
fn beside(app: &App, picked: &[ItemId]) -> BTreeSet<ItemId> {
    let project = app.store.project();
    let of = |id: &ItemId| {
        let items = project.items(project.holder(*id)?)?;
        let list = ids(items.of(items.get(*id)?.0));
        let last = list.iter().rposition(|i| picked.contains(i))?;
        let (before, after) = list.split_at(last);
        let is_left = |i: &&ItemId| !picked.contains(i);
        after.iter().find(is_left).or(before.iter().rev().find(is_left)).copied()
    };
    picked.iter().filter_map(of).collect()
}

/// The picked effects alone on their layers. Again on the same ones ends it.
fn solo(app: &mut App) -> Result<(), EditError> {
    let effects =
        |app: &App, layer| app.store.project().layer(layer).map_or_else(Vec::new, |l| ids(l.items.of(Family::Effect)));
    let picked = ids(app.target_parts(Family::Effect));
    let beside: Vec<_> = app.targets().into_iter().flat_map(|l| effects(app, l)).collect();
    let solo = &mut app.session.solo_parts;
    let off = picked.iter().all(|id| solo.contains(id));
    solo.retain(|id| !beside.contains(id));
    if !off {
        solo.extend(picked);
    }
    Ok(())
}

fn ids<'a>(items: impl IntoIterator<Item = &'a Item>) -> Vec<ItemId> {
    items.into_iter().map(|i| i.id).collect()
}

fn turn(app: &mut App, step: &'static str, all: &[ItemId], on: bool) -> Result<(), EditError> {
    app.store.edit(step, app.place(), |e| {
        all.iter().try_for_each(|id| {
            e.item(*id)?.enabled = on;
            Ok(())
        })
    })
}

/// The values of these parts that are not as they were when they were new.
fn changed(app: &App) -> Vec<Address> {
    let project = app.store.project();
    let all = picked(app).into_iter().map(Thing::Item);
    let values = all.flat_map(|owner| project.specs(owner).into_iter().map(move |s| Address::new(owner, &s.key)));
    values.filter(|at| project.is_changed(at)).collect()
}

fn can_reset(app: &App) -> Result<(), Reason> {
    some_part(app)?;
    when(!changed(app).is_empty(), "already_there")
}

fn reset(app: &mut App) -> Result<(), EditError> {
    let all = changed(app);
    app.store.edit("part.reset", app.place(), |e| all.iter().try_for_each(|at| e.reset_value(at)))
}

/// Each copy stands right under its original, and the copies are what is picked then.
fn duplicate(app: &mut App) -> Result<(), EditError> {
    let all = picked(app);
    let copies = app.store.edit("part.duplicate", app.place(), |e| {
        all.iter().map(|id| e.copy_item(*id)).collect::<Result<Vec<_>, _>>()
    })?;
    app.session.parts.retain(|id| !all.contains(id));
    app.session.parts.extend(copies);
    Ok(())
}

/// The order of a list when the picked ones go one place up or down. Those at the end stay, and stop the ones behind.
fn moved(all: &[Item], picked: &[ItemId], by: isize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    // What works on the film itself stays before the others.
    let is_first = |i: &usize| all.get(*i).is_some_and(|item| schema::FIRST.contains(&item.kind.as_str()));
    let is_picked = |i: usize| all.get(i).is_some_and(|item| picked.contains(&item.id));
    let mut places: Vec<usize> = order.clone();
    if by > 0 {
        places.reverse();
    }
    for place in places {
        let Some(to) = place.checked_add_signed(by).filter(|to| *to < all.len()) else { continue };
        let (Some(own), Some(other)) = (order.get(place), order.get(to)) else { continue };
        if is_picked(*own) && !is_picked(*other) && is_first(own) == is_first(other) {
            order.swap(place, to);
        }
    }
    order
}

/// Every list with a picked part in it, and its new order.
fn new_orders(app: &App, by: isize) -> Vec<(Thing, Family, Vec<usize>)> {
    let (project, picked) = (app.store.project(), picked(app));
    let mut out: Vec<(Thing, Family, Vec<usize>)> = Vec::new();
    for id in &picked {
        let Some(holder) = project.holder(*id) else { continue };
        let Some((items, family)) = project.items(holder).and_then(|i| Some((i, i.get(*id)?.0))) else { continue };
        if out.iter().any(|(h, f, _)| *h == holder && *f == family) {
            continue;
        }
        let order = moved(items.of(family), &picked, by);
        if order.iter().enumerate().any(|(i, n)| i != *n) {
            out.push((holder, family, order));
        }
    }
    out
}

fn can_move(app: &App, by: isize) -> Result<(), Reason> {
    some_part(app)?;
    when(!new_orders(app, by).is_empty(), "no_room")
}

fn shift(app: &mut App, step: &'static str, by: isize) -> Result<(), EditError> {
    let all = new_orders(app, by);
    app.store.edit(step, app.place(), |e| {
        all.iter().try_for_each(|(holder, family, order)| e.sort_items(*holder, *family, order))
    })
}

impl App {
    /// He dragged the parts of one list to this order. The same parts on the other picked layers follow.
    pub fn sort_parts(&mut self, holder: Thing, family: Family, order: &[usize]) -> Result<(), EditError> {
        let project = self.store.project();
        let items = |of: Thing| project.items(of).map_or(&[][..], |i| i.of(family));
        let sorted = order.iter().filter_map(|n| items(holder).get(*n));
        // For each of them in the new order: itself and its likes.
        let same: Vec<Vec<ItemId>> = sorted.map(|i| self.same_part(i.id)).collect();
        let others = self.targets().into_iter().map(Thing::Layer).filter(|o| *o != holder);
        let orders = others.map(|other| {
            let all = items(other);
            let place = |ids: &Vec<ItemId>| all.iter().position(|i| ids.contains(&i.id));
            let wanted: Vec<usize> = same.iter().filter_map(place).collect();
            let mut next = wanted.iter().copied();
            // What the first layer does not have keeps its place.
            let order = (0..all.len()).map(|n| if wanted.contains(&n) { next.next().unwrap_or(n) } else { n });
            (other, order.collect())
        });
        let mut all: Vec<(Thing, Vec<usize>)> = vec![(holder, order.to_vec())];
        if same.iter().any(|ids| ids.len() > 1) {
            all.extend(orders);
        }
        self.store.edit("step.order", self.place(), |e| {
            all.iter().try_for_each(|(holder, order)| e.sort_items(*holder, family, order))
        })
    }

    /// On or off, the same for the same part on every picked layer.
    pub fn switch_part(&mut self, item: ItemId) -> Result<(), EditError> {
        let Some(on) = self.store.project().item(item).map(|i| !i.enabled) else { return Ok(()) };
        let all = self.same_part(item);
        turn(self, "step.switch_part", &all, on)
    }

    /// The effects he looks at alone, those that are gone left out.
    pub fn solo_parts(&self) -> BTreeSet<ItemId> {
        let there = |id: &ItemId| self.store.project().item(*id).is_some();
        self.session.solo_parts.iter().copied().filter(there).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    #[test]
    fn picked_effects_move_together_and_stop_at_the_end() {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "effect.gaussian_blur", "effect.gaussian_blur", "effect.gaussian_blur"] {
            commands.run(id, &mut app).unwrap();
        }
        let ids = |app: &App| app.selected()[0].items.of(Family::Effect).iter().map(|i| i.id).collect::<Vec<_>>();
        let [a, b, c] = ids(&app)[..] else { panic!("three effects") };
        app.session.parts = [b, c].into();
        commands.run("part.move_up", &mut app).unwrap();
        assert_eq!(ids(&app), [b, c, a]);
        assert!(commands.why_not("part.move_up", &app).is_some());
        app.session.parts = [b].into();
        commands.run("part.duplicate", &mut app).unwrap();
        let copy = *app.session.parts.first().unwrap();
        assert_eq!(ids(&app), [b, copy, c, a]);
        for (gone, next) in [(vec![copy, c], Some(a)), (vec![a], Some(b)), (vec![b], None)] {
            app.session.parts = gone.into_iter().collect();
            commands.run("part.delete", &mut app).unwrap();
            assert_eq!(app.session.parts.iter().copied().collect::<Vec<_>>(), Vec::from_iter(next));
        }
    }
}
