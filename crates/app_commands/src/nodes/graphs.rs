//! Whole graphs: new ones, which one a layer uses, and the library.

use super::adding::{can_change_inputs, use_graph};
use super::{NodesRequest, a_graph, library, not_in_render};
use crate::keys::Panel;
use crate::needs::when;
use crate::{ActsOn, App, Command, LayoutRequest, Need, Reason, ViewRequest};
use app_project::graph::kind;
use app_project::schema::GRAPH_EFFECT;
use app_project::{Edit, EditError, Family, GraphId, ItemId, LayerId, Name, Project, Thing};
use app_time::Fps;
use std::sync::Arc;

fn can_open(app: &App) -> Result<(), Reason> {
    when(!app.layout.is_seen(Panel::Nodes), "already_shown")
}

pub(super) fn commands() -> Vec<Command> {
    let on = |id: &str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    vec![
        Command::new("nodes.new_graph", Need::Check(can_make), ActsOn::AllSelected, |app| {
            let fps = rate(app);
            app.use_nodes("nodes.new_graph", on_empty, None, |e| new_graph(e, fps))
        }),
        Command::new("nodes.duplicate_graph", Need::Check(own_graph), ActsOn::AllSelected, |app| {
            app.copy_graph_of(None)
        }),
        Command::new("nodes.delete_graph", Need::Check(can_change_inputs), ActsOn::AllUsers, |app| {
            let Some(shown) = app.shown_graph() else { return Ok(()) };
            app.delete_graph(shown.graph)
        }),
        on("nodes.rename_graph", a_graph, |app| {
            let shown = app.shown_graph().map(|s| ViewRequest::Rename(Thing::Graph(s.graph)));
            app.requests.extend(shown);
            Ok(())
        }),
        on("nodes.pin", can_pin, |app| {
            let shown = app.shown_graph().map(|s| s.graph);
            let view = &mut *app.session.nodes;
            view.pinned = if view.pinned.is_some() { None } else { shown };
            view.path.clear();
            Ok(())
        }),
        Command::new("nodes.open_panel", Need::Check(can_open), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::Layout(LayoutRequest::Show(Panel::Nodes)));
            Ok(())
        }),
        on("nodes.library_save", can_keep, keep),
        on(
            "nodes.library_remove",
            |a| when(!a.library.is_empty(), "library_empty"),
            |app| {
                app.requests.push(ViewRequest::Nodes(app.session.nodes.panel(), NodesRequest::TakeFromLibrary));
                Ok(())
            },
        ),
    ]
}

fn rate(app: &App) -> Fps {
    app.comp().map_or(crate::add_cmds::USUAL.1, |c| c.fps)
}

pub(super) fn new_graph(e: &mut Edit<'_>, fps: Fps) -> Result<GraphId, EditError> {
    let name = Name::next("graph", e.project().graphs().map(|g| &g.name));
    e.new_graph(name, fps)
}

/// Not when all he picked is locked.
fn can_make(app: &App) -> Result<(), Reason> {
    if app.selected().is_empty() {
        return Ok(());
    }
    when(!app.targets().is_empty(), "locked")?;
    when(!app.with_picture().is_empty(), "no_picture")
}

fn own_graph(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    when(app.open_graph().is_some_and(|g| !g.is_group()), "is_a_group")?;
    let is_used = app.shown_graph().is_some_and(|s| s.effect.is_some());
    when(!is_used || !app.targets().is_empty(), "locked")
}

fn can_pin(app: &App) -> Result<(), Reason> {
    not_in_render(app)?;
    when(app.session.nodes.pinned.is_some() || app.shown_graph().is_some(), "no_nodes")
}

/// The nodes effects a graph goes on: `lead` or the open one of the active layer, and the first of each other picked
/// layer.
fn effects(app: &App, project: &Project, lead: Option<ItemId>) -> Vec<(LayerId, Option<ItemId>)> {
    let lead = lead.or_else(|| app.nodes_effect().map(|e| e.id));
    let own = |layer: LayerId| {
        let effects = project.layer(layer).map_or(&[][..], |l| l.items.of(Family::Effect));
        let is_nodes = |i: &&app_project::Item| i.kind.as_str() == GRAPH_EFFECT;
        let led = effects.iter().find(|i| Some(i.id) == lead);
        let picked = led.or_else(|| effects.iter().filter(is_nodes).find(|i| app.session.parts.contains(&i.id)));
        picked.or_else(|| effects.iter().find(is_nodes)).map(|i| i.id)
    };
    app.with_picture().into_iter().map(|l| (l, own(l))).collect()
}

/// Which effects get the graph. The other layers get a new effect.
type Takes = fn(&Project, ItemId) -> bool;

/// Something new never takes the place of what he has made.
fn on_empty(project: &Project, effect: ItemId) -> bool {
    project.item(effect).is_some_and(|i| project.graph_of(i).is_none())
}

fn on_any(_: &Project, _: ItemId) -> bool {
    true
}

impl App {
    /// Another graph for the picked layers, or a new one that `make` gives. Without layers it is only open. All of it is
    /// one step.
    fn use_nodes(
        &mut self,
        step: &'static str,
        takes: Takes,
        lead: Option<ItemId>,
        make: impl FnOnce(&mut Edit<'_>) -> Result<GraphId, EditError>,
    ) -> Result<(), EditError> {
        let project = Arc::clone(self.store.project());
        let all = effects(self, &project, lead).into_iter();
        let on = all.map(|(l, e)| (l, e.filter(|e| takes(&project, *e))));
        // Sound has nothing for nodes to work on.
        let can = |l: LayerId| project.layer(l).is_some_and(|l| l.kind.has_picture());
        let on: Vec<_> = on.filter(|(layer, effect)| effect.is_some() || can(*layer)).collect();
        if on.is_empty() && lead.is_some() {
            return Err(EditError::Locked);
        }
        let mut new = Vec::new();
        let graph = self.store.edit(step, self.place(), |e| {
            let graph = make(e)?;
            for (layer, effect) in on {
                let effect = match effect {
                    Some(effect) => effect,
                    None => {
                        let effect = e.add_item(Thing::Layer(layer), Family::Effect, GRAPH_EFFECT)?;
                        new.push(effect);
                        effect
                    }
                };
                use_graph(e, effect, graph)?;
            }
            Ok(graph)
        })?;
        if !new.is_empty() {
            self.session.parts = new.into_iter().chain(lead).collect();
        }
        // It is about layers, also when he found it from Render. What he keeps open stays open when he chooses in
        // another panel.
        let was = self.session.nodes.turn_to(None);
        if lead.is_none() || self.session.nodes.pinned.is_none() {
            self.show_root(graph);
        }
        self.session.nodes.turn_to(Some(was));
        Ok(())
    }

    /// A new graph in the place of the one this effect uses, and on the other picked layers.
    pub fn new_graph_on(&mut self, effect: ItemId) -> Result<(), EditError> {
        let fps = rate(self);
        self.use_nodes("nodes.new_graph", on_any, Some(effect), |e| new_graph(e, fps))
    }

    /// He chose this one in the list of an effect, or (`None`) in the head of the panel. There a group is opened by
    /// itself, and a panel that is kept open only shows it; else it is what the picked layers use now.
    pub fn choose_graph(&mut self, graph: GraphId, of: Option<ItemId>) -> Result<(), EditError> {
        let is_group = self.store.project().graph(graph).is_some_and(|g| g.is_group());
        if self.only_opens(of, is_group) {
            self.show_root(graph);
            return Ok(());
        }
        self.use_nodes("step.use_graph", on_any, of, |_| Ok(graph))
    }

    fn only_opens(&self, of: Option<ItemId>, is_group: bool) -> bool {
        let view = &self.session.nodes;
        is_group || of.is_none() && (view.in_render() || view.pinned.is_some() || self.session.active.is_none())
    }

    /// From the library into this project.
    pub fn choose_kept(&mut self, number: &str, of: Option<ItemId>) -> Result<(), EditError> {
        let Some(kept) = self.library.get(number).cloned() else { return Ok(()) };
        if self.only_opens(of, kept.home().is_some_and(|g| g.is_group())) {
            let graph =
                self.store.edit("step.use_graph", self.place(), |e| e.bring_graph(&kept.project, kept.graph))?;
            self.show_root(graph);
            return Ok(());
        }
        self.use_nodes("step.use_graph", on_any, of, |e| e.bring_graph(&kept.project, kept.graph))
    }

    /// A graph like the one of this effect, or like the open one, for the picked layers alone. Also what a click on the
    /// number of users does.
    pub fn copy_graph_of(&mut self, of: Option<ItemId>) -> Result<(), EditError> {
        let project = Arc::clone(self.store.project());
        let shown = self.shown_graph();
        let (graph, is_used) = match of {
            Some(effect) => (project.item(effect).and_then(|i| project.graph_of(i)), true),
            None => (shown.as_ref().map(|s| s.graph), shown.is_some_and(|s| s.effect.is_some())),
        };
        let Some(graph) = graph else { return Ok(()) };
        let uses = |effect: &ItemId| project.item(*effect).is_some_and(|i| project.graph_of(i) == Some(graph));
        let on: Vec<ItemId> =
            effects(self, &project, of).into_iter().filter_map(|(_, effect)| effect).filter(uses).collect();
        if is_used && on.is_empty() {
            return Err(EditError::Locked);
        }
        let copy = self.store.edit("nodes.duplicate_graph", self.place(), |e| {
            let kind = match project.graph(graph) {
                Some(g) if g.is_group() => "node_group",
                Some(g) if g.makes_files => "render_setup",
                _ => "graph",
            };
            let name = Name::next(kind, e.project().graphs().map(|g| &g.name));
            let copy = e.copy_graph(&project, graph, name)?;
            on.iter().filter(|_| is_used).try_for_each(|effect| use_graph(e, *effect, copy))?;
            Ok(copy)
        })?;
        if of.is_none() || self.session.nodes.pinned.is_none() {
            self.show_root(copy);
        }
        Ok(())
    }

    /// A group for this node alone.
    pub fn copy_group_of(&mut self, node: ItemId) -> Result<(), EditError> {
        let project = Arc::clone(self.store.project());
        let Some(inner) = project.item(node).and_then(|n| project.graph_of(n)) else { return Ok(()) };
        self.store.edit("nodes.duplicate_graph", self.place(), |e| {
            let kind = if project.graph(inner).is_some_and(|g| g.is_group()) { "node_group" } else { "graph" };
            let name = Name::next(kind, e.project().graphs().map(|g| &g.name));
            let copy = e.copy_graph(&project, inner, name)?;
            use_graph(e, node, copy)
        })
    }

    /// Where it was a group its nodes take its place; layers lose the effect.
    pub fn delete_graph(&mut self, graph: GraphId) -> Result<(), EditError> {
        self.store.edit("nodes.delete_graph", self.place(), |e| e.delete_graph(graph))
    }
}

/// The one picked group, else what is open.
fn to_keep(app: &App) -> Option<GraphId> {
    let group = match app.picked_nodes().as_slice() {
        [one] if one.kind.as_str() == kind::GROUP => app.store.project().graph_of(one),
        _ => None,
    };
    group.or_else(|| app.shown_graph().map(|s| s.graph))
}

fn can_keep(app: &App) -> Result<(), Reason> {
    let graph = to_keep(app).ok_or(Reason("no_nodes"))?;
    when(app.store.project().graph(graph).is_some_and(|g| !g.makes_files), "not_in_render")?;
    let number = app.store.project().graph(graph).and_then(|g| g.library.clone());
    let kept = number.as_ref().and_then(|n| app.library.get(n));
    let now = number.as_ref().and_then(|n| library::pack(app.store.project(), graph, n).ok());
    let is_same = kept.zip(now).is_some_and(|(a, b)| a.project.same_content(&b.project));
    when(!is_same, "not_changed")
}

fn keep(app: &mut App) -> Result<(), EditError> {
    let Some(graph) = to_keep(app) else { return Ok(()) };
    app.keep_graph(graph)
}

impl App {
    /// Into the library, or over what is kept there of it.
    pub fn keep_graph(&mut self, graph: GraphId) -> Result<(), EditError> {
        let known = self.store.project().graph(graph).and_then(|g| g.library.clone());
        let number = known.clone().unwrap_or_else(|| self.library.free_number());
        let kept = library::pack(self.store.project(), graph, &number)?;
        if known.is_none() {
            self.store.edit("nodes.library_save", self.place(), |e| {
                e.graph(graph)?.library = Some(Arc::clone(&number));
                Ok(())
            })?;
        }
        self.library.put(number, kept);
        Ok(())
    }
}
