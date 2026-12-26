//! A graph as it lies on the canvas: the size of every node and the line of every wire. Everything that puts nodes
//! somewhere asks here.

use super::shape::{DOT, HEAD, Plug, Shape, Side, Sizes, shape};
use super::wire;
use app_project::graph::{Flow, Wiring, kind};
use app_project::{Edit, EditError, Graph, GraphId, ItemId, Project, Socket};
use std::collections::{BTreeMap, BTreeSet};

pub const GRID: f64 = 16.0;
/// Room after a node that was put between others, before what comes next.
const AFTER: f64 = 60.0;
/// Room before it.
const BEFORE: f64 = 48.0;
const COLUMN_GAP: f64 = 72.0;
const ROW_GAP: f64 = 40.0;
/// Around the nodes in a frame: left, top, and then what width and height are more.
const FRAME_ROOM: [f64; 4] = [24.0, 44.0, 48.0, 68.0];
pub const FRAME_LEAST: [f64; 2] = [128.0, 80.0];
/// On the screen: how near a wire is meant, and how hard wires are pulled straight.
pub const WIRE_NEAR: f64 = 28.0;
const PULL_MAIN: f64 = 18.0;
const PULL: f64 = 10.0;

pub fn grid(n: f64) -> f64 {
    (n / GRID).round() * GRID
}

pub fn grid_up(n: f64) -> f64 {
    (n / GRID).ceil() * GRID
}

/// The middle of a reroute lies on the grid, not its corner.
pub fn on_grid(kind: &str, n: f64) -> f64 {
    let half = if kind == kind::REROUTE { DOT / 2.0 } else { 0.0 };
    grid(n + half) - half
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wire {
    pub from: Socket,
    pub to: Socket,
    pub flow: Flow,
    pub line: Vec<[f64; 2]>,
    /// From header to header.
    pub main: bool,
}

pub struct Board<'a> {
    pub wiring: Wiring<'a>,
    pub graph: &'a Graph,
    pub shapes: BTreeMap<ItemId, Shape>,
}

impl<'a> Board<'a> {
    pub fn new(project: &'a Project, graph: GraphId, sizes: &Sizes) -> Option<Self> {
        let wiring = project.wiring(graph)?;
        let shapes = wiring.graph.nodes().iter().map(|n| (n.id, shape(&wiring, n.id, sizes))).collect();
        Some(Self { graph: wiring.graph, wiring, shapes })
    }

    fn kind(&self, node: ItemId) -> &str {
        self.graph.node(node).map_or("", |n| n.kind.as_str())
    }

    pub fn is_frame(&self, node: ItemId) -> bool {
        self.graph.is_kind(node, kind::FRAME)
    }

    pub fn size(&self, node: ItemId) -> [f64; 2] {
        self.shapes.get(&node).map_or([0.0; 2], |s| s.size)
    }

    pub fn width(&self, node: ItemId) -> f64 {
        self.size(node)[0]
    }

    fn plug(&self, side: Side, socket: &Socket) -> Option<&Plug> {
        self.shapes.get(&socket.node)?.plug(side, socket)
    }

    /// How far down its node a socket is. One that is not shown now lies on the header.
    fn down(&self, side: Side, socket: &Socket) -> f64 {
        self.plug(side, socket).map_or(HEAD / 2.0, |p| p.at[1])
    }

    pub fn socket_at(&self, side: Side, socket: &Socket) -> [f64; 2] {
        let [x, y] = self.graph.place(socket.node);
        let own = self.plug(side, socket).map(|p| p.at[0]);
        let edge = if side == Side::In { 0.0 } else { self.width(socket.node) };
        [x + own.unwrap_or(edge), y + self.down(side, socket)]
    }

    pub fn wires(&self) -> Vec<Wire> {
        let wire = |l: &app_project::Link| {
            let is_main = |side, socket| self.plug(side, socket).is_some_and(|p| p.main);
            let flow = self.wiring.flow_out(&l.from);
            Wire {
                line: wire::route(self.socket_at(Side::Out, &l.from), self.socket_at(Side::In, &l.to)),
                main: is_main(Side::Out, &l.from) && is_main(Side::In, &l.to) && !flow.is_value(),
                flow,
                from: l.from.clone(),
                to: l.to.clone(),
            }
        };
        self.graph.links.iter().map(wire).collect()
    }

    /// The box around nodes: its corner, and the one across from it.
    pub fn around(&self, nodes: impl IntoIterator<Item = ItemId>) -> Option<[[f64; 2]; 2]> {
        nodes.into_iter().map(|n| (self.graph.place(n), self.size(n))).fold(None, |all, ([x, y], [w, h])| {
            let [low, high] = all.unwrap_or([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]]);
            Some([[low[0].min(x), low[1].min(y)], [high[0].max(x + w), high[1].max(y + h)]])
        })
    }

    /// The nodes that lie in a frame.
    pub fn in_frame(&self, frame: ItemId) -> BTreeSet<ItemId> {
        let ([x, y], [w, h]) = (self.graph.place(frame), self.size(frame));
        let inside = |n: &ItemId| {
            let ([nx, ny], [nw, nh]) = (self.graph.place(*n), self.size(*n));
            nx >= x && ny >= y && nx + nw <= x + w && ny + nh.min(ROW_GAP) <= y + h
        };
        self.graph.nodes().iter().map(|n| n.id).filter(|n| !self.is_frame(*n) && inside(n)).collect()
    }

    /// These nodes, and what lies in the frames among them.
    pub fn with_framed(&self, nodes: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
        let frames = nodes.iter().filter(|n| self.is_frame(**n)).flat_map(|n| self.in_frame(*n));
        nodes.iter().copied().chain(frames).collect()
    }

    /// How high a node must lie for the wire into it to be level.
    pub fn level(&self, from: &Socket, to: &Socket) -> f64 {
        self.graph.place(from.node)[1] + self.down(Side::Out, from) - self.down(Side::In, to)
    }

    /// Where a node goes on a wire of this kind, when it has no wires yet.
    pub fn fits_on(&self, node: ItemId, flow: Flow) -> bool {
        Edit::way_through(self.wiring.project, self.graph.id, node, flow).is_some()
    }

    /// It fits on the wire, and what comes out of it then fits where the wire goes.
    fn fits_between(&self, node: ItemId, wire: &Wire) -> bool {
        let way = Edit::way_through(self.wiring.project, self.graph.id, node, wire.flow);
        way.is_some_and(|(_, out)| self.wiring.flow_out(&out).fits(self.wiring.flow_in(&wire.to)))
    }

    pub fn is_free(&self, node: ItemId) -> bool {
        !self.graph.links.iter().any(|l| l.from.node == node || l.to.node == node)
    }

    /// Which output of this node goes on when it was pulled out of `from` and is let go on another wire of `from`.
    pub fn branch(&self, node: ItemId, from: &Socket) -> Option<Socket> {
        let flow = self.wiring.flow_out(from);
        let ports = self.wiring.ports_out(node).into_iter();
        ports.map(|p| Socket::new(node, p.key.as_str())).find(|s| self.wiring.flow_out(s).is_near(flow))
    }

    /// The wire a node would go on, let go here. `from` = the output it was pulled out of. `loose` = he just took it
    /// out of its chain, so other wires on it do not matter.
    pub fn wire_under(
        &self,
        node: ItemId,
        point: [f64; 2],
        (from, loose): (Option<&Socket>, bool),
        zoom: f64,
    ) -> Option<Wire> {
        let ([x, y], [w, h], room) = (self.graph.place(node), self.size(node), 6.0 / zoom);
        let around = [[x - room, y - room], [x + w + room, y + h + room]];
        let fits = |wire: &Wire| match from {
            Some(from) => wire.from == *from && self.branch(node, from).is_some(),
            None => (loose || self.is_free(node)) && self.fits_between(node, wire),
        };
        let own = |wire: &Wire| wire.from.node == node || wire.to.node == node;
        let near = self.wires().into_iter().filter(|w| !own(w) && fits(w)).filter_map(|wire| {
            let far = wire::distance(point, &wire.line);
            (far <= WIRE_NEAR / zoom || wire::crosses_box(&wire.line, around)).then_some((far, wire))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, wire)| wire)
    }

    /// The wire nearest to a point, when it is near.
    pub fn wire_at(&self, point: [f64; 2], zoom: f64) -> Option<Wire> {
        let far = self.wires().into_iter().map(|wire| (wire::distance(point, &wire.line), wire));
        let near = far.filter(|(d, _)| *d < WIRE_NEAR / zoom).min_by(|a, b| a.0.total_cmp(&b.0));
        near.map(|(_, wire)| wire)
    }

    /// How far nodes really go when he moves them so far: on the grid, but a wire that is nearly level becomes level,
    /// the main stream before the rest.
    pub fn moved(&self, anchor: ItemId, nodes: &BTreeSet<ItemId>, by: [f64; 2], zoom: f64) -> [f64; 2] {
        let ([x, y], kind) = (self.graph.place(anchor), self.kind(anchor));
        let on_grid = [on_grid(kind, x + by[0]) - x, on_grid(kind, y + by[1]) - y];
        let level = |wire: Wire| {
            let [out, into] = [&wire.from, &wire.to].map(|s| nodes.contains(&s.node));
            let (a, b) = (wire.line.first()?[1], wire.line.last()?[1]);
            (out != into).then_some((if out { b - a } else { a - b }, wire.main))
        };
        let levels: Vec<_> = self.wires().into_iter().filter_map(level).collect();
        let pulled = |main: bool, reach: f64| {
            let near = levels.iter().filter(|(d, is_main)| *is_main == main && (d - by[1]).abs() < reach);
            near.map(|(d, _)| *d).min_by(|a, b| (a - by[1]).abs().total_cmp(&(b - by[1]).abs()))
        };
        let snapped = pulled(true, PULL_MAIN / zoom).or_else(|| pulled(false, (PULL / zoom).min(GRID)));
        [on_grid[0], snapped.unwrap_or(on_grid[1])]
    }
}

/// The board of a graph that is being changed.
pub fn board<'a>(e: &'a Edit<'_>, graph: GraphId, sizes: &Sizes) -> Result<Board<'a>, EditError> {
    Board::new(e.project(), graph, sizes).ok_or(EditError::Missing("the graph"))
}

/// Puts nodes this much further.
pub fn shift(
    e: &mut Edit<'_>,
    graph: GraphId,
    nodes: impl IntoIterator<Item = ItemId>,
    by: [f64; 2],
) -> Result<(), EditError> {
    let home = e.graph(graph)?;
    for node in nodes {
        let place = home.places.entry(node).or_default();
        *place = [place[0] + by[0], place[1] + by[1]];
    }
    Ok(())
}

/// What comes after a node goes to the right until there is room.
pub fn make_room(e: &mut Edit<'_>, graph: GraphId, node: ItemId, sizes: &Sizes) -> Result<(), EditError> {
    let now = board(e, graph, sizes)?;
    let after: Vec<_> = now.graph.after(node).into_iter().filter(|n| !now.is_frame(*n)).collect();
    let first = after.iter().map(|n| now.graph.place(*n)[0]).fold(f64::INFINITY, f64::min);
    let missing = now.graph.place(node)[0] + now.width(node) + AFTER - first;
    if missing > 0.0 && first.is_finite() { shift(e, graph, after, [grid_up(missing), 0.0]) } else { Ok(()) }
}

/// Puts a node on the wire that goes into `to`, in line with what feeds it, and makes room for it. `from` = the
/// output it was pulled out of: then it already gets what it needs.
pub fn insert(
    e: &mut Edit<'_>,
    graph: GraphId,
    node: ItemId,
    to: &Socket,
    from: Option<&Socket>,
    sizes: &Sizes,
) -> Result<(), EditError> {
    let was = board(e, graph, sizes)?;
    let wire = was.wires().into_iter().find(|w| w.to == *to).ok_or(EditError::Missing("the wire"))?;
    let branch = from.and_then(|from| was.branch(node, from));
    if let Some(out) = branch {
        e.link(graph, &out, to)?;
    } else {
        e.insert_on(graph, node, to)?;
    }
    settle_beside(e, graph, node, &wire, sizes)
}

fn settle_beside(e: &mut Edit<'_>, graph: GraphId, node: ItemId, wire: &Wire, sizes: &Sizes) -> Result<(), EditError> {
    let now = board(e, graph, sizes)?;
    let source = wire.from.node;
    let [x, y] = now.graph.place(node);
    let own = now.graph.links_into(node).find(|l| l.from == wire.from);
    let level = own.map_or(y, |l| now.level(&l.from, &l.to));
    if now.graph.is_kind(node, kind::REROUTE) {
        let ends = wire.line.first().zip(wire.line.last());
        let straight = ends.is_some_and(|(a, b)| (a[1] - b[1]).abs() < 0.25);
        if straight {
            e.graph(graph)?.places.insert(node, [x, level]);
        }
        return Ok(());
    }
    let x = grid_up(x.max(now.graph.place(source)[0] + now.width(source) + BEFORE));
    e.graph(graph)?.places.insert(node, [x, level]);
    make_room(e, graph, node, sizes)
}

/// Right after another node: it takes over what that one fed, in line with it.
pub fn chain_after(
    e: &mut Edit<'_>,
    graph: GraphId,
    before: ItemId,
    node: ItemId,
    sizes: &Sizes,
) -> Result<bool, EditError> {
    let now = board(e, graph, sizes)?;
    let shown = |p: &&Plug| p.side == Side::Out && p.main && p.flow.is_stream();
    let out = now.shapes.get(&before).and_then(|s| s.plugs.iter().find(shown)).map(|p| (p.socket.clone(), p.flow));
    let Some((out, flow)) = out else { return Ok(false) };
    let wiring = e.project().wiring(graph).ok_or(EditError::Missing("the graph"))?;
    let fits = |into: &Socket| wiring.may_link(&out, into);
    let way = Edit::way_through(e.project(), graph, node, flow).filter(|(into, _)| fits(into));
    // What ends a chain has only a way in, and a group may give something else than it takes: a film for a picture.
    let ways_out = wiring.ports_out(node);
    let turns = ways_out.is_empty() || now.graph.is_kind(node, kind::GROUP);
    let into = || wiring.ports_in(node).iter().map(|p| Socket::new(node, p.key.as_str())).find(|s| turns && fits(s));
    let stream = || ways_out.iter().find(|p| p.flow.is_stream()).map(|p| Socket::new(node, p.key.as_str()));
    let way = way.map(|(into, next)| (into, Some(next))).or_else(|| Some((into()?, stream())));
    let Some((into, next)) = way else { return Ok(false) };
    let fed: Vec<Socket> = now.graph.links_from(before).filter(|l| l.from == out).map(|l| l.to.clone()).collect();
    let passes_on = |next: &Socket| fed.iter().all(|to| wiring.flow_out(next).fits(wiring.flow_in(to)));
    let next = next.filter(passes_on);
    let x = grid_up(now.graph.place(before)[0] + now.width(before) + AFTER);
    for (next, to) in next.iter().flat_map(|next| fed.iter().map(move |to| (next, to))) {
        e.link(graph, next, to)?;
    }
    e.link(graph, &out, &into)?;
    let y = board(e, graph, sizes)?.level(&out, &into);
    e.graph(graph)?.places.insert(node, [x, y]);
    make_room(e, graph, node, sizes)?;
    Ok(true)
}

/// A frame just around these nodes.
pub fn fit_frame(
    e: &mut Edit<'_>,
    graph: GraphId,
    frame: ItemId,
    nodes: &BTreeSet<ItemId>,
    sizes: &Sizes,
) -> Result<(), EditError> {
    let Some([low, high]) = board(e, graph, sizes)?.around(nodes.iter().copied()) else { return Ok(()) };
    let [left, top, more_x, more_y] = FRAME_ROOM;
    let home = e.graph(graph)?;
    home.places.insert(frame, [low[0] - left, low[1] - top]);
    let look = home.looks.entry(frame).or_default();
    look.width = Some((high[0] - low[0] + more_x).max(FRAME_LEAST[0]));
    look.height = Some((high[1] - low[1] + more_y).max(FRAME_LEAST[1]));
    Ok(())
}

/// Puts the whole graph in order: a column for each step from the end, every node level with what feeds it. Frames
/// go with their nodes.
pub fn arrange(e: &mut Edit<'_>, graph: GraphId, sizes: &Sizes) -> Result<(), EditError> {
    let was = board(e, graph, sizes)?;
    let frames: Vec<_> =
        was.graph.nodes().iter().filter(|n| was.is_frame(n.id)).map(|f| (f.id, was.in_frame(f.id))).collect();
    let nodes: Vec<ItemId> = was.graph.nodes().iter().map(|n| n.id).filter(|n| !was.is_frame(*n)).collect();
    let steps = steps_to_end(was.graph, &nodes);
    let mut x = nodes.iter().map(|n| was.graph.place(*n)[0]).fold(f64::INFINITY, f64::min);
    let sizes_of: BTreeMap<ItemId, [f64; 2]> = nodes.iter().map(|n| (*n, was.size(*n))).collect();
    let last = steps.values().max().copied().unwrap_or(0);
    for step in (0..=last).rev() {
        let now = board(e, graph, sizes)?;
        let level = |n: ItemId| {
            let feeds = now.graph.links_into(n).find(|l| steps.get(&l.from.node) > Some(&step));
            feeds.map_or_else(|| on_grid(now.kind(n), now.graph.place(n)[1]), |l| now.level(&l.from, &l.to))
        };
        let mut column: Vec<_> =
            nodes.iter().filter(|n| steps.get(*n) == Some(&step)).map(|n| (level(*n), *n)).collect();
        column.sort_by(|a, b| a.0.total_cmp(&b.0));
        let kinds: Vec<bool> = column.iter().map(|(_, n)| now.graph.is_kind(*n, kind::REROUTE)).collect();
        let (mut floor, mut right) = (f64::NEG_INFINITY, x);
        for ((y, node), is_reroute) in column.into_iter().zip(kinds) {
            let [w, h] = sizes_of.get(&node).copied().unwrap_or_default();
            let place = [on_grid(if is_reroute { kind::REROUTE } else { "" }, x), y.max(floor)];
            e.graph(graph)?.places.insert(node, place);
            floor = grid_up(place[1] + h + ROW_GAP);
            right = right.max(place[0] + w);
        }
        x = grid_up(right + COLUMN_GAP);
    }
    frames.into_iter().try_for_each(|(frame, inside)| fit_frame(e, graph, frame, &inside, sizes))
}

/// How many nodes there are after each one, along the longest way. Both ends of a repeat count as linked.
fn steps_to_end(graph: &Graph, nodes: &[ItemId]) -> BTreeMap<ItemId, usize> {
    let mut steps: BTreeMap<ItemId, usize> = nodes.iter().map(|n| (*n, 0)).collect();
    let ends = graph.repeats.iter().map(|(a, b)| (*a, *b));
    let ways: Vec<_> = graph.links.iter().map(|l| (l.from.node, l.to.node)).chain(ends).collect();
    // A graph has no rings, so this is done after as many turns as its longest way.
    for _ in nodes {
        let mut is_new = false;
        for (from, to) in &ways {
            let wanted = steps.get(to).copied().unwrap_or(0) + 1;
            if let Some(own) = steps.get_mut(from).filter(|own| **own < wanted) {
                *own = wanted;
                is_new = true;
            }
        }
        if !is_new {
            break;
        }
    }
    steps
}
