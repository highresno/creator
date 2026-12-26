//! What hangs on the pointer until he puts it down: a new node, copies, or nodes he moves. What he sees on the way is
//! what he gets, because both are made here.

use super::board::{self, GRID, Wire, board, grid, on_grid};
use super::shape::Sizes;
use super::view::CopiedNodes;
use crate::App;
use app_project::graph::{AssetLink, Flow, OUT, kind};
use app_project::{
    Address, Edit, EditError, GraphId, ItemId, MediaKind, Name, ParamKey, Project, Socket, Thing, Value,
};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The pointer holds a new node a little inside its corner.
const HELD_AT: [f64; 2] = [24.0, 14.0];
/// From one file he drops to the next.
const MEDIA_APART: f64 = 160.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Placing {
    pub graph: GraphId,
    pub what: What,
    /// It hangs on this wire he pulled out.
    pub pulled: Option<Pulled>,
    /// Where the pointer was when it began.
    pub from: [f64; 2],
    /// For its main value, typed after its name.
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Kind(String),
    Group(GraphId),
    /// A group with nothing in it yet.
    NewGroup,
    /// From his library.
    Brought {
        project: Arc<Project>,
        graph: GraphId,
        link: AssetLink,
    },
    Repeat,
    /// An Inputs node with only this one of them. `out` = the picture.
    Input(ParamKey),
    /// The same for a new input, made for the socket he pulled from.
    NewInput,
    Pasted(CopiedNodes),
    Copies(BTreeSet<ItemId>),
    Moved {
        anchor: ItemId,
        nodes: BTreeSet<ItemId>,
    },
}

/// A wire that hangs on what is placed.
#[derive(Debug, Clone, PartialEq)]
pub enum Pulled {
    /// Out of this output, into this socket of the new node.
    From(Socket, Option<Way>),
    /// Into this socket, out of this output of the new node.
    To(Socket, Option<Way>),
}

/// A socket of a node that is not there yet.
pub type Way = (ParamKey, Option<u8>);

/// How he does it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    pub at: [f64; 2],
    /// How large the canvas is shown.
    pub zoom: f64,
    /// Over a wire it goes on that wire. Not with Alt.
    pub inserts: bool,
    /// With Shift a node he moves lets go of its chain.
    pub rewires: bool,
}

impl Hand {
    pub fn at(at: [f64; 2]) -> Self {
        Self { at, zoom: 1.0, inserts: true, rewires: false }
    }
}

/// How it looks while it hangs there.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hanging {
    /// The wire it would go on, by where that goes.
    pub on: Option<Socket>,
    /// The nodes that would make room, and where they would go.
    pub makes_room: Vec<(ItemId, [f64; 2])>,
}

struct Put {
    nodes: BTreeSet<ItemId>,
    on: Option<Wire>,
}

impl Placing {
    fn step(&self) -> &'static str {
        match self.what {
            What::Moved { .. } => "step.move_nodes",
            What::Copies(_) => "step.duplicate_nodes",
            What::Pasted(_) => "step.paste_nodes",
            _ => "step.add_nodes",
        }
    }

    /// Makes it. `insert` = also on the wire under it.
    fn put(&self, e: &mut Edit<'_>, hand: Hand, sizes: &Sizes, insert: bool) -> Result<Put, EditError> {
        let graph = self.graph;
        let (nodes, is_loose) = self.make(e, hand, sizes)?;
        self.hang(e, &nodes)?;
        let one = nodes.first().copied().filter(|_| nodes.len() == 1 && hand.inserts);
        let from = match &self.pulled {
            Some(Pulled::From(from, _)) => Some(from),
            Some(Pulled::To(..)) => return Ok(Put { nodes, on: None }),
            None => None,
        };
        let on = match one {
            Some(node) => board(e, graph, sizes)?.wire_under(node, hand.at, (from, is_loose), hand.zoom),
            None => None,
        };
        if let Some(((wire, node), true)) = on.as_ref().zip(one).zip(Some(insert)) {
            board::insert(e, graph, node, &wire.to, from, sizes)?;
        }
        Ok(Put { nodes, on })
    }

    /// Makes it only to look at its sockets: the first and the last node of it.
    pub(super) fn try_on(&self, e: &mut Edit<'_>) -> Result<(ItemId, ItemId), EditError> {
        let (nodes, _) = self.make(e, Hand::at([0.0; 2]), &Sizes::default())?;
        nodes.first().copied().zip(nodes.last().copied()).ok_or(EditError::Missing("a node"))
    }

    /// The nodes, and whether one that has wires may still go on another one.
    fn make(&self, e: &mut Edit<'_>, hand: Hand, sizes: &Sizes) -> Result<(BTreeSet<ItemId>, bool), EditError> {
        let graph = self.graph;
        let corner = [hand.at[0] - HELD_AT[0], hand.at[1] - HELD_AT[1]];
        let place = |kind: &str| corner.map(|n| on_grid(kind, n));
        let by = [hand.at[0] - self.from[0], hand.at[1] - self.from[1]];
        let one = |node: ItemId| (BTreeSet::from([node]), false);
        Ok(match &self.what {
            What::Kind(kind) => {
                let node = e.add_node(graph, kind, place(kind))?;
                crate::add_cmds::set_main(e, node, kind, self.number)?;
                one(node)
            }
            What::Group(inner) => one(e.add_group_node(graph, *inner, place(""))?),
            What::NewGroup => {
                let (fps, makes_files) = (e.graph(graph)?.fps, e.graph(graph)?.makes_files);
                let name = Name::next("node_group", e.project().graphs().map(|g| &g.name));
                let inner = e.new_group(name, fps)?;
                e.graph(inner)?.makes_files = makes_files;
                one(e.add_group_node(graph, inner, place(""))?)
            }
            What::Brought { project, graph: inner, link } => {
                let Thing::Graph(inner) = e.bring_asset(project, Thing::Graph(*inner), link.clone())? else {
                    return Err(EditError::Missing("the group"));
                };
                one(e.add_group_node(graph, inner, place(""))?)
            }
            What::Repeat => (e.add_repeat(graph, self.flow(e), place(""))?.into(), false),
            What::Input(key) => one(add_view(e, graph, key.clone(), place(""))?),
            What::NewInput => {
                let Some(Pulled::To(to, _)) = &self.pulled else { return Err(EditError::Missing("the socket")) };
                let key = e.input_for(graph, to)?;
                one(add_view(e, graph, key, place(""))?)
            }
            What::Pasted(copied) => {
                let home = copied.project.graph(copied.graph).ok_or(EditError::Missing("the graph"))?;
                let lowest = |i: usize| copied.nodes.iter().map(|n| home.place(*n)[i]).fold(f64::INFINITY, f64::min);
                let by = [0, 1].map(|i| corner[i] - lowest(i));
                self.copies(e, &copied.project, copied.graph, &copied.nodes, by)?
            }
            What::Copies(nodes) => {
                let from = e.project().clone();
                self.copies(e, &from, graph, nodes, by)?
            }
            What::Moved { anchor, nodes } => {
                let one = nodes.first().filter(|_| nodes.len() == 1);
                let is_loose = match one {
                    Some(node) if hand.rewires => let_go(e, graph, *node)?,
                    _ => false,
                };
                let by = board(e, graph, sizes)?.moved(*anchor, nodes, by, hand.zoom);
                board::shift(e, graph, nodes.iter().copied(), by)?;
                (nodes.clone(), is_loose)
            }
        })
    }

    fn copies(
        &self,
        e: &mut Edit<'_>,
        from: &Project,
        source: GraphId,
        nodes: &BTreeSet<ItemId>,
        by: [f64; 2],
    ) -> Result<(BTreeSet<ItemId>, bool), EditError> {
        let made: BTreeMap<_, _> = e.copy_nodes(from, source, nodes, self.graph, by.map(grid))?;
        Ok((made.into_values().collect(), false))
    }

    /// What goes through the wire he pulled.
    fn flow(&self, e: &Edit<'_>) -> Flow {
        let wiring = e.project().wiring(self.graph);
        let flow = wiring.zip(self.pulled.as_ref()).map(|(w, pulled)| match pulled {
            Pulled::From(from, _) => w.flow_out(from),
            Pulled::To(to, _) => w.flow_in(to),
        });
        flow.unwrap_or(Flow::Picture).for_list()
    }

    /// The wire he pulled is a real one on the new node.
    fn hang(&self, e: &mut Edit<'_>, nodes: &BTreeSet<ItemId>) -> Result<(), EditError> {
        let Some((pulled, (first, last))) = self.pulled.as_ref().zip(nodes.first().zip(nodes.last())) else {
            return Ok(());
        };
        let wiring = e.project().wiring(self.graph).ok_or(EditError::Missing("the graph"))?;
        let socket = |node: ItemId, way: &Option<Way>, first: Option<ParamKey>| {
            let (key, part) = way.clone().or(first.map(|k| (k, None)))?;
            Some(Socket { node, key, part })
        };
        let (from, to) = match pulled {
            Pulled::From(from, way) => {
                let key = wiring.sockets_in(*first).into_iter().next().map(|(s, _)| s.key);
                (Some(from.clone()), socket(*first, way, key))
            }
            Pulled::To(to, way) => {
                let shown = wiring.graph.look(*last).only;
                let key = shown.or_else(|| wiring.ports_out(*last).into_iter().next().map(|p| p.key));
                (socket(*last, way, key), Some(to.clone()))
            }
        };
        let (from, to) = from.zip(to).ok_or(EditError::Missing("the socket"))?;
        e.link(self.graph, &from, &to)
    }
}

/// An Inputs node that shows one of them.
pub(crate) fn add_view(e: &mut Edit<'_>, graph: GraphId, key: ParamKey, at: [f64; 2]) -> Result<ItemId, EditError> {
    let node = e.add_node(graph, kind::IN, at)?;
    e.graph(graph)?.looks.entry(node).or_default().only = Some(key);
    Ok(node)
}

/// Takes a node out of the one stream that goes through it; what sets its values stays. `false` = there is not one
/// clear way in and out, so nothing was done.
pub(crate) fn let_go(e: &mut Edit<'_>, graph: GraphId, node: ItemId) -> Result<bool, EditError> {
    let Some(wiring) = e.project().wiring(graph) else { return Ok(false) };
    let item = wiring.graph.node(node).ok_or(EditError::Missing("the node"))?;
    let kind = item.kind.as_str();
    if matches!(kind, kind::IN | kind::OUT | kind::FRAME | kind::REPEAT_IN | kind::REPEAT_OUT) {
        return Ok(false);
    }
    let uses: Vec<_> = wiring.graph.links_from(node).cloned().collect();
    let Some(out) = uses.first().map(|l| l.from.clone()).filter(|out| uses.iter().all(|l| l.from == *out)) else {
        return Ok(false);
    };
    let flow = wiring.flow_out(&out);
    let into: Vec<_> = wiring.graph.links_into(node).filter(|l| wiring.flow_out(&l.from) == flow).cloned().collect();
    let [feed] = into.as_slice() else { return Ok(false) };
    let is_port = wiring.ports_in(node).iter().any(|p| p.key == feed.to.key);
    let is_side = !is_port && Project::main_number(kind).is_some_and(|main| main != feed.to.key.as_str());
    if is_side || uses.iter().any(|l| !flow.fits(wiring.flow_in(&l.to))) {
        return Ok(false);
    }
    e.unlink(graph, &feed.to)?;
    for l in &uses {
        e.link(graph, &feed.from, &l.to)?;
    }
    Ok(true)
}

impl App {
    /// Adds something: over the canvas it follows the pointer until he clicks; else it goes after the picked node, or
    /// where he looks.
    pub fn add_to_graph(&mut self, what: What, pulled: Option<Pulled>) -> Result<(), EditError> {
        let number = self.typed_number.take();
        let Some(shown) = self.shown_graph() else { return Ok(()) };
        let view = &self.session.nodes;
        let is_copy = matches!(what, What::Copies(_));
        // Copies that do not follow the pointer lie a little beside.
        let from = view.pointer.unwrap_or(view.middle.map(|n| if is_copy { n - 2.0 * GRID } else { n }));
        let placing = Placing { graph: shown.graph, what, pulled, from, number };
        if view.pointer.is_some() {
            self.session.nodes.placing = Some(placing);
            return Ok(());
        }
        let picked: Vec<ItemId> = self.picked_nodes().iter().map(|n| n.id).collect();
        let is_new = !is_copy && !matches!(placing.what, What::Pasted(_));
        let before = picked.first().copied().filter(|_| is_new && picked.len() == 1);
        let sizes = view.sizes.clone();
        let hand = Hand { inserts: false, ..Hand::at(view.middle) };
        let nodes = self.store.edit(placing.step(), self.place(), |e| {
            let nodes = placing.put(e, hand, &sizes, false)?.nodes;
            let pair = before.zip(nodes.first().filter(|_| nodes.len() == 1));
            let is_after = match pair {
                Some((before, node)) => board::chain_after(e, placing.graph, before, *node, &sizes)?,
                None => false,
            };
            if !is_after {
                clear_of_others(e, placing.graph, &nodes, &sizes)?;
            }
            Ok(nodes)
        })?;
        self.pick_nodes(nodes);
        Ok(())
    }

    /// The panel: it hangs on the pointer from now on. One step in the end, or none.
    pub fn begin_placing(&mut self, placing: Placing) -> Result<(), EditError> {
        self.store.begin_drag(placing.step(), self.place())?;
        self.session.nodes.placing = Some(placing);
        Ok(())
    }

    /// Those among these that a node can show: files, and in Render also comps.
    pub fn for_nodes(&self, things: &[Thing]) -> Vec<Thing> {
        let project = self.store.project();
        let is_seen = |thing: &Thing| match thing {
            Thing::Media(m) => project.media_item(*m).is_some_and(|m| m.facts.kind != MediaKind::Audio),
            Thing::Comp(_) => self.session.nodes.in_render(),
            _ => false,
        };
        things.iter().copied().filter(is_seen).collect()
    }

    /// What he let go of over the canvas: a node for each, below each other. In Render comps go into one node together,
    /// and so do films.
    pub fn add_media_nodes(&mut self, things: &[Thing], at: [f64; 2]) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        let mut groups: Vec<(&'static str, Vec<Thing>)> = Vec::new();
        for thing in self.for_nodes(things) {
            let kind = self.node_for(&thing);
            match groups.iter_mut().find(|(k, _)| *k == kind && kind::is_source(kind)) {
                Some((_, all)) => all.push(thing),
                None => groups.push((kind, vec![thing])),
            }
        }
        let nodes = self.store.edit("step.add_nodes", self.place(), |e| {
            let add = |(n, (kind, things)): (usize, &(&'static str, Vec<Thing>))| {
                let place = [at[0] - HELD_AT[0], at[1] - HELD_AT[1] + n as f64 * MEDIA_APART].map(board::grid);
                let node = e.add_node(graph, kind, place)?;
                if kind::is_source(kind) {
                    crate::render::add_to_source(e, graph, node, things)?;
                } else if let Some(thing) = things.first() {
                    let at = Address::new(Thing::Item(node), "media");
                    e.change_value(&at, Frame(0), &Value::Ref(Some(*thing)), false)?;
                }
                Ok(node)
            };
            groups.iter().enumerate().map(add).collect::<Result<Vec<_>, EditError>>()
        })?;
        self.pick_nodes(nodes);
        Ok(())
    }

    /// The kind of node that shows this in the panel at hand.
    fn node_for(&self, thing: &Thing) -> &'static str {
        let is_film = |id| self.store.project().media_item(id).is_some_and(|m| m.facts.kind == MediaKind::Video);
        match thing {
            Thing::Comp(_) => kind::COMP,
            Thing::Media(id) if self.session.nodes.in_render() && is_film(*id) => kind::MEDIA,
            _ => "image",
        }
    }

    /// He lets go of these on a source node: more lines in it.
    pub fn add_to_source(&mut self, source: ItemId, things: &[Thing]) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        let things = self.for_source(source, things);
        self.store.edit("nodes.menu_item", self.place(), |e| crate::render::add_to_source(e, graph, source, &things))
    }

    /// Those among these that this node takes as lines.
    pub fn for_source(&self, node: ItemId, things: &[Thing]) -> Vec<Thing> {
        let kind = self.store.project().item(node).map(|i| i.kind.as_str()).filter(|k| kind::is_source(k));
        self.for_nodes(things).into_iter().filter(|t| kind == Some(self.node_for(t))).collect()
    }

    /// The pointer is here now.
    pub fn hang(&mut self, hand: Hand) -> Result<Hanging, EditError> {
        let Some(placing) = self.session.nodes.placing.clone() else { return Ok(Hanging::default()) };
        let sizes = self.session.nodes.sizes.clone();
        let mut put = self.store.drag(|e| placing.put(e, hand, &sizes, false))?;
        let mut hanging = Hanging::default();
        if let Some(on) = put.on.take() {
            let now = self.store.project().graph(placing.graph).map(|g| g.places.clone()).unwrap_or_default();
            self.store.drag(|e| placing.put(e, hand, &sizes, true))?;
            let then = self.store.project().graph(placing.graph).map(|g| g.places.clone()).unwrap_or_default();
            hanging.makes_room = then.into_iter().filter(|(n, at)| now.get(n) != Some(at)).collect();
            hanging.on = Some(on.to);
            put = self.store.drag(|e| placing.put(e, hand, &sizes, false))?;
        }
        self.pick_placed(&placing, put.nodes);
        Ok(hanging)
    }

    /// He lets go of it here.
    pub fn put_down(&mut self, hand: Hand) -> Result<(), EditError> {
        let Some(placing) = self.session.nodes.placing.take() else { return Ok(()) };
        let sizes = self.session.nodes.sizes.clone();
        let put = self.store.drag(|e| placing.put(e, hand, &sizes, true));
        match put {
            Ok(put) => {
                self.store.end_drag()?;
                self.pick_placed(&placing, put.nodes);
                Ok(())
            }
            Err(why) => {
                self.store.cancel_drag()?;
                Err(why)
            }
        }
    }

    /// Esc or the right button: as if it never began.
    pub fn drop_placing(&mut self) -> Result<(), EditError> {
        let Some(placing) = self.session.nodes.placing.take() else { return Ok(()) };
        if self.store.is_dragging() {
            self.store.cancel_drag()?;
        }
        let was = if let What::Copies(nodes) = &placing.what { nodes.clone() } else { BTreeSet::new() };
        self.pick_placed(&placing, was);
        Ok(())
    }

    /// What is new is picked. Moving picks nothing: what lies in a frame only comes along.
    fn pick_placed(&mut self, placing: &Placing, nodes: BTreeSet<ItemId>) {
        if !matches!(placing.what, What::Moved { .. }) {
            self.pick_nodes(nodes);
        }
    }
}

/// Down until they lie on nobody.
fn clear_of_others(e: &mut Edit<'_>, graph: GraphId, nodes: &BTreeSet<ItemId>, sizes: &Sizes) -> Result<(), EditError> {
    let now = board(e, graph, sizes)?;
    let Some([low, high]) = now.around(nodes.iter().copied()) else { return Ok(()) };
    let others = now.graph.nodes().iter().map(|n| n.id).filter(|n| !nodes.contains(n) && !now.is_frame(*n));
    let others: Vec<_> = others.filter_map(|n| now.around([n])).collect();
    let mut down = 0.0;
    let hits = |down: f64| {
        others.iter().any(|[a, b]| low[0] < b[0] && high[0] > a[0] && low[1] + down < b[1] && high[1] + down > a[1])
    };
    while hits(down) {
        down += GRID;
    }
    board::shift(e, graph, nodes.iter().copied(), [0.0, down])
}

/// The picture of the layer, for an Inputs node that shows only that.
pub fn layer_picture() -> What {
    What::Input(ParamKey::new(OUT))
}
