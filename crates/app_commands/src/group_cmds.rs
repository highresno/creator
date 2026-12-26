//! Some layers alone, and groups of layers: saved choices of what to see alone. Nothing moves because of a group.

use crate::keys::Panel;
use crate::needs::{Reason, when};
use crate::timeline::SideTab;
use crate::{ActsOn, App, Command, Need, Notice, ViewRequest};
use app_project::{EditError, GroupId, LayerGroup, LayerId, Thing};
use std::collections::BTreeSet;

pub fn commands() -> Vec<Command> {
    let new = |id, need, run: fn(&mut App) -> Result<(), EditError>| Command::new(id, need, ActsOn::NotLayers, run);
    vec![
        new("layer.solo", Need::Check(can_solo), |app| {
            let picked: BTreeSet<_> = app.selected().iter().map(|l| l.id).collect();
            // What is alone already: everything again.
            let off = app.is_solo() && picked.is_subset(&app.session.timeline.solo.layers);
            app.solo(if off { BTreeSet::new() } else { picked });
            Ok(())
        }),
        new("layer.solo_viewer", Need::Always, |app| {
            let solo = &mut app.session.timeline.solo;
            solo.only_timeline = !solo.only_timeline;
            let only = solo.only_timeline;
            let label = if only { "message.solo_in_timeline" } else { "message.solo_in_viewer" };
            app.notices.push(Notice::done(label, ""));
            Ok(())
        }),
        new("km.solo_end", Need::Check(some_solo), |app| {
            app.solo(BTreeSet::new());
            app.session.solo_parts.clear();
            app.session.nodes.solo.clear();
            Ok(())
        }),
        new("timeline.groups", Need::Comp, |app| {
            app.session.timeline.show_groups = !app.session.timeline.show_groups;
            Ok(())
        })
        .in_panel(Panel::Timeline),
        new("timeline.side_map", Need::Check(|a| not_on(a, SideTab::Map)), |app| show_side(app, SideTab::Map))
            .in_panel(Panel::Timeline),
        new("timeline.side_groups", Need::Check(|a| not_on(a, SideTab::Groups)), |app| show_side(app, SideTab::Groups))
            .in_panel(Panel::Timeline),
        new("timeline.side_markers", Need::Check(|a| not_on(a, SideTab::Markers)), |app| {
            show_side(app, SideTab::Markers)
        })
        .in_panel(Panel::Timeline),
        new("layer.group_new", Need::Targets, |app| app.group_layers(&app.targets())),
        new("layer.group_add", Need::Check(can_add), |app| {
            let targets = app.targets();
            app.add_to_group(&targets)
        }),
        new("layer.group_remove", Need::Check(can_take_out), |app| {
            let (targets, group) = (app.targets(), app.session.timeline.group);
            let Some(group) = group else { return Ok(()) };
            app.take_from_group(group, &targets)
        }),
        new("layer.group_select", Need::Check(can_pick_all), |app| {
            let layers = open_layers(app);
            app.pick(layers);
            Ok(())
        }),
        new("layer.group_solo", Need::Check(filled_group), |app| {
            app.session.timeline.group.into_iter().for_each(|g| app.solo_group(g, false));
            Ok(())
        }),
        new("layer.group_rename", Need::Check(some_group), |app| {
            app.requests.extend(app.session.timeline.group.map(|g| ViewRequest::Rename(Thing::Group(g))));
            Ok(())
        }),
        new("layer.group_delete", Need::Check(some_group), |app| {
            let (gone, frame) = (app.session.timeline.group.map(Thing::Group), app.session.frame);
            app.store.edit("layer.group_delete", app.place(), |e| e.remove(gone.as_slice(), frame))?;
            app.tidy_timeline();
            Ok(())
        }),
    ]
}

/// Opens the panel beside the clips on one of its pages.
fn show_side(app: &mut App, tab: SideTab) -> Result<(), EditError> {
    app.session.timeline.show_groups = true;
    app.session.timeline.side = tab;
    Ok(())
}

fn not_on(app: &App, tab: SideTab) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    let timeline = &app.session.timeline;
    when(!timeline.show_groups || timeline.side != tab, "already_shown")
}

fn can_solo(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(app.is_solo() || !app.selected().is_empty(), "no_layer_selected")
}

/// Of layers, of effects or of nodes: they can be on at once.
fn some_solo(app: &App) -> Result<(), Reason> {
    when(app.is_solo() || !app.solo_parts().is_empty() || !app.session.nodes.solo.is_empty(), "no_solo")
}

fn current(app: &App) -> Option<&LayerGroup> {
    let id = app.session.timeline.group?;
    app.comp()?.groups.iter().find(|g| g.id == id)
}

fn some_group(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(current(app).is_some(), "no_group_selected")
}

fn filled_group(app: &App) -> Result<(), Reason> {
    some_group(app)?;
    when(current(app).is_some_and(|g| !g.layers.is_empty()), "group_is_empty")
}

fn can_add(app: &App) -> Result<(), Reason> {
    some_group(app)?;
    Need::Targets.check(app)?;
    let targets = app.targets();
    when(current(app).is_some_and(|g| targets.iter().any(|t| !g.layers.contains(t))), "already_in_the_group")
}

fn can_take_out(app: &App) -> Result<(), Reason> {
    some_group(app)?;
    Need::Targets.check(app)?;
    let targets = app.targets();
    when(current(app).is_some_and(|g| targets.iter().any(|t| g.layers.contains(t))), "not_in_the_group")
}

/// The layers of the group that can be picked now.
fn open_layers(app: &App) -> BTreeSet<LayerId> {
    let (Some(comp), Some(group)) = (app.comp(), current(app)) else { return BTreeSet::new() };
    let open = |l: &LayerId| comp.layer(*l).is_some_and(|l| app.can_pick(comp, l));
    group.layers.iter().copied().filter(open).collect()
}

fn can_pick_all(app: &App) -> Result<(), Reason> {
    filled_group(app)?;
    let layers = open_layers(app);
    when(!layers.is_empty(), "no_layers_to_select")?;
    when(layers != app.session.picked, "already_selected")
}

impl App {
    pub fn is_solo(&self) -> bool {
        !self.session.timeline.solo.layers.is_empty()
    }

    /// Only these, or everything again when it is none. What is hidden by it is let go of.
    pub fn solo(&mut self, layers: BTreeSet<LayerId>) {
        self.session.timeline.solo.layers = layers;
        self.session.timeline.solo_groups.clear();
        self.let_go_of_hidden();
    }

    /// Exactly the layers of a group, or everything again when it is alone already. `more` = beside the groups that
    /// are on.
    pub fn solo_group(&mut self, group: GroupId, more: bool) {
        let on = &mut self.session.timeline.solo_groups;
        let was = on.contains(&group);
        if more {
            if !on.remove(&group) {
                on.insert(group);
            }
        } else {
            let only = was && on.len() == 1;
            on.clear();
            if !only {
                on.insert(group);
            }
        }
        self.session.timeline.group = Some(group);
        self.follow_groups();
        if self.session.timeline.solo_groups.is_empty() {
            self.solo(BTreeSet::new());
        }
    }

    /// Picks clips he just made. While some are alone, the new ones are among them, so he never works on what he does
    /// not see. Groups stay as they are.
    pub fn pick_new(&mut self, made: impl IntoIterator<Item = LayerId>) {
        self.pick(made);
        self.solo_with(self.session.picked.clone());
        self.let_go_of_hidden();
    }

    /// While some layers are alone, these new ones are too.
    pub(crate) fn solo_with(&mut self, made: impl IntoIterator<Item = LayerId>) {
        if self.is_solo() && self.session.timeline.solo_groups.is_empty() {
            self.session.timeline.solo.layers.extend(made);
        }
    }

    /// While groups are alone, a change of them shows at once. One that is empty now is not alone any more.
    pub(crate) fn follow_groups(&mut self) {
        let Some(comp) = self.comp().cloned() else { return };
        if self.session.timeline.solo_groups.is_empty() {
            return;
        }
        let solo = &mut self.session.timeline.solo_groups;
        let on =
            comp.groups.iter().filter(|g| solo.contains(&g.id) && g.layers.iter().any(|l| comp.layer(*l).is_some()));
        let on: Vec<_> = on.collect();
        *solo = on.iter().map(|g| g.id).collect();
        self.session.timeline.solo.layers = on.iter().flat_map(|g| g.layers.iter().copied()).collect();
        self.let_go_of_hidden();
    }

    fn let_go_of_hidden(&mut self) {
        let solo = self.session.timeline.solo.layers.clone();
        if solo.is_empty() || self.session.picked.is_subset(&solo) {
            return;
        }
        let active = self.session.active.filter(|a| solo.contains(a));
        self.pick(self.session.picked.intersection(&solo).copied().collect::<Vec<_>>());
        self.session.active = active.or(self.session.active);
    }

    /// A new group of these, which is the one in use from now on.
    pub fn group_layers(&mut self, layers: &[LayerId]) -> Result<(), EditError> {
        let Some(comp) = self.session.comp else { return Ok(()) };
        let group = self.store.edit("layer.group_new", self.place(), |e| e.add_group(comp, layers.to_vec()))?;
        self.session.timeline.group = Some(group);
        show_side(self, SideTab::Groups)
    }

    /// Adds layers to the group in use; with several groups alone, to the one last clicked.
    pub fn add_to_group(&mut self, layers: &[LayerId]) -> Result<(), EditError> {
        let Some(group) = self.session.timeline.group else { return Ok(()) };
        self.store.edit("layer.group_add", self.place(), |e| {
            let own = &mut e.group(group)?.layers;
            let new: Vec<_> = layers.iter().copied().filter(|l| !own.contains(l)).collect();
            own.extend(new);
            Ok(())
        })?;
        self.follow_groups();
        Ok(())
    }

    pub fn take_from_group(&mut self, group: GroupId, layers: &[LayerId]) -> Result<(), EditError> {
        self.store.edit("layer.group_remove", self.place(), |e| {
            e.group(group)?.layers.retain(|l| !layers.contains(l));
            Ok(())
        })?;
        self.follow_groups();
        Ok(())
    }

    /// Puts a group at another place in the list, `at` counted among the others.
    pub fn reorder_group(&mut self, group: GroupId, at: usize) -> Result<(), EditError> {
        let Some(comp) = self.session.comp else { return Ok(()) };
        self.store.edit("step.sort_groups", self.place(), |e| {
            let groups = &mut e.comp(comp)?.groups;
            let from = groups.iter().position(|g| g.id == group).ok_or(EditError::Missing("the group"))?;
            let moved = groups.remove(from);
            groups.insert(at.min(groups.len()), moved);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    fn three() -> (App, Registry, Vec<LayerId>) {
        let (mut app, registry) = (App::default(), Registry::default());
        for _ in 0..3 {
            registry.run("layer.new_solid", &mut app).unwrap();
        }
        let layers = app.comp().unwrap().layers().map(|l| l.id).collect();
        (app, registry, layers)
    }

    #[test]
    fn solo_shows_what_is_picked_and_lets_go_of_the_rest() {
        let (mut app, registry, l) = three();
        app.pick([l[0], l[1]]);
        registry.run("layer.solo", &mut app).unwrap();
        assert_eq!((app.is_listed(l[0]), app.is_listed(l[2])), (true, false));
        assert!(app.solo_in_viewer().is_some());
        registry.run("layer.solo_viewer", &mut app).unwrap();
        assert!(app.solo_in_viewer().is_none());
        registry.run("layer.solo", &mut app).unwrap();
        assert!(app.is_listed(l[2]), "the same ones again: off");
        registry.run("layer.solo", &mut app).unwrap();
        app.pick([l[0]]);
        registry.run("layer.solo", &mut app).unwrap();
        assert!(!app.is_solo(), "one of them: off too");
        registry.run("layer.solo", &mut app).unwrap();
        app.pick([]);
        registry.run("layer.solo", &mut app).unwrap();
        assert!(!app.is_solo(), "with nothing picked as well");
    }

    #[test]
    fn what_he_makes_while_some_are_alone_is_seen() {
        let (mut app, registry, l) = three();
        app.pick([l[0]]);
        registry.run("layer.solo", &mut app).unwrap();
        app.go_to(app_time::Frame(20));
        for id in ["layer.split", "layer.duplicate", "layer.copy", "layer.paste", "layer.new_solid"] {
            registry.run(id, &mut app).unwrap();
            assert!(app.selected().iter().all(|l| app.is_listed(l.id)) && !app.selected().is_empty(), "{id}");
        }
        assert!(!app.is_listed(l[1]));
    }

    #[test]
    fn a_group_that_is_emptied_is_not_alone_any_more() {
        let (mut app, _, l) = three();
        app.group_layers(&[l[0]]).unwrap();
        let group = app.session.timeline.group.unwrap();
        app.solo_group(group, false);
        app.take_from_group(group, &[l[0]]).unwrap();
        assert!(!app.is_solo() && app.session.timeline.solo_groups.is_empty());
        app.add_to_group(&[l[1]]).unwrap();
        assert!(app.is_listed(l[2]));
    }

    #[test]
    fn a_group_is_alone_until_it_is_clicked_again_and_a_change_shows_at_once() {
        let (mut app, registry, l) = three();
        app.group_layers(&[l[0]]).unwrap();
        let first = app.session.timeline.group.unwrap();
        app.group_layers(&[l[1]]).unwrap();
        let second = app.session.timeline.group.unwrap();
        app.solo_group(first, false);
        assert_eq!(app.session.timeline.solo.layers, [l[0]].into());
        app.solo_group(second, true);
        assert_eq!(app.session.timeline.solo.layers, [l[0], l[1]].into());
        app.add_to_group(&[l[2]]).unwrap();
        assert_eq!(app.session.timeline.solo.layers.len(), 3);
        app.solo_group(second, false);
        assert_eq!(app.session.timeline.solo.layers, [l[1], l[2]].into());
        app.solo_group(second, false);
        assert!(!app.is_solo());
        registry.run("layer.group_delete", &mut app).unwrap();
        assert_eq!(app.comp().unwrap().groups.len(), 1);
        assert_eq!(registry.why_not("layer.group_solo", &app), Some(Reason("no_group_selected")));
    }

    #[test]
    fn a_deleted_group_that_was_alone_shows_everything_again() {
        let (mut app, registry, l) = three();
        app.group_layers(&[l[0]]).unwrap();
        app.solo_group(app.session.timeline.group.unwrap(), false);
        registry.run("layer.group_delete", &mut app).unwrap();
        assert!(!app.is_solo());
    }
}
