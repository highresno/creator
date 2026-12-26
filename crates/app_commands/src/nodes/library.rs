//! The graphs he keeps for all his projects. Each is a small project of its own, so its file is read and brought up to
//! date like any other. A graph remembers its number here, so keeping it again replaces what was kept.

use app_project::graph::AssetLink;
use app_project::{EditError, Graph, GraphId, Place, Project, Store};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Library(BTreeMap<Arc<str>, Kept>);

/// One graph, with the groups in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub project: Arc<Project>,
    pub graph: GraphId,
}

impl Kept {
    pub fn home(&self) -> Option<&Arc<Graph>> {
        self.project.graph(self.graph)
    }

    /// Another text each time it is kept again. Empty for those from before versions were counted.
    pub fn version(&self) -> Arc<str> {
        self.home().and_then(|g| g.asset.as_ref()).map(|a| Arc::clone(&a.version)).unwrap_or_default()
    }

    /// What ties a graph in a project to it.
    pub fn link(&self, number: &Arc<str>, linked: bool) -> AssetLink {
        AssetLink { number: Arc::clone(number), linked, version: self.version() }
    }

    pub fn name(&self) -> String {
        app_labels::thing(&self.project, app_project::Thing::Graph(self.graph))
    }
}

impl Library {
    /// From his files, by their number. What holds no such graph is left out.
    pub fn new(files: impl IntoIterator<Item = Arc<Project>>) -> Self {
        let kept = files.into_iter().filter_map(|project| {
            let (graph, number) = project.graphs().find_map(|g| Some((g.id, Arc::clone(&g.asset.as_ref()?.number))))?;
            Some((number, Kept { project, graph }))
        });
        Self(kept.collect())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Arc<str>, &Kept)> {
        self.0.iter()
    }

    pub fn get(&self, number: &str) -> Option<&Kept> {
        self.0.get(number)
    }

    /// With its number as it is kept.
    pub fn entry(&self, number: &str) -> Option<(&Arc<str>, &Kept)> {
        self.0.get_key_value(number)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What is linked in this project already is chosen there, not here.
    pub fn is_linked_in(&self, project: &Project, number: &str) -> bool {
        project.graphs().any(|g| g.asset.as_ref().is_some_and(|a| a.linked && &*a.number == number))
    }

    /// The newer version of a linked graph, when there is one.
    pub fn newer(&self, graph: &Graph) -> Option<(&Arc<str>, &Kept)> {
        let link = graph.asset.as_ref().filter(|a| a.linked)?;
        self.0.get_key_value(&link.number).filter(|(_, kept)| kept.version() != link.version)
    }

    pub fn put(&mut self, number: Arc<str>, kept: Kept) {
        self.0.insert(number, kept);
    }

    pub fn remove(&mut self, number: &str) {
        self.0.remove(number);
    }

    /// A number nothing else has.
    pub fn free_number(&self) -> Arc<str> {
        let mut numbers = (since()..).map(|n| format!("{n:x}"));
        numbers.find(|n| !self.0.contains_key(n.as_str())).unwrap_or_default().into()
    }
}

/// Now, in thousandths of a second since 1970.
fn since() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// The version of what is kept now: another one than `before`, whatever his clock says.
pub fn next_version(before: &str) -> Arc<str> {
    let mut versions = (since()..).map(|n| format!("{n:x}"));
    versions.find(|v| v != before).unwrap_or_default().into()
}

/// A graph on its own, as it is kept.
pub fn pack(project: &Project, graph: GraphId, number: &Arc<str>, version: &Arc<str>) -> Result<Kept, EditError> {
    let name = project.graph(graph).ok_or(EditError::Missing("the graph"))?.name.clone();
    let mut store = Store::default();
    let graph = store.edit("step.library", Place::default(), |e| {
        let graph = e.bring_graph(project, graph)?;
        for other in e.project().graphs().map(|g| g.id).collect::<Vec<_>>() {
            e.graph(other)?.asset = None;
        }
        let home = e.graph(graph)?;
        let link = AssetLink { number: Arc::clone(number), linked: false, version: Arc::clone(version) };
        (home.asset, home.name) = (Some(link), name);
        Ok(graph)
    })?;
    Ok(Kept { project: Arc::clone(store.project()), graph })
}
