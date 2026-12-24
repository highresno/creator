//! The graphs he keeps for all his projects. Each is a small project of its own, so its file is read and brought up to
//! date like any other. A graph remembers its number here, so keeping it again replaces what was kept.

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

    pub fn name(&self) -> String {
        app_labels::thing(&self.project, app_project::Thing::Graph(self.graph))
    }
}

impl Library {
    /// From his files, by their number. What holds no such graph is left out.
    pub fn new(files: impl IntoIterator<Item = Arc<Project>>) -> Self {
        let kept = files.into_iter().filter_map(|project| {
            let (graph, number) = project.graphs().find_map(|g| Some((g.id, g.library.clone()?)))?;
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

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Those that are not in this project already.
    pub fn not_in<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = (&'a Arc<str>, &'a Kept)> {
        let is_here = |number: &str| project.graphs().any(|g| g.library.as_deref() == Some(number));
        self.0.iter().filter(move |(number, _)| !is_here(number))
    }

    pub fn put(&mut self, number: Arc<str>, kept: Kept) {
        self.0.insert(number, kept);
    }

    pub fn remove(&mut self, number: &str) {
        self.0.remove(number);
    }

    /// A number nothing else has.
    pub fn free_number(&self) -> Arc<str> {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let mut numbers = (since..).map(|n| format!("{n:x}"));
        numbers.find(|n| !self.0.contains_key(n.as_str())).unwrap_or_default().into()
    }
}

/// A graph on its own, as it is kept.
pub fn pack(project: &Project, graph: GraphId, number: &Arc<str>) -> Result<Kept, EditError> {
    let name = project.graph(graph).ok_or(EditError::Missing("the graph"))?.name.clone();
    let mut store = Store::default();
    let graph = store.edit("step.library", Place::default(), |e| {
        let graph = e.bring_graph(project, graph)?;
        for other in e.project().graphs().map(|g| g.id).collect::<Vec<_>>() {
            e.graph(other)?.library = None;
        }
        let home = e.graph(graph)?;
        (home.library, home.name) = (Some(Arc::clone(number)), name);
        Ok(graph)
    })?;
    Ok(Kept { project: Arc::clone(store.project()), graph })
}
