//! Groups: made of picked nodes, opened up again, and nodes that go in and out of one.

use super::{a_graph, a_node};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use app_project::graph::kind;
use app_project::{Edit, EditError, GraphId, ItemId, Name, Thing};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn commands() -> Vec<Command> {
    let on = |id: &str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    vec![
        on("nodes.group", can_group, |app| {
            let Some(picked) = Picked::of(app) else { return Ok(()) };
            let group = app.store.edit("nodes.group", app.place(), |e| picked.group(e))?;
            app.pick_nodes([group]);
            Ok(())
        }),
        on(
            "nodes.ungroup",
            |a| a_node(a, |k| k == kind::GROUP),
            |app| {
                let Some(picked) = Picked::of(app) else { return Ok(()) };
                let inside = app.store.edit("nodes.ungroup", app.place(), |e| {
                    let mut inside = BTreeSet::new();
                    for group in &picked.groups {
                        inside.extend(e.ungroup(picked.graph, *group)?);
                    }
                    Ok(inside)
                })?;
                app.pick_nodes(inside);
                Ok(())
            },
        ),
        on("nodes.insert_group", can_insert, |app| {
            let Some(picked) = Picked::of(app) else { return Ok(()) };
            app.store.edit("nodes.insert_group", app.place(), |e| picked.insert(e))?;
            app.pick_nodes(picked.groups.last().copied());
            Ok(())
        }),
        on("nodes.separate", can_separate, separate),
        on(
            "nodes.rename_group",
            |a| {
                let group = to_name(a).ok_or(Reason("no_group"))?;
                when(!a.is_locked_graph(group), "linked")
            },
            |app| {
                app.requests.extend(to_name(app).map(|g| ViewRequest::Rename(Thing::Graph(g))));
                Ok(())
            },
        ),
    ]
}

/// The picked nodes, and how wide each is on the canvas.
struct Picked {
    graph: GraphId,
    /// All that can go into a group.
    nodes: BTreeSet<ItemId>,
    /// The groups among them.
    groups: Vec<ItemId>,
    widths: BTreeMap<ItemId, f64>,
}

impl Picked {
    fn of(app: &App) -> Option<Self> {
        let board = app.board()?;
        let picked = app.picked_nodes();
        let framed = board.with_framed(&picked.iter().map(|n| n.id).collect());
        let is_end = |n: &ItemId| board.graph.is_kind(*n, kind::IN) || board.graph.is_kind(*n, kind::OUT);
        Some(Self {
            graph: board.graph.id,
            nodes: framed.into_iter().filter(|n| !is_end(n)).collect(),
            groups: picked.iter().filter(|n| n.kind.as_str() == kind::GROUP).map(|n| n.id).collect(),
            widths: board.shapes.iter().map(|(n, s)| (*n, s.size[0])).collect(),
        })
    }

    fn width(&self, node: ItemId) -> f64 {
        self.widths.get(&node).copied().unwrap_or(super::shape::WIDTH)
    }

    fn group(&self, e: &mut Edit<'_>) -> Result<ItemId, EditError> {
        let name = Name::next("node_group", e.project().graphs().map(|g| &g.name));
        e.make_group(self.graph, &self.nodes, name, &|n| self.width(n))
    }

    /// The others go into the group that was picked.
    fn insert(&self, e: &mut Edit<'_>) -> Result<(), EditError> {
        let group = self.groups.last().copied().ok_or(EditError::Missing("the group"))?;
        let nodes = self.nodes.iter().copied().filter(|n| *n != group).collect();
        e.insert_into_group(self.graph, group, &nodes, &|n| self.width(n))
    }
}

/// It is tried on the side: what the project refuses is grey.
fn tried<T>(app: &App, change: impl FnOnce(&Picked, &mut Edit<'_>) -> Result<T, EditError>) -> Result<(), Reason> {
    let picked = Picked::of(app).ok_or(Reason("no_nodes"))?;
    match app.store.would(|e| change(&picked, e)) {
        Ok(_) => Ok(()),
        Err(EditError::Locked) => Err(Reason("locked")),
        Err(_) => Err(Reason("nodes_between")),
    }
}

fn can_go(kind: &str) -> bool {
    !matches!(kind, kind::IN | kind::OUT)
}

fn can_group(app: &App) -> Result<(), Reason> {
    a_node(app, can_go)?;
    tried(app, |p, e| p.group(e))
}

fn can_insert(app: &App) -> Result<(), Reason> {
    a_node(app, can_go)?;
    let picked = Picked::of(app).ok_or(Reason("no_nodes"))?;
    when(!picked.groups.is_empty() && picked.nodes.len() > 1, "nodes_and_a_group")?;
    tried(app, |p, e| p.insert(e))
}

fn can_separate(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    when(app.open_graph().is_some_and(|g| g.is_group()), "not_in_a_group")?;
    a_node(app, can_go)?;
    tried(app, |p, e| e.separate(p.graph, &p.nodes, &|n| p.width(n)))
}

/// He comes out of the group with them.
fn separate(app: &mut App) -> Result<(), EditError> {
    let Some((picked, shown)) = Picked::of(app).zip(app.shown_graph()) else { return Ok(()) };
    let out = app
        .store
        .edit("nodes.separate", app.place(), |e| e.separate(picked.graph, &picked.nodes, &|n| picked.width(n)))?;
    let from = shown.path.last().copied();
    app.leave_group(shown.path.len().saturating_sub(1));
    app.pick_nodes(from.and_then(|n| out.get(&n).cloned()).unwrap_or_default());
    Ok(())
}

/// The picked group, else the open one.
fn to_name(app: &App) -> Option<GraphId> {
    let project = app.store.project();
    let picked = app.picked_nodes().into_iter().find(|n| n.kind.as_str() == kind::GROUP);
    let open = app.open_graph().filter(|g| g.is_group()).map(|g| g.id);
    picked.and_then(|n| project.graph_of(n)).or(open)
}
