//! What goes between a project and his library: kept as something new or over what is there, linked or his own, and newer
//! versions, that only ever come in when he asks.

use super::{NodesRequest, library};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use app_project::graph::kind;
use app_project::{Edit, EditError, GraphId};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) fn commands() -> Vec<Command> {
    let on = |id: &str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    vec![
        on("nodes.library_save", can_keep, |app| {
            let Some(graph) = meant(app).into_iter().next() else { return Ok(()) };
            app.keep_graph(graph, true)
        }),
        on("nodes.library_update", can_keep_over, |app| {
            let Some(graph) = meant(app).into_iter().next() else { return Ok(()) };
            app.keep_graph(graph, false)
        }),
        on(
            "nodes.library_remove",
            |a| when(!a.library.is_empty(), "library_empty"),
            |app| {
                app.requests.push(ViewRequest::Nodes(app.session.nodes.panel(), NodesRequest::TakeFromLibrary));
                Ok(())
            },
        ),
        Command::new("nodes.make_own", Need::Check(can_make_own), ActsOn::AllUsers, |app| {
            let linked = linked_ones(app);
            app.store.edit("nodes.make_own", app.place(), |e| linked.iter().try_for_each(|g| e.link_asset(*g, false)))
        }),
        Command::new("nodes.update_linked", Need::Check(can_update), ActsOn::AllUsers, |app| {
            let old = with_newer(app, meant(app));
            app.update_linked("nodes.update_linked", &old)
        }),
        Command::new("nodes.update_all_linked", Need::Check(can_update_all), ActsOn::AllUsers, |app| {
            let old = app.outdated();
            app.update_linked("nodes.update_all_linked", &old)
        }),
    ]
}

/// The graphs of the picked groups, else the one that is open.
fn meant(app: &App) -> Vec<GraphId> {
    let project = app.store.project();
    let picked = app.picked_nodes().into_iter().filter(|n| n.kind.as_str() == kind::GROUP);
    let mut graphs: Vec<GraphId> = picked.filter_map(|n| project.graph_of(n)).collect();
    if graphs.is_empty() {
        graphs.extend(app.shown_graph().map(|s| s.graph));
    }
    graphs.sort_unstable();
    graphs.dedup();
    graphs
}

fn linked_ones(app: &App) -> Vec<GraphId> {
    let is_linked =
        |g: &GraphId| app.store.project().graph(*g).and_then(|g| g.asset.as_ref()).is_some_and(|a| a.linked);
    meant(app).into_iter().filter(is_linked).collect()
}

fn with_newer(app: &App, graphs: Vec<GraphId>) -> Vec<GraphId> {
    graphs.into_iter().filter(|g| app.has_newer(*g)).collect()
}

/// What can be kept: one graph, that is his own. What makes files is kept as a group, for it is one that he can put
/// between his comps.
fn one_of_his_own(app: &App) -> Result<GraphId, Reason> {
    let graphs = meant(app);
    let [graph] = graphs.as_slice() else {
        return Err(Reason(if graphs.is_empty() { "no_nodes" } else { "select_one_group" }));
    };
    let home = app.store.project().graph(*graph).ok_or(Reason("no_nodes"))?;
    when(!home.makes_files || home.is_group(), "group_first")?;
    when(!app.is_locked_graph(*graph), "linked")?;
    Ok(*graph)
}

/// Not the same twice: what is there already is told.
fn can_keep(app: &App) -> Result<(), Reason> {
    let graph = one_of_his_own(app)?;
    when(!is_as_kept(app, graph), "not_changed")
}

fn can_keep_over(app: &App) -> Result<(), Reason> {
    let graph = one_of_his_own(app)?;
    let asset = app.store.project().graph(graph).and_then(|g| g.asset.as_ref());
    when(asset.is_some_and(|a| app.library.get(&a.number).is_some()), "not_in_library")?;
    when(!is_as_kept(app, graph), "not_changed")
}

fn is_as_kept(app: &App, graph: GraphId) -> bool {
    let project = app.store.project();
    let Some(link) = project.graph(graph).and_then(|g| g.asset.as_ref()) else { return false };
    let Some(kept) = app.library.get(&link.number) else { return false };
    library::pack(project, graph, &link.number, &kept.version())
        .is_ok_and(|now| now.project.same_content(&kept.project))
}

fn can_make_own(app: &App) -> Result<(), Reason> {
    when(!meant(app).is_empty(), "no_nodes")?;
    when(!linked_ones(app).is_empty(), "not_from_library")
}

fn can_update(app: &App) -> Result<(), Reason> {
    can_make_own(app)?;
    let old = with_newer(app, meant(app));
    when(!old.is_empty(), "is_newest")
}

fn can_update_all(app: &App) -> Result<(), Reason> {
    when(!app.outdated().is_empty(), "is_newest")
}

impl App {
    /// It is as the library has it, or lies in something that is.
    pub fn is_locked_graph(&self, graph: GraphId) -> bool {
        self.store.project().linked_graphs().contains(&graph)
    }

    /// The library has a newer version of this one, that is linked.
    pub fn has_newer(&self, graph: GraphId) -> bool {
        self.store.project().graph(graph).is_some_and(|g| self.library.newer(g).is_some())
    }

    /// He goes on with this one himself: it is his own from now on, also what it lies in.
    pub fn make_own(&mut self, graph: GraphId) -> Result<(), EditError> {
        let project = self.store.project();
        let is_linked = |g: &GraphId| project.graph(*g).and_then(|g| g.asset.as_ref()).is_some_and(|a| a.linked);
        let path = self.shown_graph().map(|s| s.path).unwrap_or_default();
        let around = path.iter().filter_map(|n| project.graph_of(project.item(*n)?));
        let all: BTreeSet<GraphId> = around.chain([graph]).filter(is_linked).collect();
        self.store.edit("nodes.make_own", self.place(), |e| all.iter().try_for_each(|g| e.link_asset(*g, false)))
    }

    /// All in the project that the library has a newer version of.
    pub fn outdated(&self) -> Vec<GraphId> {
        with_newer(self, self.store.project().graphs().map(|g| g.id).collect())
    }

    /// The newest version of these, in one step. His values on them stay.
    pub fn update_linked(&mut self, step: &'static str, graphs: &[GraphId]) -> Result<(), EditError> {
        let library = self.library.clone();
        self.store.edit(step, self.place(), |e: &mut Edit<'_>| {
            for graph in graphs {
                // One that lay in another that has just become new may be gone.
                let Some(home) = e.project().graph(*graph).cloned() else { continue };
                if let Some((number, kept)) = library.newer(&home) {
                    e.update_asset(*graph, &kept.project, kept.graph, kept.link(number, true))?;
                }
            }
            Ok(())
        })
    }

    /// Into the library: as something `new`, or as the next version of what it is from.
    pub fn keep_graph(&mut self, graph: GraphId, new: bool) -> Result<(), EditError> {
        let known = self.store.project().graph(graph).and_then(|g| g.asset.clone()).filter(|_| !new);
        let number = known.map_or_else(|| self.library.free_number(), |a| a.number);
        let before = self.library.get(&number).map(library::Kept::version).unwrap_or_default();
        let version = library::next_version(&before);
        let kept = library::pack(self.store.project(), graph, &number, &version)?;
        let link = kept.link(&number, false);
        self.store.edit("nodes.library_save", self.place(), |e| {
            e.graph(graph)?.asset = Some(link);
            Ok(())
        })?;
        self.library.put(Arc::clone(&number), kept);
        Ok(())
    }
}
