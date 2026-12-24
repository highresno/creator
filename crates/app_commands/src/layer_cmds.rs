//! What is done to picked layers.

use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, ViewRequest};
use app_project::{Comp, Edit, EditError, Family, LayerId, Thing, TrackId};
use app_time::Frame;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("layer.delete", Need::Check(can_delete), ActsOn::AllSelected, |app| {
            if let Some(guide) = app.guide_to_delete() {
                return app.delete_guide(guide.id);
            }
            let (all, frame): (Vec<_>, _) = (app.targets().into_iter().map(Thing::Layer).collect(), app.session.frame);
            app.store.edit("layer.delete", app.place(), |e| e.remove(&all, frame))?;
            app.pick([]);
            Ok(())
        }),
        Command::new("km.mute", Need::Targets, ActsOn::AllSelected, |app| {
            // Any one on = turn all off, so they always end up the same.
            let targets = app.targets();
            let mute = app.selected().iter().any(|l| targets.contains(&l.id) && !l.muted);
            each(app, "km.mute", move |e, layer| {
                e.layer(layer)?.muted = mute;
                Ok(())
            })
        }),
        // Only the sound; the picture stays. As with mute: any one on = turn all off.
        Command::new("layer.sound", Need::Check(has_sound), ActsOn::AllSelected, |app| {
            let targets = with_sound(app);
            let off = app.selected().iter().any(|l| targets.contains(&l.id) && !l.sound_off);
            app.store.edit("layer.sound", app.place(), |e| {
                targets.iter().try_for_each(|l| {
                    e.layer(*l)?.sound_off = off;
                    Ok(())
                })
            })
        }),
        Command::new("layer.parent", Need::Targets, ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::PickParent);
            Ok(())
        }),
        Command::new("layer.clear_parent", Need::Check(has_parent), ActsOn::AllSelected, |app| app.set_parent(None)),
        Command::new("layer.label_colour", Need::Targets, ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::PickLabel);
            Ok(())
        }),
        Command::new("layer.remove_all_effects", Need::Check(has_effects), ActsOn::AllSelected, |app| {
            let (all, frame) = (effects(app), app.session.frame);
            app.store.edit("layer.remove_all_effects", app.place(), |e| e.remove(&all, frame))
        }),
        nudge("layer.nudge_left", -1, |a| has_room(a, -1)),
        nudge("layer.nudge_right", 1, |a| has_room(a, 1)),
        nudge("layer.nudge_left_10", -10, |a| has_room(a, -10)),
        nudge("layer.nudge_right_10", 10, |a| has_room(a, 10)),
    ]
}

fn can_delete(app: &App) -> Result<(), Reason> {
    if app.guide_to_delete().is_some() { Ok(()) } else { Need::Targets.check(app) }
}

/// The same change on every target, as one step.
fn each(
    app: &mut App,
    step: &'static str,
    change: impl Fn(&mut Edit<'_>, LayerId) -> Result<(), EditError>,
) -> Result<(), EditError> {
    let targets = app.targets();
    app.store.edit(step, app.place(), |e| targets.iter().try_for_each(|layer| change(e, *layer)))
}

fn nudge(id: &'static str, by: i64, need: fn(&App) -> Result<(), Reason>) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (targets, step, join) = (app.targets(), Frame(room(app, by)), app.held_key);
        app.store.edit_joined(id, app.place(), join, |e| targets.iter().try_for_each(|l| e.move_layer(*l, step)))
    })
}

fn has_parent(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let project = app.store.project();
    let tied = |l: &LayerId| project.layer(*l).is_some_and(|l| l.parent.is_some());
    when(app.targets().iter().any(tied), "no_parent")
}

fn effects(app: &App) -> Vec<Thing> {
    let layers = app.targets().into_iter().filter_map(|l| app.store.project().layer(l));
    layers.flat_map(|l| l.items.of(Family::Effect)).map(|e| Thing::Item(e.id)).collect()
}

fn has_effects(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!effects(app).is_empty(), "no_effects")
}

/// The targets that can be heard.
fn with_sound(app: &App) -> Vec<LayerId> {
    let project = app.store.project();
    let heard = |id: &LayerId| project.layer(*id).is_some_and(|l| project.has_sound(&l.kind));
    app.targets().into_iter().filter(heard).collect()
}

fn has_sound(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    if with_sound(app).is_empty() { Err(Reason("no_sound")) } else { Ok(()) }
}

fn has_room(app: &App, by: i64) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    if room(app, by) == 0 { Err(Reason("no_room")) } else { Ok(()) }
}

fn room(app: &App, by: i64) -> i64 {
    app.comp().map_or(0, |comp| room_for(comp, &app.targets(), by))
}

/// How far these clips can go together: they stop at the next clip on their own track.
fn room_for(comp: &Comp, layers: &[LayerId], by: i64) -> i64 {
    let others = || comp.layers().filter(|l| !layers.contains(&l.id));
    let mut far = by.abs();
    for layer in layers.iter().filter_map(|t| comp.layer(*t)) {
        for other in others().filter(|o| o.track == layer.track) {
            let gap = if by > 0 { other.span.start - layer.span.end } else { layer.span.start - other.span.end };
            if gap.0 >= 0 {
                far = far.min(gap.0);
            }
        }
    }
    far * by.signum()
}

impl App {
    /// The layers that can be the parent of all the picked ones: not one of them, and nothing that hangs on one of them.
    pub fn possible_parents(&self) -> Vec<LayerId> {
        let (Some(comp), targets) = (self.comp(), self.targets()) else { return Vec::new() };
        let hangs_on_one = |id: LayerId| {
            let mut above = std::iter::successors(Some(id), |id| comp.layer(*id)?.parent);
            above.by_ref().take(comp.layers().count()).any(|id| targets.contains(&id))
        };
        comp.draw_order().iter().rev().map(|l| l.id).filter(|l| !hangs_on_one(*l)).collect()
    }

    /// Ties every picked layer to this one, or frees them. They stay where they are now.
    pub fn set_parent(&mut self, parent: Option<LayerId>) -> Result<(), EditError> {
        let (targets, frame) = (self.targets(), self.session.frame);
        let new = targets.into_iter().filter(|l| self.store.project().layer(*l).is_some_and(|l| l.parent != parent));
        let new: Vec<_> = new.collect();
        self.store.edit("step.parent", self.place(), |e| new.iter().try_for_each(|l| e.set_parent(*l, parent, frame)))
    }

    /// The label colour of every picked layer: a code name, `#rrggbb`, or none.
    pub fn set_label(&mut self, color: Option<&str>) -> Result<(), EditError> {
        each(self, "step.label", |e, layer| {
            e.layer(layer)?.color = color.map(Into::into);
            Ok(())
        })
    }

    /// The clips follow the pointer: `by` is counted from where they were when the drag began.
    pub fn drag_layers(&mut self, layers: &[LayerId], by: Frame) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            if by == Frame(0) {
                return Ok(());
            }
            self.store.begin_drag("step.move_layers", self.place())?;
        }
        let comp = self.session.comp;
        self.store.drag(|e| {
            let comp = comp.and_then(|c| e.project().comp(c)).ok_or(EditError::Missing("the comp"))?;
            let by = Frame(room_for(comp, layers, by.0));
            layers.iter().try_for_each(|l| e.move_layer(*l, by))
        })
    }

    pub fn hide_track(&mut self, track: TrackId) -> Result<(), EditError> {
        self.store.edit("step.hide_track", self.place(), |e| {
            let track = e.track(track)?;
            track.muted = !track.muted;
            Ok(())
        })
    }

    pub fn lock_track(&mut self, track: TrackId) -> Result<(), EditError> {
        self.store.edit("step.lock_track", self.place(), |e| {
            let track = e.track(track)?;
            track.locked = !track.locked;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    #[test]
    fn dragged_clips_stop_at_the_next_one_and_come_back() {
        let mut app = App::default();
        Registry::default().run("layer.new_solid", &mut app).unwrap();
        let first = app.targets()[0];
        app.store
            .edit("test", app.place(), |e| {
                e.layer(first)?.span.end = Frame(50);
                Ok(())
            })
            .unwrap();
        let (track, comp) = (app.selected()[0].track, app.session.comp.unwrap());
        let span = app_project::Span { start: Frame(60), end: Frame(80) };
        let kind = app_project::LayerKind::Solid;
        let name = app_project::Name::Word("test".into());
        app.store.edit("test", app.place(), |e| e.add_layer(comp, track, span, kind, name)).unwrap();
        let start = |app: &App| app.selected()[0].span.start;
        for (by, comes_to) in [(4, 4), (500, 10), (3, 3)] {
            app.drag_layers(&[first], Frame(by)).unwrap();
            assert_eq!(start(&app), Frame(comes_to));
        }
        app.store.end_drag().unwrap();
        app.store.undo();
        assert_eq!(start(&app), Frame(0));
    }

    #[test]
    fn a_click_picks_one_and_ctrl_adds_or_takes_out() {
        let (mut app, commands) = (App::default(), Registry::default());
        let mut new = || {
            commands.run("layer.new_solid", &mut app).unwrap();
            app.session.active.unwrap()
        };
        let (a, b) = (new(), new());
        app.pick_one(Some(a), false);
        app.pick_one(Some(b), true);
        assert_eq!((app.selected().len(), app.session.active), (2, Some(b)));
        app.pick_one(Some(b), true);
        assert_eq!((app.selected().len(), app.session.active), (1, Some(a)));
        app.pick_one(None, false);
        assert_eq!((app.selected().len(), app.session.active), (0, None));
    }
}
