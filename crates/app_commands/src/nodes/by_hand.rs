//! What he does to the open graph with the pointer that is no command: wires from socket to socket, cuts, reroutes, how
//! large a node is.

use super::board::{FRAME_LEAST, WIRE_NEAR, Wire, grid, on_grid};
use super::editing::wide;
use super::shape::{DOT, NEW, WIDTHS};
use super::wire::crossing;
use crate::App;
use app_project::graph::{Flow, GraphInput, IN, OUT, Wiring, kind};
use app_project::{Edit, EditError, GraphId, ItemId, Name, ParamKey, Socket};
use std::collections::BTreeSet;

/// A cut from one place to another.
pub type Cut = [[f64; 2]; 2];

/// This near the height of an end of the wire a reroute lies level with it. On the screen.
const LEVEL: f64 = 10.0;

pub fn is_new(socket: &Socket) -> bool {
    socket.key.as_str() == NEW
}

/// A wire between these would go in a loop.
pub fn makes_loop(wiring: &Wiring<'_>, from: &Socket, to: &Socket) -> bool {
    from.node == to.node || wiring.graph.before(from.node).contains(&to.node)
}

/// May he let go of a wire here? An empty socket takes whatever a new input, output or line can be.
pub fn may_join(wiring: &Wiring<'_>, from: &Socket, to: &Socket) -> bool {
    if !is_new(from) && !is_new(to) {
        return wiring.may_link(from, to);
    }
    if makes_loop(wiring, from, to) {
        return false;
    }
    match (is_new(from), is_new(to)) {
        (true, false) => wiring.flow_in(to) != Flow::Other,
        (false, _) => {
            let flow = wiring.flow_out(from);
            flow.fits(flow.for_list())
        }
        (true, true) => true,
    }
}

/// What a wire into this empty socket goes on, made now.
fn made_for(e: &mut Edit<'_>, graph: GraphId, from: &Socket, to: &Socket) -> Result<(Socket, Socket), EditError> {
    let mut from = from.clone();
    if is_new(&from) {
        let key = if is_new(to) {
            e.add_input(graph, GraphInput::picture(Name::Word("port.picture".into())))?
        } else {
            e.input_for(graph, to)?
        };
        from.key = key;
    }
    let mut to = to.clone();
    if is_new(&to) {
        let wiring = e.project().wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let flow = wiring.flow_out(&from);
        let is_end = wiring.graph.is_kind(to.node, kind::OUT);
        let flow = if flow == Flow::Any { Flow::Picture } else { flow };
        to.key = if is_end { e.add_output(graph, flow)? } else { e.add_line(graph, to.node, flow, None)? };
    }
    Ok((from, to))
}

impl App {
    /// A wire he let go of on a socket. `was` = where it went before.
    pub fn join(&mut self, from: &Socket, to: &Socket, was: Option<&Socket>) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        if is_new(from) {
            self.no_user_is_locked()?;
        }
        self.store.edit("step.link", self.place(), |e| {
            was.map_or(Ok(()), |was| e.unlink(graph, was))?;
            let (from, to) = made_for(e, graph, from, to)?;
            e.link(graph, &from, &to)
        })
    }

    /// He pulled the wire out of this socket and let go of it over nothing.
    pub fn unplug(&mut self, to: &Socket) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        self.store.edit("nodes.unlink", self.place(), |e| e.unlink(graph, to))
    }

    /// Every wire the knife went through is gone.
    pub fn cut_wires(&mut self, cut: Cut) -> Result<(), EditError> {
        let Some(board) = self.board() else { return Ok(()) };
        let graph = board.graph.id;
        let hit: Vec<_> = board.wires().into_iter().filter(|w| crossing(cut, &w.line).is_some()).collect();
        if hit.is_empty() {
            return Ok(());
        }
        self.store.edit("step.cut_wires", self.place(), |e| hit.iter().try_for_each(|w| e.unlink(graph, &w.to)))
    }

    /// A reroute on every wire the line went through.
    pub fn add_reroutes(&mut self, cut: Cut, zoom: f64) -> Result<(), EditError> {
        let Some(board) = self.board() else { return Ok(()) };
        let graph = board.graph.id;
        let hits = board.wires().into_iter().filter_map(|w| Some((crossing(cut, &w.line)?, w))).collect();
        self.put_reroutes(graph, hits, zoom)
    }

    fn put_reroutes(&mut self, graph: GraphId, on: Vec<([f64; 2], Wire)>, zoom: f64) -> Result<(), EditError> {
        if on.is_empty() {
            return Ok(());
        }
        let half = DOT / 2.0;
        let made = self.store.edit("step.add_nodes", self.place(), |e| {
            let mut made = BTreeSet::new();
            for ([x, y], wire) in &on {
                let ends = [wire.line.first(), wire.line.last()].into_iter().flatten().map(|p| p[1]);
                let nearest = ends.min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).unwrap_or(*y);
                let is_level = (nearest - y).abs() * zoom <= LEVEL;
                let top = if is_level { nearest - half } else { on_grid(kind::REROUTE, y - half) };
                let dot = e.add_node(graph, kind::REROUTE, [on_grid(kind::REROUTE, x - half), top])?;
                e.link(graph, &wire.from, &Socket::new(dot, IN))?;
                e.link(graph, &Socket::new(dot, OUT), &wire.to)?;
                made.insert(dot);
            }
            Ok(made)
        })?;
        self.pick_nodes(made);
        Ok(())
    }

    /// The wire at a point gets a reroute there.
    pub fn add_reroute_at(&mut self, point: [f64; 2], zoom: f64) -> Result<bool, EditError> {
        let Some(wire) = self.board().and_then(|b| b.wire_at(point, zoom)) else { return Ok(false) };
        // The point on the wire that is nearest is found with a small cross.
        let far = WIRE_NEAR / zoom;
        let [x, y] = point;
        let cross = [[[x, y - far], [x, y + far]], [[x - far, y], [x + far, y]]];
        let on = cross.into_iter().filter_map(|c| crossing(c, &wire.line));
        let near = |p: &[f64; 2]| (p[0] - x).hypot(p[1] - y);
        let Some(at) = on.min_by(|a, b| near(a).total_cmp(&near(b))) else { return Ok(false) };
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(false) };
        self.put_reroutes(graph, vec![(at, wire)], zoom)?;
        Ok(true)
    }

    /// He drags the edge of a node: all of them get the same width. Ends with `Store::end_drag`.
    pub fn drag_node_width(&mut self, nodes: &[ItemId], width: f64) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        self.begin("step.node_width")?;
        let width = grid(width).clamp(WIDTHS[0], WIDTHS[1]);
        self.store.drag(|e| wide(e, graph, nodes, Some(width)))
    }

    /// He drags the corner of a frame.
    pub fn drag_frame_size(&mut self, frame: ItemId, size: [f64; 2]) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        self.begin("step.frame_size")?;
        let size = size.map(grid);
        self.store.drag(|e| {
            let look = e.graph(graph)?.looks.entry(frame).or_default();
            look.width = Some(size[0].max(FRAME_LEAST[0]));
            look.height = Some(size[1].max(FRAME_LEAST[1]));
            Ok(())
        })
    }

    fn begin(&mut self, step: &'static str) -> Result<(), EditError> {
        if self.store.is_dragging() { Ok(()) } else { self.store.begin_drag(step, self.place()) }
    }

    /// The nodes that lie in a frame.
    pub fn framed_by(&self, frame: ItemId) -> BTreeSet<ItemId> {
        self.board().map(|b| b.in_frame(frame)).unwrap_or_default()
    }

    /// Makes a frame as large as what lies in it.
    pub fn fit_frame(&mut self, frame: ItemId) -> Result<(), EditError> {
        let (nodes, sizes) = (self.framed_by(frame), self.session.nodes.sizes.clone());
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        self.store.edit("step.fit_frame", self.place(), |e| super::board::fit_frame(e, graph, frame, &nodes, &sizes))
    }

    /// Opens or closes a section on a group node.
    pub fn turn_section(&mut self, node: ItemId, section: &ParamKey) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        self.store.edit("step.turn_section", self.place(), |e| {
            let home = e.graph(graph)?;
            let turned = &mut home.looks.entry(node).or_default().turned;
            match turned.iter().position(|k| k == section) {
                Some(at) => _ = turned.remove(at),
                None => turned.push(section.clone()),
            }
            home.looks.retain(|_, look| *look != Default::default());
            Ok(())
        })
    }
}
