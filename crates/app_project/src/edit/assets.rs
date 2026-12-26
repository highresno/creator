//! Things from his library that are linked: they are as the library has them, and locked here until he takes them as his
//! own. A newer version comes in when he asks for it, never by itself.

use super::Edit;
use super::nodes::inside_first;
use crate::graph::AssetLink;
use crate::{EditError, Graph, GraphId, Home, Project, Thing};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Project {
    /// The graphs that can not be changed: those that are linked, and all the groups inside them.
    pub fn linked_graphs(&self) -> BTreeSet<GraphId> {
        let linked = self.graphs().filter(|g| g.asset.as_ref().is_some_and(|a| a.linked));
        linked.flat_map(|g| inside_first(self, g.id)).collect()
    }
}

impl Edit<'_> {
    /// A graph from the library, with what ties it to there.
    pub fn bring_asset(&mut self, from: &Project, graph: GraphId, link: AssetLink) -> Result<GraphId, EditError> {
        let new = self.bring_graph(from, graph)?;
        self.graph(new)?.asset = Some(link);
        Ok(new)
    }

    /// Linked, or his own to change. It remembers where it is from.
    pub fn link_asset(&mut self, graph: GraphId, linked: bool) -> Result<(), EditError> {
        let link = self.graph(graph)?.asset.as_mut().ok_or(EditError::Missing("what it is linked to"))?;
        link.linked = linked;
        Ok(())
    }

    /// Another version in the place of the one that is here. Who uses it keeps the values he has given it: they go by
    /// the keys of its inputs, which are the same in every version.
    pub fn update_asset(
        &mut self,
        graph: GraphId,
        from: &Project,
        source: GraphId,
        link: AssetLink,
    ) -> Result<(), EditError> {
        let inside: Vec<GraphId> = inside_first(self.project, graph).into_iter().filter(|g| *g != graph).collect();
        let old = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
        let nodes: Vec<Thing> = old.nodes().iter().map(|n| Thing::Item(n.id)).collect();
        let name = from.graph(source).ok_or(EditError::Missing("the graph"))?.name.clone();
        self.updated.insert(graph);
        self.updated.extend(inside.iter().copied());
        self.remove(&nodes, Frame(0))?;
        let new = self.bring_graph(from, source)?;
        let new = self.project.graphs.remove(&new).ok_or(EditError::Missing("the graph"))?;
        for (_, item) in new.items.all() {
            self.file(item.id, Home::Holder(Thing::Graph(graph)));
        }
        let new = Graph { id: graph, name, asset: Some(link), ..Graph::clone(&new) };
        self.project.graphs.insert(graph, Arc::new(new));
        // From the outside in: what only the old version used goes with it.
        for old in inside.into_iter().rev() {
            if self.project.users(old).is_empty() && self.project.graph(old).is_some_and(|g| g.asset.is_none()) {
                self.remove(&[Thing::Graph(old)], Frame(0))?;
            }
        }
        Ok(())
    }
}

/// What is linked is never changed here, whoever asks. It can go as a whole, become his own, or get another version.
pub(crate) fn linked_are_left_alone(
    before: &Project,
    after: &Project,
    updated: &BTreeSet<GraphId>,
) -> Result<(), EditError> {
    let changed = before.graphs().filter(|g| after.graph(g.id).is_some_and(|new| !Arc::ptr_eq(g, new) && *g != new));
    let changed: Vec<GraphId> = changed.map(|g| g.id).filter(|g| !updated.contains(g)).collect();
    if changed.is_empty() {
        return Ok(());
    }
    let (was, is) = (before.linked_graphs(), after.linked_graphs());
    if changed.iter().any(|g| was.contains(g) && is.contains(g)) { Err(EditError::Linked) } else { Ok(()) }
}
