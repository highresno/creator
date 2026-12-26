//! A graph as it is drawn: groups opened, reroutes and Inputs nodes followed to what is behind them. Nothing is copied;
//! a wire is followed when somebody asks what comes through it.

use super::{FilmId, Flow, Graph, IN, OUT, ROUND, Socket, kind};
use crate::{GraphId, Item, ItemId, ParamKey, Project, Thing};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

/// One node at the place where it is drawn. A group used twice has its nodes twice.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Spot {
    /// The group nodes it is in, from the outside.
    pub path: Arc<[ItemId]>,
    pub node: ItemId,
}

/// What comes through a wire in the end.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// The picture that goes into the effect.
    Incoming,
    /// Something a node works out.
    Node(Spot, ParamKey),
    /// An input: a value on who uses the graph, the effect or a group node.
    Input { owner: Thing, key: ParamKey },
    /// There is a wire, but nothing is behind it.
    Nothing,
}

/// The graph of one effect on one layer.
pub struct Flat<'a> {
    pub project: &'a Project,
    /// The effect that uses it, or the Output folder when it makes files.
    pub user: ItemId,
    root: GraphId,
    /// Which line of the sources this film is of. Of a graph on a layer it says nothing.
    pub(super) line: usize,
    /// It is only asked where films begin, on whatever line.
    pub(super) any_line: bool,
    /// Nodes that are looked at alone. The others in their graph pass on what they get.
    solo: BTreeSet<ItemId>,
    flows: RefCell<HashMap<(Spot, ParamKey), Flow>>,
    bodies: RefCell<HashMap<Spot, Rc<BTreeSet<ItemId>>>>,
}

/// More groups in each other than a project may have.
const DEEPEST: usize = 256;

impl Spot {
    pub fn new(node: ItemId) -> Self {
        Self { path: Arc::default(), node }
    }

    /// The group node this one is in.
    pub fn outside(&self) -> Option<Self> {
        let (last, path) = self.path.split_last()?;
        Some(Self { path: path.into(), node: *last })
    }

    /// A node in the group that this one stands for.
    pub fn inside(&self, node: ItemId) -> Self {
        Self { path: self.path.iter().copied().chain([self.node]).collect(), node }
    }

    pub fn beside(&self, node: ItemId) -> Self {
        Self { path: Arc::clone(&self.path), node }
    }

    pub fn socket(&self, key: &str) -> Socket {
        Socket::new(self.node, key)
    }
}

impl<'a> Flat<'a> {
    /// `None` when the effect has no graph.
    pub fn new(project: &'a Project, user: ItemId, solo: &BTreeSet<ItemId>) -> Option<Self> {
        let root = project.graph_of(project.item(user)?)?;
        Some(Self { solo: solo.clone(), ..Self::whole(project, user, root) })
    }

    fn whole(project: &'a Project, user: ItemId, root: GraphId) -> Self {
        let (solo, flows, bodies) = Default::default();
        Self { project, user, root, line: 0, any_line: false, solo, flows, bodies }
    }

    /// The graph an Output folder lies in, or the groups it is in, for the film it gets.
    pub fn of_film(project: &'a Project, film: &FilmId) -> Option<Self> {
        let outside = film.output.path.first().unwrap_or(&film.output.node);
        let Some(Thing::Graph(root)) = project.holder(*outside) else { return None };
        let mut flat = Self::of_line(project, root, &film.output, 0)?;
        flat.any_line = true;
        let source = flat.way_to(&film.output)?.pop()?;
        flat.any_line = false;
        flat.line = flat.graph(&source)?.list(source.node).iter().position(|l| l.key == film.line)?;
        Some(flat)
    }

    /// The same by the number of the line.
    pub(super) fn of_line(project: &'a Project, root: GraphId, output: &Spot, line: usize) -> Option<Self> {
        let flat = Self { line, ..Self::whole(project, output.node, root) };
        flat.graph(output)?.is_kind(output.node, kind::FILE).then_some(flat)
    }

    pub fn root(&self) -> GraphId {
        self.root
    }

    /// The graph a node lies in.
    pub fn graph(&self, spot: &Spot) -> Option<&'a Graph> {
        let id = spot.path.last().map_or(Some(self.root), |g| self.project.graph_of(self.project.item(*g)?))?;
        self.project.graph(id).map(|g| &**g)
    }

    pub fn item(&self, spot: &Spot) -> Option<&'a Item> {
        self.graph(spot)?.node(spot.node)
    }

    /// Muted, or left out by a solo in its own graph, also when that is so for a group it is in.
    pub fn is_off(&self, spot: &Spot) -> bool {
        let off = |s: &Spot| {
            let Some(item) = self.item(s) else { return true };
            let stays = matches!(item.kind.as_str(), kind::IN | kind::OUT);
            let left_out = || {
                let near = self.graph(s).is_some_and(|g| g.nodes().iter().any(|n| self.solo.contains(&n.id)));
                near && !self.solo.contains(&s.node)
            };
            !stays && (!item.enabled || !self.solo.is_empty() && left_out())
        };
        std::iter::successors(Some(spot.clone()), Spot::outside).any(|s| off(&s))
    }

    /// What comes out of the whole graph. `None` = nothing is wired to its end.
    pub fn result(&self) -> Option<Source> {
        let graph = self.project.graph(self.root)?;
        let end = graph.nodes().iter().find(|n| n.kind.as_str() == kind::OUT)?;
        self.into(&Spot::new(end.id), &Socket::new(end.id, IN))
    }

    /// What comes into a socket. `None` = it has no wire, so its own value counts.
    pub fn into(&self, spot: &Spot, socket: &Socket) -> Option<Source> {
        let from = self.graph(spot)?.link_to(socket)?;
        self.behind(&spot.beside(from.node), &from.key, 0)
    }

    /// What is behind an output, for a look at any node.
    pub fn out_of(&self, spot: &Spot, key: &ParamKey) -> Source {
        self.behind(spot, key, 0).unwrap_or(Source::Nothing)
    }

    /// `None` = nothing decides here: an input without a wire on a group, whose own value counts further in.
    fn behind(&self, spot: &Spot, key: &ParamKey, steps: usize) -> Option<Source> {
        let nothing = Some(Source::Nothing);
        let limit = DEEPEST * super::LONGEST;
        let (Some(item), true) = (self.item(spot), steps < limit && spot.path.len() < DEEPEST) else { return nothing };
        let through = |spot: &Spot, socket: &Socket| {
            let from = self.graph(spot)?.link_to(socket)?;
            self.behind(&spot.beside(from.node), &from.key, steps + 1)
        };
        match item.kind.as_str() {
            kind::REROUTE => through(spot, &spot.socket(IN)).or(nothing),
            kind::OUT | kind::FRAME | kind::FILE => nothing,
            kind::IN => {
                let whole = key.as_str() == OUT;
                let Some(group) = spot.outside() else {
                    let owner = Thing::Item(self.user);
                    return Some(if whole { Source::Incoming } else { Source::Input { owner, key: key.clone() } });
                };
                let wired = through(&group, &group.socket(if whole { IN } else { key.as_str() }));
                let own = || {
                    let flow = self.graph(spot)?.input(key.as_str())?.flow();
                    let owner = Thing::Item(group.node);
                    flow.is_value().then(|| Source::Input { owner, key: key.clone() })
                };
                wired.or_else(own).or(nothing)
            }
            kind::GROUP => {
                // What is wired to its first picture, when it is off.
                let wiring = |g: &Graph| {
                    let first = self.project.wiring(g.id)?.ports_in(spot.node).into_iter().next()?;
                    through(spot, &spot.socket(first.key.as_str()))
                };
                if self.is_off(spot) {
                    return self.graph(spot).and_then(wiring).or(nothing);
                }
                let inner = self.project.graph_of(item).and_then(|g| self.project.graph(g))?;
                let Some(end) = inner.nodes().iter().find(|n| n.kind.as_str() == kind::OUT) else { return nothing };
                let end = spot.inside(end.id);
                let wanted = if inner.is_group() { key.as_str() } else { IN };
                through(&end, &end.socket(wanted)).or(nothing)
            }
            _ => Some(Source::Node(spot.clone(), key.clone())),
        }
    }

    /// What kind of thing it is, with everything that is wired around it: a number in a group is a picture when a
    /// picture comes in from outside.
    pub fn flow(&self, source: &Source) -> Flow {
        let (spot, key) = match source {
            Source::Incoming => return Flow::Picture,
            Source::Nothing => return Flow::Any,
            Source::Input { owner, key } => {
                let Thing::Item(id) = owner else { return Flow::Any };
                let graph = self.project.item(*id).and_then(|i| self.project.graph_of(i));
                let input = graph.and_then(|g| self.project.graph(g)?.input(key.as_str()));
                return input.map_or(Flow::Any, super::GraphInput::flow);
            }
            Source::Node(spot, key) => (spot, key),
        };
        let at = (spot.clone(), key.clone());
        if let Some(flow) = self.flows.borrow().get(&at) {
            return *flow;
        }
        let flow = self.find_flow(spot, key).unwrap_or(Flow::Any);
        self.flows.borrow_mut().insert(at, flow);
        flow
    }

    fn find_flow(&self, spot: &Spot, key: &ParamKey) -> Option<Flow> {
        let (graph, item) = (self.graph(spot)?, self.item(spot)?);
        if matches!(item.kind.as_str(), kind::REPEAT_IN | kind::REPEAT_OUT) {
            let line = graph.list(item.id).iter().find(|e| e.key == *key).map(|e| e.flow);
            return Some(if key.as_str() == ROUND { Flow::Number } else { line? });
        }
        let into = |socket: &Socket| self.into(spot, socket).map(|s| self.flow(&s));
        Some(super::ports::worked_out_flow(self.project, graph, item, &into))
    }

    /// Does a picture sit on this value, so that it counts pixel by pixel?
    pub fn picture_on(&self, spot: &Spot, socket: &Socket) -> Option<Source> {
        let source = self.into(spot, socket)?;
        let whole = || self.item(spot).and_then(|i| self.project.node_spec(i, socket.key.as_str()));
        (self.flow(&source) == Flow::Picture && whole().is_some_and(|s| s.per_pixel)).then_some(source)
    }

    /// The outermost repeat this node lies in that is not going round now: its start and its end.
    pub fn repeat_around(&self, spot: &Spot, is_going: &dyn Fn(&Spot) -> bool) -> Option<(Spot, Spot)> {
        (0..=spot.path.len()).find_map(|depth| {
            let node = *spot.path.get(depth).unwrap_or(&spot.node);
            let here = Spot { path: spot.path.get(..depth)?.into(), node };
            let graph = self.graph(&here)?;
            let around = |start: &ItemId| *start == node || self.repeated(&here.beside(*start)).contains(&node);
            let all: Vec<_> =
                graph.repeats.iter().filter(|(start, _)| !is_going(&here.beside(**start)) && around(start)).collect();
            // The outer one of two holds the other.
            let holds = |outer: &ItemId, inner: &ItemId| self.repeated(&here.beside(*outer)).contains(inner);
            let (start, end) = all.iter().find(|(s, _)| !all.iter().any(|(o, _)| o != s && holds(o, s)))?;
            Some((here.beside(**start), here.beside(**end)))
        })
    }

    /// The nodes between the ends of a repeat.
    pub fn repeated(&self, start: &Spot) -> Rc<BTreeSet<ItemId>> {
        let find = || Rc::new(self.graph(start).map(|g| g.repeated(start.node)).unwrap_or_default());
        self.bodies.borrow_mut().entry(start.clone()).or_insert_with(find).clone()
    }

    /// Is this node, or a group it is in, one of those that are done again in the repeat that begins at `start`?
    pub fn is_in_repeat(&self, start: &Spot, spot: &Spot) -> bool {
        let depth = start.path.len();
        let node = spot.path.get(depth).unwrap_or(&spot.node);
        spot.path.len() >= depth
            && spot.path.iter().zip(start.path.iter()).all(|(a, b)| a == b)
            && (*node == start.node || self.repeated(start).contains(node))
    }
}
