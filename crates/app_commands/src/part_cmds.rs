//! What is done to picked effects, shapes and animators: the parts of a layer that he can sort, copy and take away.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_project::{Address, EditError, Family, Item, ItemId, Thing};

const SORTED: [Family; 3] = [Family::Effect, Family::Shape, Family::Animator];

pub fn commands() -> Vec<Command> {
    let part = |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, run)
    };
    vec![
        part("part.reset", can_reset, reset),
        part("part.duplicate", some_part, duplicate),
        part("part.move_up", |app| can_move(app, -1), |app| shift(app, "part.move_up", -1)),
        part("part.move_down", |app| can_move(app, 1), |app| shift(app, "part.move_down", 1)),
        part("part.delete", some_part, |app| {
            let (all, frame) = (picked(app).into_iter().map(Thing::Item).collect::<Vec<_>>(), app.session.frame);
            app.store.edit("part.delete", app.place(), |e| e.remove(&all, frame))
        }),
    ]
}

fn picked(app: &App) -> Vec<ItemId> {
    SORTED.into_iter().flat_map(|family| app.target_parts(family)).map(|i| i.id).collect()
}

fn some_part(app: &App) -> Result<(), Reason> {
    when(!picked(app).is_empty(), "no_effect_selected")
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
    let is_picked = |i: usize| all.get(i).is_some_and(|item| picked.contains(&item.id));
    let mut places: Vec<usize> = order.clone();
    if by > 0 {
        places.reverse();
    }
    for place in places {
        let Some(to) = place.checked_add_signed(by).filter(|to| *to < all.len()) else { continue };
        if order.get(place).is_some_and(|i| is_picked(*i)) && order.get(to).is_some_and(|i| !is_picked(*i)) {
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
    /// He dragged the parts of one list to this order.
    pub fn sort_parts(&mut self, holder: Thing, family: Family, order: &[usize]) -> Result<(), EditError> {
        self.store.edit("step.order", self.place(), |e| e.sort_items(holder, family, order))
    }

    /// On or off, the same for the same part on every picked layer.
    pub fn switch_part(&mut self, item: ItemId) -> Result<(), EditError> {
        let Some(on) = self.store.project().item(item).map(|i| !i.enabled) else { return Ok(()) };
        let all = self.same_part(item);
        self.store.edit("step.switch_part", self.place(), |e| {
            all.iter().try_for_each(|id| {
                e.item(*id)?.enabled = on;
                Ok(())
            })
        })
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
    }
}
