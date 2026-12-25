//! What is done to picked layers.

use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, Notice, ViewRequest};
use app_project::{Address, Edit, EditError, Family, LayerId, Thing};

pub fn commands() -> Vec<Command> {
    vec![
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
    ]
}

impl App {
    /// The eye beside its name: out of the result or in it again, with all that are picked when it is one of them.
    pub fn toggle_layer(&mut self, layer: LayerId) -> Result<(), EditError> {
        let picked = self.session.picked.contains(&layer);
        let all = if picked { self.targets() } else { vec![layer] };
        let mute = self.store.project().layer(layer).is_some_and(|l| !l.muted);
        self.store.edit("km.mute", self.place(), |e| {
            all.iter().try_for_each(|l| {
                e.layer(*l)?.muted = mute;
                Ok(())
            })
        })
    }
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

impl App {
    /// The layers that can be the parent of all the picked ones: not one of them, and nothing that hangs on one of them.
    pub fn possible_parents(&self) -> Vec<LayerId> {
        let (Some(comp), targets) = (self.comp(), self.targets()) else { return Vec::new() };
        comp.draw_order().iter().rev().map(|l| l.id).filter(|l| !comp.hangs_on(*l, &targets)).collect()
    }

    /// Ties every picked layer to this one, or frees them. They stay where they are now.
    pub fn set_parent(&mut self, parent: Option<LayerId>) -> Result<(), EditError> {
        let (targets, frame) = (self.targets(), self.session.frame);
        let new = targets.into_iter().filter(|l| self.store.project().layer(*l).is_some_and(|l| l.parent != parent));
        let new: Vec<_> = new.collect();
        self.store
            .edit("step.parent", self.place(), |e| new.iter().try_for_each(|l| e.set_parent(*l, parent, frame)))?;
        // Where these are is worked out from something else, so it can not be changed to keep them in place.
        let project = self.store.project();
        let leads = |l: &&LayerId| {
            ["position", "rotation", "scale"].iter().any(|key| {
                let prop = project.prop(&Address::layer(**l, key));
                prop.is_some_and(|p| !p.drivers.is_empty() || p.expression.is_some())
            })
        };
        let names = self.names_of(new.iter().filter(leads).map(|l| Thing::Layer(*l)));
        if !names.is_empty() {
            self.notices.push(Notice::new("message.place_is_worked_out", names));
        }
        Ok(())
    }

    /// The label colour of every picked layer: a code name, `#rrggbb`, or none.
    pub fn set_label(&mut self, color: Option<&str>) -> Result<(), EditError> {
        each(self, "step.label", |e, layer| {
            e.layer(layer)?.color = color.map(Into::into);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    #[test]
    fn a_label_colour_goes_on_all_picked_layers() {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_solid", "layer.select_all"] {
            commands.run(id, &mut app).unwrap();
        }
        app.set_label(Some("green")).unwrap();
        assert!(app.selected().iter().all(|l| l.color.as_deref() == Some("green")));
        app.store.undo();
        assert!(app.selected().iter().all(|l| l.color.is_none()));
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
