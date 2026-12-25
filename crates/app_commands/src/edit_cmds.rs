//! Undo, redo and what is picked.

use crate::keys::Panel;
use crate::needs::{Reason, when};
use crate::timeline::layer_props;
use crate::{ActsOn, App, Command, Need, Notice};
use app_project::{LayerId, Place, Project, Step, Store};
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("edit.undo", Need::Undo, ActsOn::NotLayers, |app| {
            let name = app.store.next_undo().map(words_of);
            step(app, app_project::Store::undo);
            app.tell_step("message.undid", name);
            Ok(())
        }),
        Command::new("edit.redo", Need::Redo, ActsOn::NotLayers, |app| {
            let name = app.store.next_redo().map(words_of);
            step(app, app_project::Store::redo);
            app.tell_step("message.redid", name);
            Ok(())
        }),
        Command::new("edit.deselect", Need::Check(something_picked), ActsOn::NotLayers, |app| {
            if app.panel != Some(Panel::Media) {
                app.pick([]);
            } else if app.is_search_new() {
                app.clear_media_search();
            } else {
                app.session.media.pick([]);
            }
            Ok(())
        }),
        Command::new("layer.select_all", Need::Check(something_unpicked), ActsOn::NotLayers, |app| {
            let all = open_layers(app);
            app.pick(all);
            Ok(())
        }),
    ]
}

/// What changed is always on screen: undo opens the comp it happened in, and the graph if that is what changed. Layers
/// and parts that come back are picked, as they were when he deleted them.
fn step(app: &mut App, go: fn(&mut Store) -> Option<Place>) {
    let before = Arc::clone(app.store.project());
    let place = go(&mut app.store);
    app.show_after_undo(place);
    let was_there = app.comp().filter(|c| before.comp(c.id).is_some());
    let back: Vec<_> = was_there.into_iter().flat_map(|c| c.layers()).map(|l| l.id).collect();
    let back: Vec<_> = back.into_iter().filter(|l| before.layer(*l).is_none()).collect();
    if back.is_empty() {
        let layers = app.targets().into_iter().filter_map(|l| app.store.project().layer(l));
        let parts = layers.flat_map(|l| l.items.all()).map(|(_, part)| part.id);
        let back: BTreeSet<_> = parts.filter(|part| before.holder(*part).is_none()).collect();
        if back.is_empty() {
            pick_signs_back(app, &before);
        } else {
            app.session.parts = back;
        }
    } else {
        app.pick(back);
    }
    let graph = place.and_then(|p| p.graph);
    if let Some(graph) = graph.filter(|g| app.store.project().graph(*g) != before.graph(*g)) {
        app.reveal_graph(graph);
    }
}

/// Keyframes and markers that came back are picked again, so the next X is about them and not about their clips.
fn pick_signs_back(app: &mut App, before: &Project) {
    let Some((comp, was)) = app.comp().and_then(|c| Some((Arc::clone(c), before.comp(c.id)?))) else { return };
    let mut keys = BTreeSet::new();
    let mut markers: BTreeSet<_> = comp.markers.iter().map(|m| m.id).collect();
    was.markers.iter().for_each(|m| _ = markers.remove(&m.id));
    let mut on = BTreeSet::new();
    for layer in comp.layers() {
        // What did not change is the same thing in memory.
        let Some(old) = was.layer(layer.id).filter(|old| !Arc::ptr_eq(old, layer)) else { continue };
        let old_keys: BTreeSet<_> = layer_props(old).flat_map(|(_, p)| &p.keys).map(|k| k.id).collect();
        let new: Vec<_> = layer_props(layer).flat_map(|(_, p)| &p.keys).map(|k| k.id).collect();
        let new: Vec<_> = new.into_iter().filter(|k| !old_keys.contains(k)).collect();
        if !new.is_empty() {
            on.insert(layer.id);
            keys.extend(new);
        }
        markers.extend(layer.markers.iter().map(|m| m.id).filter(|m| old.markers.iter().all(|o| o.id != *m)));
    }
    if !on.is_empty() {
        let active = app.session.active;
        app.pick(app.session.picked.union(&on).copied().collect::<Vec<_>>());
        app.session.active = active.or(app.session.active);
        app.session.keys = keys;
    }
    if !markers.is_empty() {
        app.session.timeline.markers = markers;
    }
}

/// What a step is called: what he asked an AI for, or what he did himself.
fn words_of(step: &Step) -> String {
    let own = || app_labels::inside(app_labels::step(step.name));
    step.request.as_ref().map_or_else(own, |r| r.name.to_string())
}

impl App {
    /// It may have happened where he does not look.
    fn tell_step(&mut self, label: &'static str, name: Option<String>) {
        self.notices.push(Notice::done(label, name.unwrap_or_default()));
    }

    /// Opens the comp where something was taken back or done again.
    pub(crate) fn show_after_undo(&mut self, place: Option<Place>) {
        let there = |comp: &app_project::CompId| self.store.project().comp(*comp).is_some();
        let comp = place.and_then(|p| p.comp).filter(there);
        if let Some(comp) = comp {
            self.open_comp(comp);
        }
        // The open comp itself may be what was taken back.
        if self.comp().is_none() {
            self.session.comp = None;
            if let Some(other) = self.open_comps().last() {
                self.open_comp(*other);
            }
        }
        self.tidy_timeline();
    }
}

fn something_picked(app: &App) -> Result<(), Reason> {
    if app.panel == Some(Panel::Media) {
        return when(app.is_search_new() || !app.picked_media().is_empty(), "nothing_selected");
    }
    let (session, timeline) = (&app.session, &app.session.timeline);
    let nothing = session.picked.is_empty() && session.keys.is_empty() && session.view.picked_guide.is_none();
    when(!(nothing && timeline.markers.is_empty() && timeline.tracks.is_empty()), "nothing_selected")
}

fn something_unpicked(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    let all = open_layers(app);
    when(!all.is_empty(), "locked")?;
    when(!all.is_subset(&app.session.picked), "already_selected")
}

/// All that a click could pick.
fn open_layers(app: &App) -> BTreeSet<LayerId> {
    let Some(comp) = app.comp() else { return BTreeSet::new() };
    comp.layers().filter(|l| app.can_pick(comp, l)).map(|l| l.id).collect()
}
