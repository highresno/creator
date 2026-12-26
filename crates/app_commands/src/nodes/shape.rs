//! What a node is made of, from top to bottom, and where its sockets are. The ONE place for it: the panel draws these
//! rows, and arranging, inserting and framing count with the same sizes.

use app_project::graph::{Flow, IN, NodeLook, OUT, Port, Section, Socket, Wiring, kind};
use app_project::schema::ParamSpec;
use app_project::{Address, Item, ItemId, Name, Project, Thing, ValueKind};
use std::borrow::Cow;
use std::collections::BTreeMap;

pub const WIDTH: f64 = 188.0;
/// Kinds with long names start wider.
const WIDE: f64 = 224.0;
const WIDE_KINDS: &[&str] = &[
    "corner_pin",
    "displace",
    "lens_distortion",
    "lens_straighten",
    "random",
    "set_alpha",
    kind::FILE,
    kind::NAME,
    kind::ENCODE,
    kind::COMP,
    kind::MEDIA,
];
/// How narrow and how wide he can drag one.
pub const WIDTHS: [f64; 2] = [120.0, 640.0];
/// An Inputs or Output node.
const SLIM: f64 = 113.0;
pub const HEAD: f64 = 24.0;
const NEW_ROW: f64 = 17.0;
pub const VALUE_ROW: f64 = 32.0;
const SECTION_ROW: f64 = 26.0;
const BUTTON_ROW: f64 = 32.0;
const FOOT: f64 = 4.0;
/// The dot of a reroute.
pub const DOT: f64 = 14.0;
pub const FRAME: [f64; 2] = [360.0, 220.0];
/// Where the two sockets of a pair stand on their row.
const PAIR: [f64; 2] = [0.28, 0.72];

/// The empty socket that makes a new input, output or line.
pub const NEW: &str = "+";

/// What the panel knows and the project does not: rows that are higher than usual, and the shape of the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Sizes {
    pub rows: BTreeMap<Address, f64>,
    /// Height of the picture for a width of 1.
    pub picture: f64,
}

impl Default for Sizes {
    fn default() -> Self {
        Self { rows: BTreeMap::new(), picture: 9.0 / 16.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    In,
    Out,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// The icon, the name and the main stream.
    Head,
    /// A small picture of what comes out.
    Picture,
    /// The name of a socket.
    Port(Side, Port),
    /// The empty socket.
    New(Side),
    Section {
        section: Section,
        open: bool,
        switch: Option<ParamSpec>,
    },
    /// `dim` = it does nothing as things are.
    Value {
        spec: ParamSpec,
        dim: bool,
    },
    /// A line he can take away and move among the others: a comp or file of a source, or the kind of a rule. `place`
    /// counts from 0.
    Line {
        spec: ParamSpec,
        place: usize,
        of: usize,
        dim: bool,
    },
    /// The button that adds a line.
    AddLine,
    /// What the film is called after it.
    FilmName,
    /// Which file it goes to, or how many there are.
    File,
    /// The button that makes the films, and how far they have come.
    Export,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub row: Row,
    pub top: f64,
    pub high: f64,
}

/// One socket, from the corner of its node.
#[derive(Debug, Clone, PartialEq)]
pub struct Plug {
    pub side: Side,
    pub socket: Socket,
    pub flow: Flow,
    pub at: [f64; 2],
    /// On the header: the main stream, which is kept straight.
    pub main: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    pub size: [f64; 2],
    pub rows: Vec<Placed>,
    pub plugs: Vec<Plug>,
}

impl Shape {
    pub fn plug(&self, side: Side, socket: &Socket) -> Option<&Plug> {
        self.plugs.iter().find(|p| p.side == side && p.socket == *socket)
    }
}

/// May he set how wide it is?
pub fn has_width(kind: &str) -> bool {
    !matches!(kind, kind::IN | kind::FRAME | kind::REROUTE)
}

/// How wide a node of this kind is until he sets it.
pub fn usual_width(kind: &str) -> f64 {
    match kind {
        kind::IN | kind::OUT => SLIM,
        kind::REROUTE => DOT,
        kind::FRAME => FRAME[0],
        kind if WIDE_KINDS.contains(&kind) => WIDE,
        _ => WIDTH,
    }
}

/// An Inputs node that does not show everything.
pub fn is_partial(look: &NodeLook) -> bool {
    look.tidy || look.only.is_some()
}

/// A name that comes with a node, in the size it is written with. Near enough to give it room.
fn words(name: &Name) -> f64 {
    app_labels::name(name, None).chars().count() as f64 * 6.4
}

struct Builder<'a> {
    wiring: &'a Wiring<'a>,
    item: &'a Item,
    look: NodeLook,
    width: f64,
    top: f64,
    shape: Shape,
}

/// The rows and sockets of a node as it is now.
pub fn shape(wiring: &Wiring<'_>, node: ItemId, sizes: &Sizes) -> Shape {
    let Some(item) = wiring.graph.node(node) else { return Shape::default() };
    let look = wiring.graph.look(node);
    let kind = item.kind.as_str();
    match kind {
        kind::FRAME => {
            let size = [look.width.unwrap_or(FRAME[0]), look.height.unwrap_or(FRAME[1])];
            return Shape { size, ..Shape::default() };
        }
        kind::REROUTE => {
            let flow = wiring.flow_out(&Socket::new(node, OUT));
            let plug =
                |side, key, x| Plug { side, socket: Socket::new(node, key), flow, at: [x, DOT / 2.0], main: true };
            let plugs = vec![plug(Side::In, IN, 0.0), plug(Side::Out, OUT, DOT)];
            return Shape { size: [DOT; 2], rows: Vec::new(), plugs };
        }
        _ => {}
    }
    let widest = |ports: &[Port]| ports.iter().map(|p| words(&p.name) + 40.0).fold(SLIM, f64::max).ceil();
    let width = match kind {
        kind::IN => widest(&wiring.ports_out(node)),
        kind::OUT => look.width.unwrap_or_else(|| widest(&wiring.ports_in(node))),
        _ => look.width.unwrap_or_else(|| usual_width(kind)),
    };
    let mut b = Builder { wiring, item, look, width, top: 0.0, shape: Shape::default() };
    b.row(Row::Head, HEAD);
    if b.look.picture && !b.look.folded {
        b.row(Row::Picture, width * sizes.picture);
    }
    b.ways_out();
    b.ways_in();
    b.values(sizes);
    match kind {
        kind::REPEAT_IN | kind::REPEAT_OUT => b.new_socket(Side::In),
        kind if super::editing::has_lines(kind) && kind != kind::FILE => _ = b.row(Row::AddLine, BUTTON_ROW),
        _ => {}
    }
    match kind {
        kind::NAME => _ = b.row(Row::FilmName, VALUE_ROW),
        kind::FILE => b.films(),
        kind::GROUP if wiring.project.graph_of(item).is_some_and(|g| makes_films(wiring.project, g)) => b.films(),
        _ => {}
    }
    b.done()
}

impl Builder<'_> {
    fn is(&self, kind: &str) -> bool {
        self.item.kind.as_str() == kind
    }

    /// Gives the middle of the row.
    fn row(&mut self, row: Row, high: f64) -> f64 {
        let top = self.top;
        self.shape.rows.push(Placed { row, top, high });
        self.top += high;
        top + high / 2.0
    }

    fn has_wire(&self, side: Side, socket: &Socket) -> bool {
        match side {
            Side::In => self.wiring.link_to(socket).is_some(),
            Side::Out => self.wiring.graph.links_from(socket.node).any(|l| l.from == *socket),
        }
    }

    fn plug(&mut self, side: Side, socket: Socket, flow: Flow, y: f64, main: bool) {
        let x = if side == Side::In { 0.0 } else { self.width };
        self.shape.plugs.push(Plug { side, socket, flow, at: [x, y], main });
    }

    fn port(&mut self, side: Side, port: Port, main: bool) {
        let (socket, flow) = (Socket::new(self.item.id, port.key.as_str()), port.flow);
        if main {
            return self.plug(side, socket, flow, HEAD / 2.0, true);
        }
        if self.look.tidy && !self.look.folded && !self.has_wire(side, &socket) {
            return;
        }
        let y = self.row(Row::Port(side, port), HEAD);
        self.plug(side, socket, flow, y, false);
    }

    fn new_socket(&mut self, side: Side) {
        if !self.look.tidy {
            let y = self.row(Row::New(side), NEW_ROW);
            self.plug(side, Socket::new(self.item.id, NEW), Flow::Any, y, false);
        }
    }

    fn ways_out(&mut self) {
        let ports = self.wiring.ports_out(self.item.id);
        let is_shown = |port: &Port| {
            let linked = self.has_wire(Side::Out, &Socket::new(self.item.id, port.key.as_str()));
            !self.is(kind::IN)
                || linked
                || self.look.only.as_ref().is_some_and(|o| *o == port.key)
                || !is_partial(&self.look)
        };
        let on_header = |port: &Port| match self.item.kind.as_str() {
            kind::IN => port.key.as_str() == OUT,
            kind::GROUP | kind::REPEAT_IN | kind::REPEAT_OUT => port.flow.is_stream(),
            _ => port.key.as_str() == OUT,
        };
        let main = ports.iter().position(on_header);
        let shown: Vec<_> =
            ports.iter().enumerate().filter(|(_, p)| is_shown(p)).map(|(i, p)| (i, p.clone())).collect();
        for (i, port) in shown {
            self.port(Side::Out, port, Some(i) == main);
        }
        if self.is(kind::IN) && !is_partial(&self.look) {
            self.new_socket(Side::Out);
        }
    }

    /// The first picture sits on the header, level with the one going out.
    fn ways_in(&mut self) {
        let ports = self.wiring.ports_in(self.item.id);
        let of_group = self.is(kind::OUT) && self.wiring.graph.is_group();
        let main = if of_group { ports.iter().position(|p| p.flow.is_stream()) } else { Some(0) };
        for (i, port) in ports.into_iter().enumerate() {
            self.port(Side::In, port, Some(i) == main);
        }
        if of_group {
            self.new_socket(Side::In);
        }
    }

    fn films(&mut self) {
        self.row(Row::File, VALUE_ROW);
        self.row(Row::Export, BUTTON_ROW);
    }

    /// The place of a value among the lines of the node, when it is one that says what the line is.
    fn line(&self, key: &str) -> Option<(usize, usize)> {
        let lines = self.wiring.graph.list(self.item.id);
        let is_of_films = kind::is_for_files(self.item.kind.as_str());
        Some((lines.iter().position(|l| is_of_films && l.key.as_str() == key)?, lines.len()))
    }

    fn value(&mut self, spec: Cow<'_, ParamSpec>, sizes: &Sizes) {
        let sockets = self.sockets_of(&spec);
        if self.look.tidy && !self.look.folded && !sockets.iter().any(|s| self.has_wire(Side::In, s)) {
            return;
        }
        let (flow, at) = (Flow::of(&spec), Address::new(Thing::Item(self.item.id), &spec.key));
        let high = sizes.rows.get(&at).copied().unwrap_or(VALUE_ROW);
        let dim = self.wiring.is_idle(self.item.id, &spec.key);
        let top = self.top;
        let row = match self.line(&spec.key) {
            Some((place, of)) => Row::Line { spec: spec.into_owned(), place, of, dim },
            None => Row::Value { spec: spec.into_owned(), dim },
        };
        self.row(row, high);
        for (i, socket) in sockets.iter().enumerate() {
            let part = if sockets.len() > 1 { PAIR[i.min(1)] } else { 0.5 };
            self.plug(Side::In, socket.clone(), flow, top + part * high.min(VALUE_ROW), false);
        }
    }

    fn sockets_of(&self, spec: &ParamSpec) -> Vec<Socket> {
        let node = self.item.id;
        match (Flow::of(spec), spec.kind()) {
            (Flow::Other, _) => Vec::new(),
            (_, ValueKind::Pair) => vec![Socket::part(node, &spec.key, 0), Socket::part(node, &spec.key, 1)],
            _ => vec![Socket::new(node, &spec.key)],
        }
    }

    fn values(&mut self, sizes: &Sizes) {
        let project = self.wiring.project;
        let inner =
            if self.is(kind::GROUP) { project.graph_of(self.item).and_then(|g| project.graph(g)) } else { None };
        let mut now: Option<(&Section, bool)> = None;
        let mut rows = project.rows(Thing::Item(self.item.id));
        // Its subfolders stand under the folder they go into, with the button for one more.
        let after = if self.is(kind::FILE) { rows.iter().position(|s| s.key == "if_file_exists") } else { None };
        let after = after.map(|at| rows.remove(at));
        for spec in rows {
            let key = inner.and_then(|g| g.input(&spec.key)).and_then(|i| i.section.as_ref());
            let section = inner.zip(key).and_then(|(g, key)| g.section(key.as_str()));
            if section.map(|s| &s.key) != now.map(|(s, ..)| &s.key) {
                now = section.map(|s| (s, self.section(s)));
            }
            let Some((section, open)) = now else {
                self.value(spec, sizes);
                continue;
            };
            if open && section.switch.as_ref().is_none_or(|s| s.as_str() != spec.key) {
                self.value(spec, sizes);
                continue;
            }
            // What is not shown keeps its wires on the line of its section.
            let y = self.shape.rows.last().map_or(0.0, |r| r.top + r.high / 2.0);
            let is_switch = section.switch.as_ref().is_some_and(|s| s.as_str() == spec.key);
            for socket in self.sockets_of(&spec) {
                if is_switch || self.has_wire(Side::In, &socket) {
                    self.plug(Side::In, socket, Flow::of(&spec), y, false);
                }
            }
        }
        if let Some(spec) = after {
            self.row(Row::AddLine, BUTTON_ROW);
            self.value(spec, sizes);
        }
    }

    /// The line of a section. Is it open?
    fn section(&mut self, section: &Section) -> bool {
        let open = section.closed == self.look.turned.contains(&section.key);
        let switch = section.switch.as_ref().and_then(|key| {
            let at = Address::new(Thing::Item(self.item.id), key.as_str());
            self.wiring.project.spec(&at).map(Cow::into_owned)
        });
        self.row(Row::Section { section: section.clone(), open, switch }, SECTION_ROW);
        open
    }

    fn done(mut self) -> Shape {
        if self.look.folded {
            self.fold();
        } else {
            self.top += FOOT;
        }
        self.shape.size = [self.width, self.top];
        self.shape
    }

    /// Only the header, with the sockets that are used and the first on each side.
    fn fold(&mut self) {
        let mut plugs = std::mem::take(&mut self.shape.plugs);
        plugs.retain(|p| p.socket.key.as_str() != NEW);
        for side in [Side::In, Side::Out] {
            let first = plugs.iter().find(|p| p.side == side).map(|p| p.socket.clone());
            let of_side = plugs.iter().filter(|p| p.side == side);
            let kept: Vec<_> =
                of_side.filter(|p| Some(&p.socket) == first.as_ref() || self.has_wire(side, &p.socket)).collect();
            let count = kept.len() as f64 + 1.0;
            let placed = kept.into_iter().enumerate().map(|(i, p)| {
                let y = HEAD * (i as f64 + 1.0) / count;
                Plug { at: [p.at[0], y], ..p.clone() }
            });
            self.shape.plugs.extend(placed);
        }
        self.shape.rows.truncate(1);
        self.top = HEAD;
    }
}

/// Is there an Output folder in this graph, or in a group in it?
fn makes_films(project: &Project, graph: app_project::GraphId) -> bool {
    let nodes = || project.graph(graph).filter(|g| g.makes_files).map_or(&[][..], |g| g.nodes());
    nodes().iter().any(|n| n.kind.as_str() == kind::FILE)
        || nodes()
            .iter()
            .any(|n| n.kind.as_str() == kind::GROUP && project.graph_of(n).is_some_and(|g| makes_films(project, g)))
}

/// What a name on a node belongs to: the name of a group is the group's own.
pub fn named(project: &Project, item: &Item) -> Thing {
    let inner = project.graph_of(item).filter(|_| item.kind.as_str() == kind::GROUP);
    inner.map_or(Thing::Item(item.id), Thing::Graph)
}

/// The Inputs and Output node and a reroute are always called the same.
pub fn has_name(kind: &str) -> bool {
    !matches!(kind, kind::IN | kind::OUT | kind::REROUTE)
}
