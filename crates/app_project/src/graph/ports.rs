//! Which sockets a node has now, and what goes through them. Some come from lists of his: the inputs of a group, the
//! lines of a menu, what goes round in a repeat.

use super::{Entry, Flow, Graph, IN, LONGEST, Link, OUT, PICK, ROUND, Socket, kind};
use crate::schema::{self, Choices, DefaultValue, GRAPH, ParamSpec};
use crate::{Family, GraphId, Item, ItemId, MediaKind, Name, ParamKey, Project, Thing, Value};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

/// A way in for a picture, or a way out.
#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub key: ParamKey,
    pub name: Name,
    pub flow: Flow,
}

fn port(key: &str, word: &str, flow: Flow) -> Port {
    Port { key: ParamKey::new(key), name: Name::Word(format!("port.{word}").into()), flow }
}

fn of_entry(entry: &Entry) -> Port {
    Port { key: entry.key.clone(), name: entry.name.clone(), flow: entry.flow }
}

/// The description of a line of a list, as a value of its node.
fn entry_spec(entry: &Entry) -> ParamSpec {
    let feel = super::InputRange::default();
    ParamSpec {
        key: entry.key.as_str().to_owned().into(),
        name: Some(entry.name.clone()),
        per_pixel: entry.flow == Flow::Number,
        ..ParamSpec::new("", DefaultValue::Own(entry.flow.start())).feel(feel.drag, feel.snap, feel.decimals)
    }
}

impl Project {
    /// The graph a node or an effect points at.
    pub fn graph_of(&self, item: &Item) -> Option<GraphId> {
        match item.params.get(GRAPH).map(|p| &p.base) {
            Some(Value::Ref(Some(Thing::Graph(id)))) => Some(*id),
            _ => None,
        }
    }

    /// The effects and group nodes that use a graph.
    pub fn users(&self, graph: GraphId) -> Vec<ItemId> {
        let uses = |i: &&Item| self.graph_of(i) == Some(graph);
        let layers = self.comps().flat_map(|c| c.layers()).flat_map(|l| l.items.of(Family::Effect));
        let nodes = self.graphs().flat_map(|g| g.nodes());
        layers.chain(nodes).filter(uses).map(|i| i.id).collect()
    }

    /// Does everything that uses this graph lie in one that makes files?
    pub(crate) fn is_only_in_files(&self, graph: GraphId) -> bool {
        let makes_files = |user: &ItemId| match self.holder(*user) {
            Some(Thing::Graph(g)) => self.graph(g).is_some_and(|g| g.makes_files),
            _ => false,
        };
        self.users(graph).iter().all(makes_files)
    }

    /// Is this graph the other one, or in it somewhere?
    pub fn graph_holds(&self, outer: GraphId, inner: GraphId) -> bool {
        let (mut seen, mut next) = (std::collections::BTreeSet::new(), vec![outer]);
        while let Some(id) = next.pop() {
            if id == inner {
                return true;
            }
            if seen.insert(id) {
                next.extend(self.graph(id).into_iter().flat_map(|g| g.nodes()).filter_map(|n| self.graph_of(n)));
            }
        }
        false
    }

    /// The values a part has from a list of his, after the ones its kind has.
    pub(crate) fn made_specs(&self, item: &Item) -> Vec<ParamSpec> {
        let inner = || self.graph_of(item).and_then(|g| self.graph(g));
        let entries = || -> Vec<Entry> {
            let holder = self.holder(item.id);
            let graph = if let Some(Thing::Graph(g)) = holder { self.graph(g) } else { None };
            graph.map_or_else(Vec::new, |g| g.list(item.id).to_vec())
        };
        match item.kind.as_str() {
            kind::EFFECT => inner().into_iter().flat_map(|g| g.inputs.iter().map(|i| self.input_spec(g, i))).collect(),
            kind::GROUP => {
                let Some(graph) = inner() else { return Vec::new() };
                let values = graph.inputs.iter().filter(|i| i.flow().is_value());
                values.map(|i| ParamSpec { hidden: false, ..self.input_spec(graph, i) }).collect()
            }
            kind::MENU => {
                let entries = entries();
                let choices: Vec<_> = entries.iter().map(|e| (e.key.clone(), e.name.clone())).collect();
                let first = entries.first().map_or("", |e| e.key.as_str());
                let pick = ParamSpec {
                    choices: Choices::Own(choices.into()),
                    ..ParamSpec::new(PICK, DefaultValue::Own(Value::choice(first))).not_keyable()
                };
                std::iter::once(pick).chain(entries.iter().map(entry_spec)).collect()
            }
            kind::COMP | kind::MEDIA => {
                entries().iter().flat_map(|e| super::sources::line_specs(&item.kind, e)).collect()
            }
            kind::NAME | kind::FILE => entries().iter().flat_map(|e| super::names::rule_specs(item, e)).collect(),
            kind::REPEAT_IN | kind::REPEAT_OUT => {
                entries().iter().filter(|e| e.flow != Flow::Picture).map(entry_spec).collect()
            }
            _ => Vec::new(),
        }
    }

    /// An input that sets which line of a menu is used has the lines of the menu as they are now.
    fn input_spec(&self, graph: &Graph, input: &super::GraphInput) -> ParamSpec {
        let spec = input.spec();
        if input.flow() != Flow::Choice {
            return spec;
        }
        let from_input = |l: &&super::Link| l.from.key == input.key && graph.is_kind(l.from.node, kind::IN);
        let into_menu = |l: &super::Link| l.to.key.as_str() == PICK && graph.is_kind(l.to.node, kind::MENU);
        let menu = graph.links.iter().filter(from_input).find(|l| into_menu(l)).map(|l| graph.list(l.to.node));
        let Some(lines) = menu else { return spec };
        let choices: Vec<_> = lines.iter().map(|e| (e.key.clone(), e.name.clone())).collect();
        ParamSpec { choices: Choices::Own(choices.into()), ..spec }
    }

    /// Red, green and blue are called hue, saturation and value when that is what they are. A shape can do
    /// less in a mask than on a layer.
    pub(crate) fn reworded(&self, item: &Item, spec: Cow<'static, ParamSpec>) -> Cow<'static, ParamSpec> {
        if spec.key == "combine" && matches!(self.holder(item.id), Some(Thing::Mask(_))) {
            return Cow::Borrowed(&schema::COMBINE_IN_A_MASK);
        }
        let hsv = matches!(item.params.get("color_model").map(|p| &p.base), Some(Value::Choice(c)) if &**c == "hsv");
        let word = match (hsv, spec.key.as_ref()) {
            (true, "channel_1") => "port.hue",
            (true, "channel_2") => "port.saturation",
            (true, "channel_3") => "port.value",
            _ => return spec,
        };
        let around = word == "port.hue";
        Cow::Owned(ParamSpec { name: Some(Name::Word(word.into())), around, ..spec.into_owned() })
    }

    pub(crate) fn points_at_film(&self, value: Option<&Value>) -> bool {
        let Some(Value::Ref(Some(Thing::Media(id)))) = value else { return false };
        self.media_item(*id).is_some_and(|m| m.facts.kind == MediaKind::Video)
    }

    /// The value that is meant when a number is wired through a node: its own main number.
    pub fn main_number(kind: &str) -> Option<&'static str> {
        match kind {
            "math" => Some("math_a"),
            "map_range" => Some("range_value"),
            "number_curve" => Some("curve_value"),
            _ => None,
        }
    }

    /// The value a node that is off hands on: its first number or switch.
    pub fn number_passed_on(kind: &str) -> Option<&'static str> {
        match kind {
            "compare" => Some("compare_a"),
            "boolean_math" => Some("logic_a"),
            "combine_color" => Some("channel_1"),
            "random" => Some("random_min"),
            _ => Self::main_number(kind),
        }
    }

    pub(crate) fn node_spec(&self, item: &Item, key: &str) -> Option<Cow<'static, ParamSpec>> {
        let fixed = item.spec(Family::Node).and_then(|k| schema::item_params(Family::Node, k).find(|s| s.key == key));
        let made = || self.made_specs(item).into_iter().find(|s| s.key == key).map(Cow::Owned);
        fixed.map(|s| self.reworded(item, Cow::Borrowed(s))).or_else(made)
    }

    /// The sockets and wires of a graph, to ask many things about one version of it.
    pub fn wiring(&self, graph: GraphId) -> Option<Wiring<'_>> {
        let graph = self.graph(graph)?;
        let into = graph.links.iter().map(|l| (&l.to, &l.from)).collect();
        Some(Wiring { project: self, graph, into, known: RefCell::default() })
    }
}

/// What comes out of a node that works something out, from what its wires bring. The ONE rule, for the canvas and for
/// what is drawn. `flow` = what comes into a socket, `None` = it has no wire.
pub(super) fn worked_out_flow(
    project: &Project,
    graph: &Graph,
    item: &Item,
    flow: &dyn Fn(&Socket) -> Option<Flow>,
) -> Flow {
    let has = |key: &str| flow(&Socket::new(item.id, key)).is_some();
    let made = match item.kind.as_str() {
        "average" | "scene_time" => return Flow::Number,
        "math" | "map_range" | "separate_color" if has(IN) => return Flow::Picture,
        "switch" if has("a") || has("b") => return Flow::Picture,
        "math" | "map_range" | "separate_color" | "switch" | "value" | "number_curve" | "random" => Flow::Number,
        "compare" | "boolean_math" => Flow::Switch,
        "color" | "combine_color" => Flow::Color,
        kind::MENU => {
            let color = |l: &Link| l.to.key.as_str() != PICK && flow(&l.to) == Some(Flow::Color);
            if graph.links_into(item.id).any(color) { Flow::Color } else { Flow::Number }
        }
        kind::ENCODE => return Flow::File,
        kind::NAME => return flow(&Socket::new(item.id, IN)).unwrap_or(Flow::Any),
        _ => return Flow::Picture,
    };
    // What makes a number makes a picture once a picture sits on one of its numbers.
    let on_a_number = graph.links_into(item.id).any(|l| {
        flow(&l.to) == Some(Flow::Picture) && project.node_spec(item, l.to.key.as_str()).is_some_and(|s| s.per_pixel)
    });
    if on_a_number { Flow::Picture } else { made }
}

/// One graph as it lies on the canvas: which sockets there are and what goes through them.
pub struct Wiring<'a> {
    pub project: &'a Project,
    pub graph: &'a Graph,
    into: HashMap<&'a Socket, &'a Socket>,
    known: RefCell<HashMap<Socket, Flow>>,
}

impl Wiring<'_> {
    /// What a socket gets, if it has a wire.
    pub fn link_to(&self, to: &Socket) -> Option<&Socket> {
        self.into.get(to).copied()
    }

    fn inner(&self, item: &Item) -> Option<&Graph> {
        self.project.graph_of(item).and_then(|g| self.project.graph(g)).map(|g| &**g)
    }

    /// The ways in for pictures. The first one stands on the header.
    pub fn ports_in(&self, node: ItemId) -> Vec<Port> {
        let Some(item) = self.graph.node(node) else { return Vec::new() };
        let picture = |key, word| port(key, word, Flow::Picture);
        match item.kind.as_str() {
            kind::OUT => self.graph.outputs.as_ref().map_or_else(|| vec![picture(IN, "picture")], |o| list_ports(o)),
            kind::REROUTE => vec![port(IN, "any", Flow::Any)],
            kind::NAME => vec![port(IN, "film", Flow::Any)],
            kind::FILE => vec![port(IN, "file", Flow::File)],
            kind::RESIZE | kind::CROP | kind::ENCODE => vec![picture(IN, "picture")],
            kind::GROUP => {
                let Some(inner) = self.inner(item) else { return Vec::new() };
                let own = (!inner.is_group()).then(|| picture(IN, "picture"));
                let made = inner.inputs.iter().filter(|i| !i.flow().is_value());
                let made = made.map(|i| Port { key: i.key.clone(), name: i.name.clone(), flow: i.flow() });
                own.into_iter().chain(made).collect()
            }
            kind::REPEAT_IN | kind::REPEAT_OUT => {
                self.graph.list(node).iter().filter(|e| e.flow == Flow::Picture).map(of_entry).collect()
            }
            "blend" => vec![picture("a", "base"), picture("b", "top")],
            "switch" => vec![picture("a", "off"), picture("b", "on")],
            "math" | "separate_color" | "average" | "set_alpha" | "time_offset" => vec![picture(IN, "picture")],
            "displace" => vec![picture(IN, "picture"), picture("displace_map", "map")],
            kind if schema::effect_nodes().any(|e| e.key == kind) && !schema::makes_picture(kind) => {
                vec![picture(IN, "picture")]
            }
            _ => Vec::new(),
        }
    }

    /// The ways out.
    pub fn ports_out(&self, node: ItemId) -> Vec<Port> {
        let Some(item) = self.graph.node(node) else { return Vec::new() };
        let hsv = matches!(item.params.get("color_model").map(|p| &p.base), Some(Value::Choice(c)) if &**c == "hsv");
        let names: &[(&str, &str)] = match item.kind.as_str() {
            kind::OUT | kind::FRAME | kind::FILE => &[],
            kind::IN => {
                let own = (!self.graph.is_group()).then(|| port(OUT, "picture", Flow::Picture));
                let made = self.graph.inputs.iter();
                let made = made.map(|i| Port { key: i.key.clone(), name: i.name.clone(), flow: i.flow() });
                return own.into_iter().chain(made).collect();
            }
            kind::GROUP => {
                let inner = self.inner(item);
                return inner.map_or_else(Vec::new, |g| {
                    let whole = || vec![port(OUT, "picture", Flow::Picture)];
                    g.outputs.as_ref().map_or_else(whole, |o| list_ports(o))
                });
            }
            kind::REPEAT_IN => {
                let round = port(ROUND, "round", Flow::Number);
                return self.graph.list(node).iter().map(of_entry).chain([round]).collect();
            }
            kind::REPEAT_OUT => return list_ports(self.graph.list(node)),
            "separate_color" if hsv => &[("r", "hue"), ("g", "saturation"), ("b", "value"), ("a", "alpha")],
            "separate_color" => &[("r", "red"), ("g", "green"), ("b", "blue"), ("a", "alpha")],
            "scene_time" => &[("sec", "seconds"), ("frame", "frame")],
            "coordinates" => &[("xy", "x_and_y"), ("x", "x"), ("y", "y"), ("dist", "distance"), ("angle", "angle")],
            _ => &[(OUT, "result")],
        };
        names.iter().map(|(key, word)| port(key, word, self.flow_out(&Socket::new(node, key)))).collect()
    }

    /// What comes out of a socket.
    pub fn flow_out(&self, socket: &Socket) -> Flow {
        if let Some(flow) = self.known.borrow().get(socket) {
            return *flow;
        }
        // Until it is known, so that a ring in a graph that is not checked yet comes to an end.
        self.known.borrow_mut().insert(socket.clone(), Flow::Any);
        let flow = self.graph.node(socket.node).map_or(Flow::Any, |item| self.find_flow(item, socket));
        self.known.borrow_mut().insert(socket.clone(), flow);
        flow
    }

    fn find_flow(&self, item: &Item, socket: &Socket) -> Flow {
        let key = socket.key.as_str();
        let into = |to: &Socket| self.link_to(to).map(|from| self.flow_out(from));
        let named = |list: &[Entry]| list.iter().find(|e| e.key == socket.key).map_or(Flow::Any, |e| e.flow);
        match item.kind.as_str() {
            kind::OUT | kind::FRAME | kind::FILE => Flow::Any,
            kind::IN if key == OUT => Flow::Picture,
            kind::IN => self.graph.input(key).map_or(Flow::Any, super::GraphInput::flow),
            kind if Project::passes_all(kind) => into(&Socket::new(item.id, IN)).unwrap_or(Flow::Any),
            kind::GROUP => {
                let outputs = |g: &Graph| g.outputs.as_ref().map_or(Flow::Picture, |o| named(o));
                self.inner(item).map_or(Flow::Any, outputs)
            }
            kind::REPEAT_IN if key == ROUND => Flow::Number,
            kind::REPEAT_IN | kind::REPEAT_OUT => named(self.graph.list(item.id)),
            _ => worked_out_flow(self.project, self.graph, item, &into),
        }
    }

    /// What a socket wants to have.
    pub fn flow_in(&self, socket: &Socket) -> Flow {
        let Some(item) = self.graph.node(socket.node) else { return Flow::Other };
        let ports = self.ports_in(socket.node);
        let as_port = ports.iter().find(|p| p.key == socket.key && socket.part.is_none()).map(|p| p.flow);
        as_port.unwrap_or_else(|| {
            self.project.node_spec(item, socket.key.as_str()).map_or(Flow::Other, |s| self.flow_of(&s))
        })
    }

    /// What decides how a film is made can be set from outside the group it lies in, and by nothing else.
    fn flow_of(&self, spec: &ParamSpec) -> Flow {
        let from_outside = spec.setting && self.graph.makes_files && self.graph.is_group();
        if from_outside && !matches!(spec.kind(), crate::ValueKind::Ref(_)) {
            Flow::of_setting(spec)
        } else {
            Flow::of(spec)
        }
    }

    /// May this output feed a value that decides how a film is made? Only an input of the graph that is such a value too,
    /// and has no choice the other lacks.
    fn may_set(&self, from: &Socket, to: &Socket) -> bool {
        let Some(input) = self.input_behind(from, 0) else { return false };
        let spec = self.graph.node(to.node).and_then(|n| self.project.node_spec(n, to.key.as_str()));
        let knows = |spec: &ParamSpec| input.choices.iter().all(|(code, _)| spec.choices.has(code.as_str()));
        input.setting && spec.is_some_and(|s| knows(&s))
    }

    fn input_behind(&self, from: &Socket, depth: usize) -> Option<&super::GraphInput> {
        if self.graph.is_kind(from.node, kind::REROUTE) && depth < LONGEST {
            return self.input_behind(self.link_to(&Socket::new(from.node, IN))?, depth + 1);
        }
        self.graph.input(from.key.as_str()).filter(|_| self.graph.is_kind(from.node, kind::IN))
    }

    fn is_setting(&self, socket: &Socket) -> bool {
        let spec = self.graph.node(socket.node).and_then(|n| self.project.node_spec(n, socket.key.as_str()));
        spec.is_some_and(|s| s.setting)
    }

    /// Whether a picture that is wired to this value counts pixel by pixel.
    pub fn follows_pixels(&self, socket: &Socket) -> bool {
        self.graph
            .node(socket.node)
            .and_then(|n| self.project.node_spec(n, socket.key.as_str()))
            .is_some_and(|s| s.per_pixel)
    }

    /// Values that do nothing as the node is wired now. They are shown dimmed.
    pub fn is_idle(&self, node: ItemId, key: &str) -> bool {
        let Some(item) = self.graph.node(node) else { return false };
        let has = |key: &str| self.link_to(&Socket::new(node, key)).is_some();
        match (item.kind.as_str(), key) {
            ("math", "math_a") | ("map_range", "range_value") | ("separate_color", "color") => has(IN),
            ("map_range", "blend" | "amount") => !has(IN),
            ("switch", "when_off" | "when_on") => has("a") || has("b"),
            ("combine_color", "channel_alpha") => {
                !["channel_1", "channel_2", "channel_3", "channel_alpha"].iter().any(|k| has(k))
            }
            ("boolean_math", "logic_b") => {
                matches!(item.params.get("logic_operation").map(|p| &p.base), Some(Value::Choice(c)) if &**c == "not")
            }
            _ => false,
        }
    }

    /// Every socket a wire can go into: pictures first, then values.
    pub fn sockets_in(&self, node: ItemId) -> Vec<(Socket, Flow)> {
        let ports = self.ports_in(node).into_iter().map(|p| (Socket::new(node, p.key.as_str()), p.flow));
        let values = self.project.rows(Thing::Item(node)).into_iter().flat_map(|spec| {
            let flow = self.flow_of(&spec);
            let pair = spec.kind() == crate::ValueKind::Pair;
            let parts = if pair { vec![Some(0), Some(1)] } else { vec![None] };
            parts.into_iter().map(move |part| (Socket { part, ..Socket::new(node, &spec.key) }, flow))
        });
        ports.chain(values.filter(|(_, f)| *f != Flow::Other)).collect()
    }

    /// May there be a wire from here to there? Never in a ring.
    pub fn may_link(&self, from: &Socket, to: &Socket) -> bool {
        let there = self.ports_out(from.node).iter().any(|p| p.key == from.key);
        if !there || from.node == to.node || self.graph.before(from.node).contains(&to.node) {
            return false;
        }
        let out = self.flow_out(from);
        if !out.fits(self.flow_in(to)) {
            return false;
        }
        let sets = self.is_setting(to);
        if sets && !self.may_set(from, to)
            || !sets
                && self.input_behind(from, 0).is_some_and(|i| i.setting)
                && !self.graph.is_kind(to.node, kind::REROUTE)
        {
            return false;
        }
        // An empty reroute can already feed several sockets: what comes now must fit them all.
        !self.passes(to.node) || to.key.as_str() != IN || self.fits_after(out, to.node, 0)
    }

    fn passes(&self, node: ItemId) -> bool {
        self.graph.node(node).is_some_and(|n| Project::passes_all(n.kind.as_str()))
    }

    fn fits_after(&self, flow: Flow, node: ItemId, depth: usize) -> bool {
        depth >= LONGEST
            || self.graph.links_from(node).all(|l| {
                if self.passes(l.to.node) && l.to.key.as_str() == IN {
                    self.fits_after(flow, l.to.node, depth + 1)
                } else {
                    flow.fits(self.flow_in(&l.to))
                }
            })
    }
}

fn list_ports(list: &[Entry]) -> Vec<Port> {
    list.iter().map(of_entry).collect()
}
