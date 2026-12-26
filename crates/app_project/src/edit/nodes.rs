//! Changes in a graph: nodes and the wires between them. Where things land is worked out by who asks: the project does
//! not know how big a node is on the screen.

use super::Edit;
use crate::graph::{Entry, Flow, GraphInput, IN, Link, ORIGINAL, OUT, PREVIOUS, Socket, kind};
use crate::refs::Refs;
use crate::schema::{self, GRAPH, KEEP_SHAPE};
use crate::{EditError, Family, GraphId, Item, ItemId, Name, Project, Prop, Thing, Value};
use app_time::Fps;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How far apart the ends of a new graph lie, and of a new repeat.
const APART: f64 = 320.0;

fn refused(why: &str) -> EditError {
    EditError::BadValue(why.to_owned())
}

impl Edit<'_> {
    /// A graph for an effect: the picture goes in and out again.
    pub fn new_graph(&mut self, name: Name, fps: Fps) -> Result<GraphId, EditError> {
        let graph = self.add_graph(name, fps);
        let (start, end) = (self.add_node(graph, kind::IN, [0.0; 2])?, self.add_node(graph, kind::OUT, [APART, 0.0])?);
        self.link(graph, &Socket::new(start, OUT), &Socket::new(end, IN))?;
        Ok(graph)
    }

    /// A group with one picture through it, ready to fill.
    pub fn new_group(&mut self, name: Name, fps: Fps) -> Result<GraphId, EditError> {
        let graph = self.add_graph(name, fps);
        self.graph(graph)?.outputs = Some(Vec::new());
        let (start, end) = (self.add_node(graph, kind::IN, [0.0; 2])?, self.add_node(graph, kind::OUT, [APART, 0.0])?);
        let input = self.add_input(graph, GraphInput::picture(Name::Word("port.picture".into())))?;
        let output = self.add_output(graph, Flow::Picture)?;
        self.link(graph, &Socket::new(start, input.as_str()), &Socket::new(end, output.as_str()))?;
        Ok(graph)
    }

    /// A graph where comps come in and files go out. Empty.
    pub fn new_file_graph(&mut self, name: Name, fps: Fps) -> Result<GraphId, EditError> {
        let graph = self.add_graph(name, fps);
        self.graph(graph)?.makes_files = true;
        Ok(graph)
    }

    /// A new node with the default of every value. A menu starts with two lines.
    pub fn add_node(&mut self, graph: GraphId, kind: &str, at: [f64; 2]) -> Result<ItemId, EditError> {
        self.make_room(graph, kind)?;
        let node = self.add_item(Thing::Graph(graph), Family::Node, kind)?;
        let home = self.graph(graph)?;
        home.places.insert(node, at);
        match kind {
            kind::FRAME => {
                let look = home.looks.entry(node).or_default();
                (look.width, look.height) = (Some(360.0), Some(220.0));
            }
            _ => self.begin_list(graph, node, kind)?,
        }
        self.start_node(graph, node)?;
        Ok(node)
    }

    /// Refused when such a node can not lie there. An ordinary group that is only used where files are made becomes one
    /// for that.
    pub(super) fn make_room(&mut self, graph: GraphId, kind: &str) -> Result<(), EditError> {
        let home = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
        if home.may_hold(kind) {
            return Ok(());
        }
        if !home.is_group() || self.project.users(graph).is_empty() || !self.project.is_only_in_files(graph) {
            return Err(refused("this graph can not have such a node"));
        }
        self.graph(graph)?.makes_files = true;
        Ok(())
    }

    /// The lines a new node starts with.
    fn begin_list(&mut self, graph: GraphId, node: ItemId, kind: &str) -> Result<(), EditError> {
        let lines = match kind {
            kind::MENU => 2,
            kind::COMP | kind::MEDIA | kind::NAME => 1,
            _ => 0,
        };
        for _ in 0..lines {
            let line = self.add_line(graph, node, Flow::Number, None)?;
            if kind == kind::NAME {
                self.item(node)?.params.insert(line.as_str(), Prop::fixed(Value::choice(ORIGINAL)));
            }
        }
        Ok(())
    }

    /// A Name that comes after another one goes on with what that says, as long as he has not touched it.
    fn follow_name(&mut self, graph: GraphId, node: ItemId) -> Result<(), EditError> {
        let Some(home) = self.project.graph(graph).filter(|g| g.is_kind(node, kind::NAME)) else { return Ok(()) };
        let is_after = home.before(node).iter().any(|n| home.is_kind(*n, kind::NAME));
        let [only] = home.list(node) else { return Ok(()) };
        let key = only.key.clone();
        let item = self.item(node)?;
        if is_after && item.params.get(key.as_str()).is_some_and(|p| p.base == Value::choice(ORIGINAL)) {
            item.params.insert(key.as_str(), Prop::fixed(Value::choice(PREVIOUS)));
        }
        Ok(())
    }

    /// What a new node has that one from an older project has not. On a layer, what is laid over it stays inside it; in
    /// what makes files there is no shape to keep.
    fn start_node(&mut self, graph: GraphId, node: ItemId) -> Result<(), EditError> {
        if !self.graph(graph)?.makes_files
            && let Some(keeps) = self.item(node)?.params.get_mut(KEEP_SHAPE)
        {
            keeps.base = Value::Bool(true);
        }
        Ok(())
    }

    /// A node that stands for another graph.
    pub fn add_group_node(&mut self, graph: GraphId, inner: GraphId, at: [f64; 2]) -> Result<ItemId, EditError> {
        if self.project.graph_holds(inner, graph) {
            return Err(refused("a group can not hold itself"));
        }
        self.make_room_for_group(graph, inner)?;
        let node = self.add_node(graph, kind::GROUP, at)?;
        self.item(node)?.params.insert(GRAPH, Prop::fixed(Value::Ref(Some(Thing::Graph(inner)))));
        self.settle_item(node);
        Ok(node)
    }

    /// A group that makes files stands only where files are made.
    fn make_room_for_group(&mut self, graph: GraphId, inner: GraphId) -> Result<(), EditError> {
        let inner = self.project.graph(inner).ok_or(EditError::Missing("the graph"))?;
        if inner.makes_files && !inner.is_group() {
            return Err(refused("what makes files and stands alone can not be a group"));
        }
        if inner.makes_files { self.make_room(graph, kind::FILE) } else { Ok(()) }
    }

    /// The two ends of a repeat, with one thing that goes round.
    pub fn add_repeat(&mut self, graph: GraphId, flow: Flow, at: [f64; 2]) -> Result<[ItemId; 2], EditError> {
        let start = self.add_node(graph, kind::REPEAT_IN, at)?;
        let [x, y] = at;
        let end = self.add_node(graph, kind::REPEAT_OUT, [x + APART + 28.0, y])?;
        self.graph(graph)?.repeats.insert(start, end);
        let line = self.add_line(graph, start, flow, None)?;
        self.link(graph, &Socket::new(start, line.as_str()), &Socket::new(end, line.as_str()))?;
        Ok([start, end])
    }

    // ---------- wires ----------

    /// Puts a wire. The one that was in the socket goes.
    pub fn link(&mut self, graph: GraphId, from: &Socket, to: &Socket) -> Result<(), EditError> {
        let wiring = self.project.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        if !wiring.may_link(from, to) {
            return Err(refused("these can not be wired together"));
        }
        self.put_link(graph, from.clone(), to.clone())?;
        self.follow_name(graph, to.node)
    }

    pub(super) fn put_link(&mut self, graph: GraphId, from: Socket, to: Socket) -> Result<(), EditError> {
        let links = &mut self.graph(graph)?.links;
        links.retain(|l| l.to != to);
        links.push(Link { from, to });
        Ok(())
    }

    pub fn unlink(&mut self, graph: GraphId, to: &Socket) -> Result<(), EditError> {
        self.graph(graph)?.links.retain(|l| l.to != *to);
        Ok(())
    }

    /// Puts a wire if it fits, and says if it did.
    fn try_link(&mut self, graph: GraphId, from: &Socket, to: &Socket) -> bool {
        self.link(graph, from, to).is_ok()
    }

    /// Where a wire goes in and comes out when this node is put on it. `None` = it does not fit there.
    pub fn way_through(project: &Project, graph: GraphId, node: ItemId, flow: Flow) -> Option<(Socket, Socket)> {
        let wiring = project.wiring(graph)?;
        let item = wiring.graph.node(node)?;
        let (into, out) = (wiring.ports_in(node), wiring.ports_out(node));
        let first_out = Socket::new(node, out.first()?.key.as_str());
        match item.kind.as_str() {
            kind::IN | kind::OUT | kind::FRAME | kind::REPEAT_IN | kind::REPEAT_OUT => None,
            kind if Project::passes_all(kind) => Some((Socket::new(node, IN), first_out)),
            kind::GROUP => {
                let out = Socket::new(node, out.iter().find(|p| p.flow == flow)?.key.as_str());
                let sockets = wiring.sockets_in(node);
                Some((sockets.into_iter().find(|(_, f)| *f == flow)?.0, out))
            }
            // A picture goes through the picture, a number through the node's own main number.
            kind if matches!(flow, Flow::Picture | Flow::Any) || Project::main_number(kind).is_none() => {
                let fits = flow == Flow::Any || flow == Flow::Picture;
                Some((Socket::new(node, into.first().filter(|_| fits)?.key.as_str()), first_out))
            }
            kind if flow == Flow::Number => Some((Socket::new(node, Project::main_number(kind)?), first_out)),
            _ => None,
        }
    }

    /// Puts a node on the wire that goes into `to`.
    pub fn insert_on(&mut self, graph: GraphId, node: ItemId, to: &Socket) -> Result<(), EditError> {
        let wiring = self.project.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let from = wiring.link_to(to).cloned().ok_or(EditError::Missing("the wire"))?;
        let flow = wiring.flow_out(&from);
        let way = Self::way_through(self.project, graph, node, flow).filter(|_| from.node != node && to.node != node);
        let (into, out) = way.ok_or_else(|| refused("the node does not fit on this wire"))?;
        self.unlink(graph, to)?;
        self.link(graph, &from, &into)?;
        self.link(graph, &out, to)
    }

    /// Takes a node out of its chain: what fed it feeds what it fed, where that fits. It has no wires then.
    pub fn detach(&mut self, graph: GraphId, node: ItemId) -> Result<(), EditError> {
        let wiring = self.project.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let item = wiring.graph.node(node).ok_or(EditError::Missing("the node"))?;
        let first = wiring.ports_in(node).first().and_then(|p| wiring.link_to(&Socket::new(node, p.key.as_str())));
        let number = Project::main_number(item.kind.as_str());
        let number = number.and_then(|key| wiring.link_to(&Socket::new(node, key)));
        let (first, number) = (first.cloned(), number.cloned());
        let fed: Vec<Socket> = wiring.graph.links_from(node).map(|l| l.to.clone()).collect();
        let is_port = |s: &Socket| wiring.ports_in(s.node).iter().any(|p| p.key == s.key);
        let fed: Vec<_> = fed.into_iter().map(|s| (is_port(&s), s)).collect();
        self.graph(graph)?.links.retain(|l| l.from.node != node && l.to.node != node);
        for (port, to) in fed {
            let from = if port { first.as_ref() } else { number.as_ref().or(first.as_ref()) };
            if let Some(from) = from {
                self.try_link(graph, from, &to);
            }
        }
        Ok(())
    }

    /// Both ends of a repeat go together.
    pub fn with_mates(project: &Project, graph: GraphId, nodes: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
        let Some(graph) = project.graph(graph) else { return nodes.clone() };
        nodes.iter().flat_map(|n| [Some(*n), graph.mate(*n)]).flatten().collect()
    }

    /// Deletes nodes and joins what is left of each chain. The Output stays, and so does one Inputs node.
    pub fn delete_nodes(&mut self, graph: GraphId, nodes: &BTreeSet<ItemId>) -> Result<(), EditError> {
        let nodes = Self::with_mates(self.project, graph, nodes);
        let home = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
        let inputs: Vec<_> = home.nodes().iter().filter(|n| n.kind.as_str() == kind::IN).map(|n| n.id).collect();
        let whole = |n: &&ItemId| home.looks.get(n).is_none_or(|l| l.only.is_none() && !l.tidy);
        let last = inputs.iter().all(|n| nodes.contains(n)).then(|| inputs.iter().find(whole).or(inputs.first()));
        let last = last.flatten().copied();
        let stays = |n: &ItemId| Some(*n) == last || home.is_kind(*n, kind::OUT);
        let going: Vec<ItemId> = nodes.iter().copied().filter(|n| !stays(n)).collect();
        let repeats: Vec<_> = home.repeats.iter().filter(|(s, _)| nodes.contains(s)).map(|(s, e)| (*s, *e)).collect();
        for (start, end) in repeats {
            self.dissolve_repeat(graph, start, end)?;
        }
        for node in &going {
            if self.project.graph(graph).is_some_and(|g| g.node(*node).is_some()) {
                self.detach(graph, *node)?;
            }
        }
        let things: Vec<Thing> = going.into_iter().map(Thing::Item).collect();
        self.remove(&things, app_time::Frame(0))?;
        self.forget_nodes(graph)
    }

    /// What was between the ends stays, once: each line goes straight on.
    fn dissolve_repeat(&mut self, graph: GraphId, start: ItemId, end: ItemId) -> Result<(), EditError> {
        for node in [start, end] {
            let home = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
            for line in home.list(node).to_vec() {
                let home = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
                let from = home.link_to(&Socket::new(node, line.key.as_str())).cloned();
                let fed = home.links_from(node).filter(|l| l.from.key == line.key);
                for to in fed.map(|l| l.to.clone()).collect::<Vec<_>>() {
                    match &from {
                        Some(from) => self.put_link(graph, from.clone(), to)?,
                        None => {
                            self.carry_value(node, line.key.as_str(), &to);
                            self.unlink(graph, &to)?;
                        }
                    }
                }
            }
        }
        self.graph(graph)?.repeats.remove(&start);
        Ok(())
    }

    /// Nothing is kept about nodes that are not there.
    fn forget_nodes(&mut self, graph: GraphId) -> Result<(), EditError> {
        let home = self.graph(graph)?;
        let there: BTreeSet<ItemId> = home.nodes().iter().map(|n| n.id).collect();
        home.places.retain(|n, _| there.contains(n));
        home.looks.retain(|n, _| there.contains(n));
        home.lists.retain(|n, _| there.contains(n));
        home.repeats.retain(|a, b| there.contains(a) && there.contains(b));
        Ok(())
    }

    // ---------- lines of a menu and of a repeat ----------

    /// The node that keeps the list: for the end of a repeat that is its start.
    fn list_owner(&self, graph: GraphId, node: ItemId) -> ItemId {
        let home = self.project.graph(graph);
        let start = home.filter(|g| g.is_kind(node, kind::REPEAT_OUT)).and_then(|g| g.mate(node));
        start.unwrap_or(node)
    }

    /// One more line in a menu or a repeat, a comp or file more in a source, or a rule more in a name.
    pub fn add_line(
        &mut self,
        graph: GraphId,
        node: ItemId,
        flow: Flow,
        name: Option<Name>,
    ) -> Result<crate::ParamKey, EditError> {
        let owner = self.list_owner(graph, node);
        let kind = self.project.graph(graph).and_then(|g| g.node(owner)).map(|n| n.kind.clone());
        let of_films = match kind.as_ref().map(crate::ParamKey::as_str) {
            Some(kind) if kind::is_source(kind) => Some(Entry::source(self.new_key("source"))),
            Some(kind::NAME | kind::FILE) => Some(Entry::rule(self.new_key("rule"))),
            _ => None,
        };
        if let Some(line) = of_films {
            let key = line.key.clone();
            self.graph(graph)?.lists.entry(owner).or_default().push(line);
            self.settle_item(owner);
            return Ok(key);
        }
        let menu = self.project.graph(graph).is_some_and(|g| g.is_kind(owner, kind::MENU));
        let flow = if menu { Flow::Number } else { flow.for_list() };
        let key = self.new_key(if menu { "choice" } else { "state" });
        let base = if menu { "item" } else { flow.word() };
        let list = self.graph(graph)?.lists.entry(owner).or_default();
        let name = name.unwrap_or_else(|| Name::next(base, list.iter().map(|e| &e.name)));
        list.push(Entry { key: key.clone(), name, flow });
        let mate = self.project.graph(graph).and_then(|g| g.mate(owner));
        for end in [Some(owner), mate].into_iter().flatten() {
            self.settle_item(end);
        }
        Ok(key)
    }

    /// Never the last one of a menu or a repeat.
    pub fn remove_line(&mut self, graph: GraphId, node: ItemId, key: &str) -> Result<(), EditError> {
        let owner = self.list_owner(graph, node);
        let home = self.graph(graph)?;
        let is_of_films = home.node(owner).is_some_and(|n| kind::is_for_files(n.kind.as_str()));
        let list = home.lists.get_mut(&owner).ok_or(EditError::Missing("the list"))?;
        if list.len() < 2 && !is_of_films {
            return Err(refused("a list keeps one line"));
        }
        list.retain(|e| e.key.as_str() != key);
        let ends = [Some(owner), home.mate(owner)];
        let gone = |s: &Socket| s.key.as_str() == key && ends.contains(&Some(s.node));
        home.links.retain(|l| !gone(&l.from) && !gone(&l.to));
        Ok(())
    }

    pub fn lines(&mut self, graph: GraphId, node: ItemId) -> Result<&mut Vec<Entry>, EditError> {
        let owner = self.list_owner(graph, node);
        self.graph(graph)?.lists.get_mut(&owner).ok_or(EditError::Missing("the list"))
    }

    /// A key that no other list, input or output has.
    pub(super) fn new_key(&mut self, of: &str) -> crate::ParamKey {
        let id: ItemId = self.new_id();
        crate::ParamKey::new(&format!("{of}.{}", crate::AnyId::number(id)))
    }

    // ---------- copies ----------

    /// Copies nodes into a graph, from this project or another one. Wires between them stay, wires to the rest do not,
    /// except to an input: in another graph that becomes the input with the same name and kind, or a new one.
    pub fn copy_nodes(
        &mut self,
        from: &Project,
        source: GraphId,
        nodes: &BTreeSet<ItemId>,
        to: GraphId,
        by: [f64; 2],
    ) -> Result<BTreeMap<ItemId, ItemId>, EditError> {
        let home = from.graph(source).ok_or(EditError::Missing("the graph"))?;
        let nodes = Self::with_mates(from, source, nodes);
        let mut new = BTreeMap::new();
        let mut copies = Vec::new();
        let there = self.project.graph(to).ok_or(EditError::Missing("the graph"))?;
        let makes_files = there.makes_files;
        let fits = |kind: &str| kind != kind::OUT && there.may_hold(kind);
        let fits: Vec<_> = home.nodes().iter().filter(|n| nodes.contains(&n.id) && fits(n.kind.as_str())).collect();
        for item in fits {
            let inner = from.graph_of(item);
            let is_for_files = |g: GraphId| from.graph(g).is_some_and(|g| g.makes_files);
            if inner.is_some_and(|g| self.project.graph_holds(g, to) || is_for_files(g) && !makes_files) {
                continue;
            }
            let id: ItemId = self.new_id();
            new.insert(item.id, id);
            copies.push(Item { id, ..item.clone() });
        }
        let ports = self.ports_for_copy(home, source, to, &new)?;
        let there = |thing: Thing| self.project.has(thing).then_some(thing);
        let change = |thing: Thing| match thing {
            Thing::Item(id) => new.get(&id).copied().map(Thing::Item).or_else(|| there(thing)),
            _ => there(thing),
        };
        copies.iter_mut().for_each(|c| c.change_refs(&change));
        for item in &mut copies {
            for (_, prop) in item.params.iter_mut() {
                prop.keys.iter_mut().for_each(|k| k.id = self.new_id());
                prop.expression.iter_mut().for_each(|e| e.seed = None);
                retime(prop, home.fps, self.project.graph(to).map_or(home.fps, |g| g.fps));
            }
        }
        let key = |s: &Socket| ports.get(&s.key).filter(|_| home.is_kind(s.node, kind::IN)).unwrap_or(&s.key).clone();
        let links = home.links.iter().filter_map(|l| {
            let from = Socket { node: *new.get(&l.from.node)?, key: key(&l.from), part: l.from.part };
            Some(Link { from, to: Socket { node: *new.get(&l.to.node)?, ..l.to.clone() } })
        });
        let into = self.graph(to)?;
        into.links.extend(links);
        for (old, id) in &new {
            let [x, y] = home.place(*old);
            into.places.insert(*id, [x + by[0], y + by[1]]);
            if let Some(look) = home.looks.get(old) {
                let mut look = look.clone();
                look.only = look.only.map(|k| ports.get(&k).cloned().unwrap_or(k));
                into.looks.insert(*id, look);
            }
            if let Some(list) = home.lists.get(old) {
                into.lists.insert(*id, list.clone());
            }
            if let Some(end) = home.repeats.get(old).and_then(|end| new.get(end)) {
                into.repeats.insert(*id, *end);
            }
        }
        into.items.of_mut(Family::Node).extend(copies);
        for id in new.values() {
            self.file(*id, crate::Home::Holder(Thing::Graph(to)));
            self.settle_item(*id);
        }
        Ok(new)
    }

    /// Which input here stands for which one there.
    fn ports_for_copy(
        &mut self,
        home: &crate::Graph,
        source: GraphId,
        to: GraphId,
        new: &BTreeMap<ItemId, ItemId>,
    ) -> Result<BTreeMap<crate::ParamKey, crate::ParamKey>, EditError> {
        let mut ports = BTreeMap::new();
        let views: Vec<_> =
            home.nodes().iter().filter(|n| n.kind.as_str() == kind::IN && new.contains_key(&n.id)).collect();
        let same_graph = source == to && self.project.graph(to).is_some_and(|g| g.inputs == home.inputs);
        if same_graph || views.is_empty() {
            return Ok(ports);
        }
        let shown = |key: &crate::ParamKey| views.iter().any(|v| home.look(v.id).only.is_none_or(|o| o == *key));
        for input in home.inputs.iter().filter(|i| shown(&i.key)) {
            let here = self.project.graph(to).ok_or(EditError::Missing("the graph"))?;
            let same = here.inputs.iter().find(|i| i.name == input.name && i.flow() == input.flow());
            let key = match same.map(|i| i.key.clone()) {
                Some(key) => key,
                None => self.add_input(to, GraphInput { section: None, ..input.clone() })?,
            };
            ports.insert(input.key.clone(), key);
        }
        Ok(ports)
    }

    /// The same graph once more, for one user alone.
    pub fn copy_graph(&mut self, from: &Project, graph: GraphId, name: Name) -> Result<GraphId, EditError> {
        let old = from.graph(graph).ok_or(EditError::Missing("the graph"))?;
        let copy = self.add_graph(name, old.fps);
        let new = self.graph(copy)?;
        (new.inputs, new.outputs, new.sections) = (old.inputs.clone(), old.outputs.clone(), old.sections.clone());
        new.makes_files = old.makes_files;
        let all: BTreeSet<ItemId> = old.nodes().iter().map(|n| n.id).collect();
        let nodes = self.copy_nodes(from, graph, &all, copy, [0.0; 2])?;
        for end in old.nodes().iter().filter(|n| n.kind.as_str() == kind::OUT) {
            let id = self.add_node(copy, kind::OUT, old.place(end.id))?;
            for link in old.links_into(end.id) {
                if let Some(node) = nodes.get(&link.from.node) {
                    let from = Socket { node: *node, ..link.from.clone() };
                    self.put_link(copy, from, Socket { node: id, ..link.to.clone() })?;
                }
            }
        }
        Ok(copy)
    }

    /// A graph from another project, with the groups inside it. Layers and files of that project do not come along.
    pub fn bring_graph(&mut self, from: &Project, graph: GraphId) -> Result<GraphId, EditError> {
        // No number of the other project may mean something here.
        self.project.next_id = self.project.next_id.max(from.next_id);
        let mut source = from.clone();
        let mut brought = Err(EditError::Missing("the graph"));
        for inner in inside_first(from, graph) {
            let own = source.graph(inner).ok_or(EditError::Missing("the graph"))?.name.clone();
            let new = self.copy_graph(&source, inner, self.free_name(own))?;
            for home in source.graphs.values_mut().map(Arc::make_mut) {
                for node in home.items.of_mut(Family::Node) {
                    let points =
                        node.params.get(GRAPH).is_some_and(|p| p.base == Value::Ref(Some(Thing::Graph(inner))));
                    if points {
                        node.params.insert(GRAPH, Prop::fixed(Value::Ref(Some(Thing::Graph(new)))));
                    }
                }
            }
            brought = Ok(new);
        }
        brought
    }

    /// A numbered name gets the lowest free number when its own is taken.
    fn free_name(&self, name: Name) -> Name {
        let is_taken = self.project.graphs().any(|g| g.name == name);
        match &name {
            Name::Numbered { kind, .. } if is_taken => Name::next(kind, self.project.graphs().map(|g| &g.name)),
            _ => name,
        }
    }

    // ---------- another kind in the same place ----------

    /// Makes a node another kind, or a group. Its place stays, and so do the wires and values that fit.
    pub fn swap_node(&mut self, graph: GraphId, node: ItemId, to: &SwapTo) -> Result<(), EditError> {
        let wiring = self.project.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let old = wiring.graph.node(node).ok_or(EditError::Missing("the node"))?.clone();
        let outs: Vec<_> = wiring.ports_out(node).into_iter().map(|p| p.key).collect();
        let pictures = wiring.ports_in(node).into_iter();
        let pictures: Vec<_> =
            pictures.filter_map(|p| wiring.link_to(&Socket::new(node, p.key.as_str())).cloned()).collect();
        let into: Vec<Link> = wiring.graph.links_into(node).cloned().collect();
        let out: Vec<Link> = wiring.graph.links_from(node).cloned().collect();
        if let SwapTo::Group(inner) = to
            && self.project.graph_holds(*inner, graph)
        {
            return Err(refused("a group can not hold itself"));
        }
        if let SwapTo::Group(inner) = to {
            self.make_room_for_group(graph, *inner)?;
        }
        let code = if let SwapTo::Kind(kind) = to { kind.as_str() } else { kind::GROUP };
        self.make_room(graph, code)?;
        let spec = schema::item(Family::Node, code).ok_or(EditError::Missing("that kind of node"))?;
        let home = self.graph(graph)?;
        home.links.retain(|l| l.from.node != node && l.to.node != node);
        home.lists.remove(&node);
        let sizes = self.sizes(Thing::Graph(graph))?;
        let item = self.item(node)?;
        item.kind = crate::ParamKey::new(code);
        item.params = Default::default();
        for wanted in schema::item_params(Family::Node, spec) {
            let kept = old.params.get(&wanted.key).filter(|p| wanted.accept(&p.base).as_ref() == Some(&p.base));
            let prop = kept.cloned().unwrap_or_else(|| Prop::fixed(wanted.default_value(sizes)));
            item.params.insert(&wanted.key, prop);
        }
        if let SwapTo::Group(inner) = to {
            item.params.insert(GRAPH, Prop::fixed(Value::Ref(Some(Thing::Graph(*inner)))));
        }
        self.begin_list(graph, node, code)?;
        self.start_node(graph, node)?;
        self.settle_item(node);
        for link in into.iter().filter(|l| !pictures.contains(&l.from)) {
            self.try_link(graph, &link.from, &link.to);
        }
        let ports = |edit: &Self, out: bool| {
            let wiring = edit.project.wiring(graph);
            let ports = wiring.map(|w| if out { w.ports_out(node) } else { w.ports_in(node) }).unwrap_or_default();
            ports.into_iter().map(|p| p.key).collect::<Vec<_>>()
        };
        for (port, from) in ports(self, false).iter().zip(&pictures) {
            self.try_link(graph, from, &Socket::new(node, port.as_str()));
        }
        let new = ports(self, true);
        for link in out {
            let at = outs.iter().position(|k| *k == link.from.key).unwrap_or(0);
            if let Some(key) = new.get(at).or(new.first()) {
                self.try_link(graph, &Socket::new(node, key.as_str()), &link.to);
            }
        }
        Ok(())
    }
}

/// What a node becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwapTo {
    Kind(String),
    Group(GraphId),
}

/// Keys stay at the same time when their frames are counted in another rate.
pub(super) fn retime(prop: &mut Prop, from: Fps, to: Fps) {
    if from == to {
        return;
    }
    for key in &mut prop.keys {
        key.frame = from.convert(key.frame, to);
    }
    prop.keys.dedup_by_key(|k| k.frame);
}

/// A graph and the groups in it, each after what it holds.
pub(super) fn inside_first(project: &Project, graph: GraphId) -> Vec<GraphId> {
    let (mut found, mut next) = (vec![graph], vec![graph]);
    while let Some(id) = next.pop() {
        let nodes = project.graph(id).into_iter().flat_map(|g| g.nodes());
        for inner in nodes.filter_map(|n| project.graph_of(n)) {
            // Once more, and later: it must come before everybody who holds it.
            found.retain(|f| *f != inner);
            found.push(inner);
            next.push(inner);
        }
    }
    found.reverse();
    found
}
