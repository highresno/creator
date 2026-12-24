//! Keyframes.

use crate::needs::{Reason, some_value, when};
use crate::timeline::{PickedKey, layer_props};
use crate::view_cmds::ask;
use crate::{ActsOn, App, Command, Need, ViewRequest};
use app_project::{Address, Edit, EditError, KeyId, Prop};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("key.clear", Need::Check(any_keyed), ActsOn::AllSelected, |app| {
            let (values, frame) = (keyed_values(app), app.session.frame);
            app.store.edit("key.clear", app.place(), |e| values.iter().try_for_each(|at| e.clear_keys(at, frame)))
        }),
        Command::new("key.delete_selected", Need::Check(some_picked), ActsOn::Picked("keyframes"), |app| {
            let gone = app.picked_keys();
            app.store.edit("key.delete_selected", app.place(), |e| {
                by_value(&gone).into_iter().try_for_each(|(at, keys)| e.remove_keys(at, |k| keys.contains(&k.id)))
            })?;
            app.session.keys.clear();
            Ok(())
        }),
        ask("key.scale_selected", Need::Check(some_picked), ViewRequest::ScaleKeys),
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

fn some_picked(app: &App) -> Result<(), Reason> {
    when(!app.picked_keys().is_empty(), "no_keyframe_selected")
}

/// Every animated value on the targets.
fn keyed_values(app: &App) -> Vec<Address> {
    let project = app.store.project();
    let layers = app.targets();
    let all = layers.iter().filter_map(|l| project.layer(*l)).flat_map(|l| layer_props(l));
    all.filter(|(_, prop)| prop.is_animated()).map(|(at, _)| at).collect()
}

fn any_keyed(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!keyed_values(app).is_empty(), "no_keyframes")
}

fn by_value(keys: &[PickedKey]) -> BTreeMap<&Address, BTreeSet<KeyId>> {
    let mut out: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for key in keys {
        out.entry(&key.at).or_default().insert(key.key);
    }
    out
}

/// Gives keys another time. One that lands on a key that stays takes its place.
pub(crate) fn shift(e: &mut Edit<'_>, keys: &[PickedKey], to: impl Fn(Frame) -> Frame) -> Result<(), EditError> {
    for (at, moved) in by_value(keys) {
        e.prop(at)?.move_keys(|k| moved.contains(&k.id).then(|| to(k.frame)));
    }
    Ok(())
}

impl App {
    /// The keys follow the pointer, counted from where they were when the drag began.
    pub fn move_keys(&mut self, keys: &[PickedKey], by: Frame) -> Result<(), EditError> {
        self.drag_keys("step.move_keys", keys, |frame| frame + by)
    }

    /// Spreads keys out from a frame, or draws them towards it.
    pub fn scale_keys(&mut self, keys: &[PickedKey], around: Frame, factor: f64) -> Result<(), EditError> {
        self.drag_keys("key.scale_selected", keys, |frame| {
            around + Frame(((frame - around).0 as f64 * factor).round() as i64)
        })
    }

    fn drag_keys(
        &mut self,
        step: &'static str,
        keys: &[PickedKey],
        to: impl Fn(Frame) -> Frame,
    ) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag(step, self.place())?;
        }
        self.store.drag(|e| shift(e, keys, to))
    }
}

type Check = fn(&App) -> Result<(), Reason>;

fn key(id: &'static str, param: &'static str, need: Check) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (values, frame) = (app.whole_values(param), app.session.frame);
        app.store.edit(id, app.place(), |e| values.iter().try_for_each(|at| e.add_key(at, frame)))
    })
}

/// Takes all keys of a value away. It keeps what it shows now.
fn clear(id: &'static str, param: &'static str, need: Check) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (values, frame) = (app.whole_values(param), app.session.frame);
        app.store.edit(id, app.place(), |e| values.iter().try_for_each(|at| e.clear_keys(at, frame)))
    })
}

fn unkeyed(app: &App, param: &str) -> Result<(), Reason> {
    let frame = app.session.frame;
    some_value(app, param, |a| app.store.project().prop(a).is_some_and(|p| p.key_at(frame).is_none()), "already_keyed")
}

fn keyed(app: &App, param: &str) -> Result<(), Reason> {
    some_value(app, param, |a| app.store.project().prop(a).is_some_and(Prop::is_animated), "no_keyframes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    /// Two solids with keys for position at 0, 10 and 20, all of them picked.
    fn keyed_solids() -> (App, Registry) {
        let (mut app, registry) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_solid", "layer.select_all"] {
            registry.run(id, &mut app).unwrap();
        }
        for frame in [0, 10, 20] {
            app.go_to(Frame(frame));
            registry.run("key.position", &mut app).unwrap();
        }
        let (project, values) = (app.store.project(), app.target_values("position"));
        app.session.keys = values.iter().flat_map(|a| &project.prop(a).unwrap().keys).map(|k| k.id).collect();
        (app, registry)
    }

    fn frames(app: &App) -> Vec<Vec<i64>> {
        let project = app.store.project();
        let one = |a: &Address| project.prop(a).unwrap().keys.iter().map(|k| k.frame.0).collect();
        app.target_values("position").iter().map(one).collect()
    }

    #[test]
    fn picked_keys_step_scale_and_go_on_all_layers() {
        let (mut app, registry) = keyed_solids();
        registry.run("layer.nudge_right", &mut app).unwrap();
        assert_eq!(frames(&app), [[1, 11, 21], [1, 11, 21]]);
        assert_eq!(app.selected()[0].span.start, Frame(0), "the keys, not the clip");
        let keys = app.picked_keys();
        app.scale_keys(&keys, Frame(1), 0.5).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(frames(&app), [[1, 6, 11], [1, 6, 11]]);
        app.session.keys = app.picked_keys().iter().filter(|k| k.frame == Frame(6)).map(|k| k.key).collect();
        app.move_keys(&app.picked_keys(), Frame(5)).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(frames(&app), [[1, 11], [1, 11]], "the moved one takes the place");
        registry.run("key.delete_selected", &mut app).unwrap();
        assert_eq!(frames(&app), [[1], [1]]);
        registry.run("key.clear", &mut app).unwrap();
        assert_eq!(frames(&app), [[], []] as [[i64; 0]; 2]);
    }
}
