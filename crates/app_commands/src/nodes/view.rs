//! What a panel with nodes shows, and what is picked in it: one [`NodesView`] for each such panel, Nodes and Render.
//! Commands and panels are about the one that is at hand.

use super::board::Board;
use super::place::Placing;
use super::shape::Sizes;
use crate::App;
use crate::keys::Panel;
use app_project::graph::{Spot, kind};
use app_project::schema::GRAPH_EFFECT;
use app_project::{Family, Graph, GraphId, Item, ItemId, ParamKey, Project, Thing};
use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodesView {
    /// He keeps this one open, whatever layer he picks.
    pub pinned: Option<GraphId>,
    /// The last one shown, for when no layer is picked.
    pub last: Option<GraphId>,
    /// The group nodes he has gone into, from the outside. Only as far as they are there: ask [`App::shown_graph`].
    pub path: Vec<ItemId>,
    /// The input that is open in the list beside the canvas.
    pub input: Option<ParamKey>,
    /// The panel says which line of the list is under the pointer.
    pub over_line: Option<super::Line>,
    /// The node the viewer shows instead of the end of the graph, and which of its outputs.
    pub looked_at: Option<(Spot, ParamKey)>,
    /// Nodes that are looked at alone: the others pass on what they get.
    pub solo: BTreeSet<ItemId>,
    /// What hangs on the pointer until he puts it down.
    pub placing: Option<Placing>,
    /// The panel says where the pointer is on the canvas; `None` = it is not over it.
    pub pointer: Option<[f64; 2]>,
    /// The panel says what is in the middle of the canvas.
    pub middle: [f64; 2],
    /// The list of inputs is closed.
    pub side_closed: bool,
    /// The panel says what the project does not know.
    pub sizes: Sizes,
}

/// The views of all panels with nodes. It is used as if it were the one at hand: that of the panel that is being drawn,
/// else of the panel under the pointer. Outside both that is Nodes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeViews {
    of_layers: NodesView,
    of_files: NodesView,
    in_render: bool,
    /// He may copy in one panel and paste in the other.
    pub copied: Option<CopiedNodes>,
}

impl NodeViews {
    /// Is Render at hand?
    pub fn in_render(&self) -> bool {
        self.in_render
    }

    pub fn panel(&self) -> Panel {
        if self.in_render { Panel::Render } else { Panel::Nodes }
    }

    pub fn of(&self, panel: Panel) -> &NodesView {
        if panel == Panel::Render { &self.of_files } else { &self.of_layers }
    }

    /// Takes the view of this panel at hand. Gives the one that was.
    pub fn turn_to(&mut self, panel: Option<Panel>) -> Panel {
        let was = self.panel();
        self.in_render = panel == Some(Panel::Render);
        was
    }
}

impl Deref for NodeViews {
    type Target = NodesView;

    fn deref(&self) -> &NodesView {
        self.of(self.panel())
    }
}

impl DerefMut for NodeViews {
    fn deref_mut(&mut self) -> &mut NodesView {
        if self.in_render { &mut self.of_files } else { &mut self.of_layers }
    }
}

/// Nodes as they were when he copied them.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedNodes {
    pub project: Arc<Project>,
    pub graph: GraphId,
    pub nodes: BTreeSet<ItemId>,
}

/// The graph that is on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownGraph {
    /// The effect on the active layer that uses `root`. `None` = it is shown without a layer.
    pub effect: Option<ItemId>,
    pub root: GraphId,
    /// The group nodes on the way in.
    pub path: Vec<ItemId>,
    pub graph: GraphId,
}

impl ShownGraph {
    pub fn spot(&self, node: ItemId) -> Spot {
        Spot { path: self.path.as_slice().into(), node }
    }

    pub fn is_inside(&self) -> bool {
        !self.path.is_empty()
    }
}

impl App {
    /// The pointer is over this panel, or he works in it: keys, tools and commands are for that one.
    pub fn enter_panel(&mut self, panel: Option<Panel>) {
        self.panel = panel;
        self.session.nodes.turn_to(panel);
    }

    /// Does this in the view of Render, wherever he is.
    pub(crate) fn in_render<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.session.nodes.turn_to(Some(Panel::Render));
        let done = act(self);
        self.session.nodes.turn_to(Some(was));
        done
    }

    /// The nodes effect commands and the panel are about: the picked one of the active layer, else its first.
    pub fn nodes_effect(&self) -> Option<&Item> {
        let layer = self.store.project().layer(self.session.active?)?;
        let effects = layer.items.of(Family::Effect);
        let is_one = |i: &&Item| i.kind.as_str() == GRAPH_EFFECT;
        let picked = effects.iter().filter(is_one).find(|i| self.session.parts.contains(&i.id));
        picked.or_else(|| effects.iter().find(is_one))
    }

    /// The pinned graph, else the one of the active layer, else the last one while nothing is picked.
    pub fn shown_graph(&self) -> Option<ShownGraph> {
        self.shown_in(self.session.nodes.panel())
    }

    /// What this panel shows. In Render the last one, else the first there is.
    pub fn shown_in(&self, panel: Panel) -> Option<ShownGraph> {
        let (project, view) = (self.store.project(), self.session.nodes.of(panel));
        let exists = |g: &GraphId| project.graph(*g).is_some();
        let (effect, root) = if panel == Panel::Render {
            let mut all = project.graphs().filter(|g| g.makes_files && !g.is_group()).map(|g| g.id);
            // A group he opened by itself stays, as the kept one does in Nodes.
            let is_one = |g: &GraphId| project.graph(*g).is_some_and(|g| g.makes_files);
            let last = view.pinned.filter(is_one).or(view.last.filter(is_one));
            (None, last.or_else(|| all.next())?)
        } else if let Some(root) = view.pinned.filter(exists) {
            let layer = self.session.active.and_then(|l| project.layer(l));
            let effects = layer.map_or(&[][..], |l| l.items.of(Family::Effect));
            (effects.iter().find(|i| project.graph_of(i) == Some(root)).map(|i| i.id), root)
        } else if self.session.active.is_some() {
            let effect = self.nodes_effect()?;
            (Some(effect.id), project.graph_of(effect).filter(exists)?)
        } else {
            (None, view.last.filter(exists)?)
        };
        let (mut path, mut graph) = (Vec::new(), root);
        for node in &view.path {
            let inner = project.graph(graph).and_then(|g| g.node(*node)).filter(|n| n.kind.as_str() == kind::GROUP);
            let Some(inner) = inner.and_then(|n| project.graph_of(n)).filter(exists) else { break };
            path.push(*node);
            graph = inner;
        }
        Some(ShownGraph { effect, root, path, graph })
    }

    pub fn open_graph(&self) -> Option<&Arc<Graph>> {
        self.store.project().graph(self.shown_graph()?.graph)
    }

    /// The board of the graph on screen, as it is now.
    pub fn board(&self) -> Option<Board<'_>> {
        Board::new(self.store.project(), self.shown_graph()?.graph, &self.session.nodes.sizes)
    }

    /// The picked nodes of the graph on screen.
    pub fn picked_nodes(&self) -> Vec<&Item> {
        let nodes = self.open_graph().map_or(&[][..], |g| g.nodes());
        nodes.iter().filter(|n| self.session.parts.contains(&n.id)).collect()
    }

    /// The effect that is picked stays picked.
    pub fn pick_nodes(&mut self, nodes: impl IntoIterator<Item = ItemId>) {
        let project = self.store.project();
        let is_node = |id: ItemId| matches!(project.holder(id), Some(Thing::Graph(_)) | None);
        let mut parts: BTreeSet<ItemId> = self.session.parts.iter().copied().filter(|p| !is_node(*p)).collect();
        parts.extend(nodes);
        self.session.parts = parts;
    }

    /// Goes into a group.
    pub fn enter_group(&mut self, node: ItemId) {
        let Some(shown) = self.shown_graph() else { return };
        self.session.nodes.path = shown.path;
        self.session.nodes.path.push(node);
        self.session.nodes.input = None;
        self.pick_nodes([]);
    }

    /// Goes out until so many groups are left, and picks the one he comes out of.
    pub fn leave_group(&mut self, left: usize) {
        let Some(shown) = self.shown_graph() else { return };
        let out_of = shown.path.get(left).copied();
        self.session.nodes.path = shown.path.into_iter().take(left).collect();
        self.session.nodes.input = None;
        self.pick_nodes(out_of);
    }

    /// The panel shows this one: it stays when no layer is picked any more.
    pub fn keep_shown_graph(&mut self) {
        if let Some(root) = self.shown_graph().filter(|s| s.effect.is_some()).map(|s| s.root) {
            self.session.nodes.last = Some(root);
        }
    }

    /// Opens it by itself in this panel, also when nobody uses it.
    pub(crate) fn show_graph_alone(&mut self, graph: GraphId, panel: Panel) {
        let was = self.session.nodes.turn_to(Some(panel));
        self.show_root(graph);
        if panel == Panel::Nodes && self.session.active.is_some() {
            self.session.nodes.pinned = Some(graph);
        }
        self.session.nodes.turn_to(Some(was));
    }

    /// Opens a graph by its own, or a group.
    pub(crate) fn show_root(&mut self, graph: GraphId) {
        let is_group = self.store.project().graph(graph).is_some_and(|g| g.is_group());
        let view = &mut *self.session.nodes;
        if is_group || view.pinned.is_some() {
            view.pinned = Some(graph);
        } else {
            view.last = Some(graph);
        }
        view.path.clear();
        view.input = None;
    }

    /// Undo changed this graph: he sees it.
    pub(crate) fn reveal_graph(&mut self, graph: GraphId) {
        if self.store.project().graph(graph).is_some_and(|g| g.makes_files) {
            return self.in_render(|app| app.show_root(graph));
        }
        let now = self.shown_graph();
        if now.as_ref().is_some_and(|s| s.graph == graph) || self.store.project().graph(graph).is_none() {
            return;
        }
        if let Some(path) = now.and_then(|s| way_in(self.store.project(), s.root, graph)) {
            self.session.nodes.path = path;
            return;
        }
        let project = Arc::clone(self.store.project());
        let layers = self.comp().map(|c| c.layers().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let user = layers.iter().find_map(|layer| {
            layer.items.of(Family::Effect).iter().find_map(|effect| {
                let root = project.graph_of(effect)?;
                Some((layer.id, effect.id, root, way_in(&project, root, graph)?))
            })
        });
        if let Some((layer, effect, root, path)) = user {
            if self.session.nodes.pinned.is_some() {
                self.session.nodes.pinned = Some(root);
            } else {
                self.pick([layer]);
                self.session.parts.insert(effect);
            }
            self.session.nodes.path = path;
        } else {
            if self.session.nodes.pinned.is_none() {
                self.pick([]);
            }
            self.show_root(graph);
        }
    }
}

/// The group nodes to go through from one graph to another in it, the shortest way.
fn way_in(project: &Project, root: GraphId, graph: GraphId) -> Option<Vec<ItemId>> {
    let (mut seen, mut next) = (BTreeSet::from([root]), std::collections::VecDeque::from([(root, Vec::new())]));
    while let Some((at, path)) = next.pop_front() {
        if at == graph {
            return Some(path);
        }
        for node in project.graph(at)?.nodes() {
            if let Some(inner) = project.graph_of(node).filter(|g| seen.insert(*g)) {
                next.push_back((inner, path.iter().copied().chain([node.id]).collect()));
            }
        }
    }
    None
}
