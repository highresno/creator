//! Nodes that become a group, come out of one, or go into one. The picture stays the same through all of it.

use super::Edit;
use super::nodes::retime;
use crate::graph::{Flow, GraphInput, IN, Link, OUT, Socket, Wiring, kind};
use crate::{EditError, Family, GraphId, Home, ItemId, Name, ParamKey, Project, Thing};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// How wide a node is on the canvas.
pub type Width<'a> = &'a dyn Fn(ItemId) -> f64;

/// What went between moved nodes and the ones that stayed.
struct Cut {
    into: Vec<Link>,
    out: Vec<Link>,
}

/// The edges of some nodes: left, top and right.
#[derive(Clone, Copy)]
struct Edges {
    left: f64,
    top: f64,
    right: f64,
}

fn refused(why: &str) -> EditError {
    EditError::BadValue(why.to_owned())
}

/// Nodes that may go into or out of a group: not the ends of the graph.
fn movable(project: &Project, graph: GraphId, nodes: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
    let Some(home) = project.graph(graph) else { return BTreeSet::new() };
    let is_end = |n: &ItemId| home.is_kind(*n, kind::IN) || home.is_kind(*n, kind::OUT);
    let there = |n: &ItemId| home.node(*n).is_some() && !is_end(n);
    Edit::with_mates(project, graph, nodes).into_iter().filter(there).collect()
}

/// Is there one among them that can only lie where files are made?
fn holds_films(project: &Project, graph: GraphId, nodes: &BTreeSet<ItemId>) -> bool {
    let is_one = |n: &crate::Item| {
        let inner = project.graph_of(n).and_then(|g| project.graph(g));
        kind::is_for_files(n.kind.as_str()) || inner.is_some_and(|g| g.makes_files)
    };
    let home = project.graph(graph).map_or(&[][..], |g| g.nodes());
    home.iter().any(|n| nodes.contains(&n.id) && is_one(n))
}

/// Would the nodes, taken as one, need themselves? Then something between them is left out.
fn has_gap(home: &crate::Graph, nodes: &BTreeSet<ItemId>) -> bool {
    let after: BTreeSet<ItemId> = nodes.iter().flat_map(|n| home.after(*n)).filter(|n| !nodes.contains(n)).collect();
    let before: BTreeSet<ItemId> = nodes.iter().flat_map(|n| home.before(*n)).collect();
    after.iter().any(|n| before.contains(n))
}

/// The input that takes over a wire: named and shaped as what it comes from or goes to.
fn input_for_wire(wiring: &Wiring<'_>, link: &Link) -> Option<GraphInput> {
    let from = wiring.graph.input(link.from.key.as_str()).filter(|_| wiring.graph.is_kind(link.from.node, kind::IN));
    let flow = wiring.flow_out(&link.from);
    let port = wiring.ports_in(link.to.node).into_iter().find(|p| p.key == link.to.key && link.to.part.is_none());
    let name = |other: Name| from.map_or(other, |i| i.name.clone());
    let Some(port) = port else {
        let item = wiring.graph.node(link.to.node)?;
        let spec = wiring.project.node_spec(item, link.to.key.as_str())?;
        let now = item.params.get(link.to.key.as_str())?.base.clone();
        let like = GraphInput::like(&spec, now, link.to.part);
        return Some(GraphInput { name: name(like.name.clone()), ..like });
    };
    let is_film = flow == Flow::File;
    let picture = |name: Name| if is_film { GraphInput::film(name) } else { GraphInput::picture(name) };
    let passes = wiring.graph.is_kind(link.to.node, kind::REROUTE) && flow.is_value();
    Some(match from {
        Some(from) if passes => GraphInput { section: None, ..from.clone() },
        _ if passes => GraphInput::value(Name::Word("port.value".into()), flow.start()),
        _ if wiring.graph.is_kind(link.to.node, kind::REROUTE) => picture(name(Name::Word("port.picture".into()))),
        _ => picture(name(port.name)),
    })
}

/// Wires that can share one input: the same source, and both a picture or both a value.
fn shares(wiring: &Wiring<'_>, link: &Link) -> (Socket, bool) {
    let flow = wiring.flow_in(&link.to);
    let picture = flow.is_stream() || flow == Flow::Any && !wiring.flow_out(&link.from).is_value();
    (link.from.clone(), picture)
}

impl Edit<'_> {
    fn edges(&self, graph: GraphId, nodes: &BTreeSet<ItemId>, width: Width<'_>) -> Option<Edges> {
        let home = self.project.graph(graph)?;
        let edge = |n: &ItemId| {
            let [x, y] = home.place(*n);
            Edges { left: x, top: y, right: x + width(*n) }
        };
        nodes.iter().map(edge).reduce(|a, b| Edges {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
        })
    }

    /// Nodes change graph but stay who they are, so what follows their values still does.
    fn move_nodes(&mut self, from: GraphId, to: GraphId, nodes: &BTreeSet<ItemId>) -> Result<Cut, EditError> {
        let new_rate = self.project.graph(to).ok_or(EditError::Missing("the graph"))?.fps;
        let old = self.graph(from)?;
        let old_rate = old.fps;
        let list = old.items.of_mut(Family::Node);
        let (mut moved, stay): (Vec<_>, Vec<_>) = std::mem::take(list).into_iter().partition(|n| nodes.contains(&n.id));
        *list = stay;
        let mut cut = Cut { into: Vec::new(), out: Vec::new() };
        let mut inside = Vec::new();
        for link in std::mem::take(&mut old.links) {
            match (nodes.contains(&link.from.node), nodes.contains(&link.to.node)) {
                (true, true) => inside.push(link),
                (false, true) => cut.into.push(link),
                (true, false) => cut.out.push(link),
                (false, false) => old.links.push(link),
            }
        }
        let mine = |n: &ItemId| nodes.contains(n);
        let places: BTreeMap<_, _> = nodes.iter().filter_map(|n| old.places.remove_entry(n)).collect();
        let looks: BTreeMap<_, _> = nodes.iter().filter_map(|n| old.looks.remove_entry(n)).collect();
        let lists: BTreeMap<_, _> = nodes.iter().filter_map(|n| old.lists.remove_entry(n)).collect();
        let repeats: BTreeMap<_, _> = nodes.iter().filter_map(|n| old.repeats.remove_entry(n)).collect();
        old.repeats.retain(|a, b| !mine(a) && !mine(b));
        for (_, prop) in moved.iter_mut().flat_map(|n| n.params.iter_mut()) {
            retime(prop, old_rate, new_rate);
        }
        let new = self.graph(to)?;
        new.items.of_mut(Family::Node).append(&mut moved);
        new.links.append(&mut inside);
        new.places.extend(places);
        new.looks.extend(looks);
        new.lists.extend(lists);
        new.repeats.extend(repeats);
        nodes.iter().for_each(|n| self.file(*n, Home::Holder(Thing::Graph(to))));
        Ok(cut)
    }

    fn shift(&mut self, graph: GraphId, nodes: &BTreeSet<ItemId>, by: [f64; 2]) -> Result<(), EditError> {
        let places = &mut self.graph(graph)?.places;
        for node in nodes {
            places.entry(*node).and_modify(|[x, y]| (*x, *y) = (*x + by[0], *y + by[1]));
        }
        Ok(())
    }

    fn first_of(&self, graph: GraphId, kind: &str) -> Option<ItemId> {
        let whole = |g: &crate::Graph, id| g.looks.get(&id).is_none_or(|l| l.only.is_none());
        let home = self.project.graph(graph)?;
        let mut all = home.nodes().iter().filter(|n| n.kind.as_str() == kind).map(|n| n.id);
        all.clone().find(|id| whole(home, *id)).or_else(|| all.next())
    }

    /// The Inputs node that shows them all, made when there is none.
    fn inputs_node(&mut self, graph: GraphId) -> Result<ItemId, EditError> {
        match self.first_of(graph, kind::IN) {
            Some(id) => Ok(id),
            None => {
                let nodes = self.project.graph(graph).map(|g| g.places.values().copied().collect::<Vec<_>>());
                let places = nodes.unwrap_or_default();
                let edge = |axis: usize| places.iter().map(|p| p[axis.min(1)]).fold(f64::INFINITY, f64::min);
                let at = if places.is_empty() { [0.0; 2] } else { [edge(0) - 256.0, edge(1)] };
                self.add_node(graph, kind::IN, at)
            }
        }
    }

    /// Makes nodes into a group. Gives the node that stands for it.
    pub fn make_group(
        &mut self,
        graph: GraphId,
        nodes: &BTreeSet<ItemId>,
        name: Name,
        width: Width<'_>,
    ) -> Result<ItemId, EditError> {
        let nodes = movable(self.project, graph, nodes);
        let edges = self.edges(graph, &nodes, width).ok_or(EditError::Missing("a node to group"))?;
        let before = self.project.clone();
        let wiring = before.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        if has_gap(wiring.graph, &nodes) {
            return Err(refused("nodes between these are left out"));
        }
        let inner = self.add_graph(name, wiring.graph.fps);
        let needs_files = holds_films(&before, graph, &nodes);
        let home = self.graph(inner)?;
        (home.outputs, home.makes_files) = (Some(Vec::new()), needs_files);
        let cut = self.move_nodes(graph, inner, &nodes)?;
        let start = self.add_node(inner, kind::IN, [edges.left - 256.0, edges.top])?;
        let end = self.add_node(inner, kind::OUT, [edges.right + 96.0, edges.top])?;
        let mut into: BTreeMap<(Socket, bool), ParamKey> = BTreeMap::new();
        for link in cut.into {
            let key = match into.get(&shares(&wiring, &link)) {
                Some(key) => key.clone(),
                None => {
                    let input = input_for_wire(&wiring, &link).ok_or(EditError::Missing("the value"))?;
                    let key = self.add_input(inner, input)?;
                    into.insert(shares(&wiring, &link), key.clone());
                    key
                }
            };
            self.put_link(inner, Socket::new(start, key.as_str()), link.to)?;
        }
        let mut outs: BTreeMap<Socket, ParamKey> = BTreeMap::new();
        let mut wanted: Vec<Socket> = cut.out.iter().map(|l| l.from.clone()).collect();
        if wanted.is_empty() {
            // Nothing used them yet: what is left open in the end is what the group gives.
            let open = nodes.iter().filter(|n| wiring.graph.links_from(**n).next().is_none());
            wanted = open.filter_map(|n| Some(Socket::new(*n, wiring.ports_out(*n).first()?.key.as_str()))).collect();
        }
        for from in wanted {
            if let Entry::Vacant(new) = outs.entry(from) {
                let key = self.add_output(inner, wiring.flow_out(new.key()))?;
                self.put_link(inner, new.key().clone(), Socket::new(end, key.as_str()))?;
                new.insert(key);
            }
        }
        let group = self.add_group_node(graph, inner, [edges.left, edges.top])?;
        for ((from, _), key) in into {
            self.put_link(graph, from, Socket::new(group, key.as_str()))?;
        }
        for link in cut.out {
            if let Some(key) = outs.get(&link.from) {
                self.put_link(graph, Socket::new(group, key.as_str()), link.to)?;
            }
        }
        Ok(group)
    }

    /// Puts what is in a group in its place. The group itself stays in the project.
    pub fn ungroup(&mut self, graph: GraphId, group: ItemId) -> Result<BTreeSet<ItemId>, EditError> {
        let before = self.project.clone();
        let wiring = before.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let item = wiring.graph.node(group).ok_or(EditError::Missing("the group"))?;
        let inner = before.graph_of(item).ok_or(EditError::Missing("the group"))?;
        let home = before.graph(inner).ok_or(EditError::Missing("the group"))?;
        let is_end = |n: ItemId| home.is_kind(n, kind::IN) || home.is_kind(n, kind::OUT);
        let body: BTreeSet<ItemId> = home.nodes().iter().map(|n| n.id).filter(|n| !is_end(*n)).collect();
        let [x, y] = wiring.graph.place(group);
        let edges = self.edges(inner, &body, &|_| 0.0).unwrap_or(Edges { left: x, top: y, right: x });
        let new = self.copy_nodes(&before, inner, &body, graph, [x - edges.left, y - edges.top])?;
        // What a wire in the group comes from, seen from outside.
        let port = |key: &ParamKey| {
            let key = if key.as_str() == OUT { IN } else { key.as_str() };
            Socket::new(group, key)
        };
        let resolve = |from: &Socket| match new.get(&from.node) {
            Some(node) => Some(Socket { node: *node, ..from.clone() }),
            None => wiring.link_to(&port(&from.key)).cloned(),
        };
        for link in home.links.iter().filter(|l| new.contains_key(&l.to.node) && !new.contains_key(&l.from.node)) {
            let Some(node) = new.get(&link.to.node) else { continue };
            let to = Socket { node: *node, ..link.to.clone() };
            match resolve(&link.from) {
                Some(from) => self.put_link(graph, from, to)?,
                None => self.carry_value(group, link.from.key.as_str(), &to),
            }
        }
        let end = home.nodes().iter().find(|n| n.kind.as_str() == kind::OUT).map(|n| n.id);
        let first = wiring.ports_in(group).first().map(|p| p.key.clone());
        for link in wiring.graph.links_from(group) {
            let wanted = if home.is_group() { link.from.key.as_str() } else { IN };
            let given = if item.enabled {
                end.and_then(|end| home.link_to(&Socket::new(end, wanted))).and_then(resolve)
            } else {
                first.as_ref().and_then(|key| wiring.link_to(&port(key)).cloned())
            };
            match given {
                Some(from) => self.put_link(graph, from, link.to.clone())?,
                None => self.unlink(graph, &link.to)?,
            }
        }
        self.remove(&[Thing::Item(group)], app_time::Frame(0))?;
        Ok(new.into_values().collect())
    }

    /// Moves nodes into a group beside them. What linked them to the group is a wire inside it then, what linked them
    /// to the rest becomes inputs and outputs. What is no longer used goes, when nobody else uses the group.
    pub fn insert_into_group(
        &mut self,
        graph: GraphId,
        group: ItemId,
        nodes: &BTreeSet<ItemId>,
        width: Width<'_>,
    ) -> Result<(), EditError> {
        let before = self.project.clone();
        let wiring = before.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let inner = wiring.graph.node(group).and_then(|n| before.graph_of(n)).ok_or(EditError::Missing("the group"))?;
        let home = before.graph(inner).ok_or(EditError::Missing("the group"))?;
        let mut nodes = movable(&before, graph, nodes);
        nodes.remove(&group);
        let edges = self.edges(graph, &nodes, width).ok_or(EditError::Missing("a node for the group"))?;
        let holds = |n: &ItemId| wiring.graph.node(*n).and_then(|n| before.graph_of(n));
        if nodes.iter().filter_map(holds).any(|g| before.graph_holds(g, inner)) {
            return Err(refused("a group can not hold itself"));
        }
        if has_gap(wiring.graph, &nodes.iter().copied().chain([group]).collect()) {
            return Err(refused("nodes between these are left out"));
        }
        if holds_films(&before, graph, &nodes) {
            self.make_room(inner, kind::FILE)?;
        }
        let sole = before.users(inner).len() == 1;
        let end = self.first_of(inner, kind::OUT).ok_or(EditError::Missing("the Output node"))?;
        let body: BTreeSet<ItemId> =
            home.nodes().iter().map(|n| n.id).filter(|n| *n != end && !home.is_kind(*n, kind::IN)).collect();
        let old = self.edges(inner, &body, width).unwrap_or(Edges { left: 0.0, top: 0.0, right: 0.0 });
        let [x, y] = wiring.graph.place(group);
        let ahead = edges.left < x;
        let cut = self.move_nodes(graph, inner, &nodes)?;
        let beside = if ahead { old.left - 40.0 - edges.right } else { old.right + 40.0 - edges.left };
        self.shift(inner, &nodes, [beside, old.top - y])?;
        // Inside, a node takes the place of the input it fed.
        let mut free = Vec::new();
        for link in cut.out.iter().filter(|l| l.to.node == group) {
            let key = if link.to.key.as_str() == IN && !home.is_group() { OUT } else { link.to.key.as_str() };
            let used = home.links.iter().filter(|l| l.from.key.as_str() == key && home.is_kind(l.from.node, kind::IN));
            for old in used {
                self.put_link(inner, link.from.clone(), old.to.clone())?;
            }
            free.push(ParamKey::new(key));
        }
        let start = self.inputs_node(inner)?;
        let mut made: BTreeMap<(Socket, bool), ParamKey> = BTreeMap::new();
        for link in cut.into {
            if link.from.node == group {
                let wanted = if home.is_group() { link.from.key.as_str() } else { IN };
                if let Some(from) = home.link_to(&Socket::new(end, wanted)) {
                    self.put_link(inner, from.clone(), link.to)?;
                }
                continue;
            }
            let shared = shares(&wiring, &link);
            let whole = free.iter().position(|k| k.as_str() == OUT).filter(|_| shared.1);
            let key = match (made.get(&shared), whole) {
                (Some(key), _) => key.clone(),
                (None, Some(at)) => free.remove(at),
                (None, None) => {
                    let input = input_for_wire(&wiring, &link).ok_or(EditError::Missing("the value"))?;
                    self.add_input(inner, input)?
                }
            };
            self.put_link(inner, Socket::new(start, key.as_str()), link.to.clone())?;
            let outer = if key.as_str() == OUT { IN } else { key.as_str() };
            self.put_link(graph, link.from, Socket::new(group, outer))?;
            made.insert(shared, key);
        }
        let mut outs: BTreeMap<Socket, ParamKey> = BTreeMap::new();
        for link in cut.out.iter().filter(|l| l.to.node != group) {
            let key = match outs.get(&link.from) {
                Some(key) => key.clone(),
                None if home.is_group() => self.add_output(inner, wiring.flow_out(&link.from))?,
                None if outs.is_empty()
                    && sole
                    && wiring.graph.links_from(group).all(|l| nodes.contains(&l.to.node)) =>
                {
                    ParamKey::new(IN)
                }
                None => return Err(refused("it has one output")),
            };
            self.put_link(inner, link.from.clone(), Socket::new(end, key.as_str()))?;
            let outer = if home.is_group() { key.as_str() } else { OUT };
            self.put_link(graph, Socket::new(group, outer), link.to.clone())?;
            outs.insert(link.from.clone(), key);
        }
        if sole {
            self.drop_unused(graph, group, inner, &free)?;
        }
        self.make_way(inner, width)
    }

    /// Inputs and outputs that nothing uses since nodes moved into the group.
    fn drop_unused(
        &mut self,
        graph: GraphId,
        group: ItemId,
        inner: GraphId,
        free: &[ParamKey],
    ) -> Result<(), EditError> {
        for key in free.iter().filter(|k| k.as_str() != OUT) {
            self.remove_input(inner, key.as_str())?;
        }
        let home = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
        let used: BTreeSet<_> = home.links_from(group).map(|l| l.from.key.clone()).collect();
        let outputs = self.project.graph(inner).and_then(|g| g.outputs.clone()).unwrap_or_default();
        for entry in outputs.iter().filter(|e| !used.is_empty() && !used.contains(&e.key)) {
            self.remove_output(inner, entry.key.as_str())?;
        }
        Ok(())
    }

    /// The ends of a graph stay outside what lies between them.
    fn make_way(&mut self, graph: GraphId, width: Width<'_>) -> Result<(), EditError> {
        let home = self.project.graph(graph).ok_or(EditError::Missing("the graph"))?;
        let ends = |kind: &str| -> Vec<ItemId> {
            let all = home.nodes().iter().filter(|n| n.kind.as_str() == kind);
            all.filter(|n| home.look(n.id).only.is_none()).map(|n| n.id).collect()
        };
        let (starts, stops) = (ends(kind::IN), ends(kind::OUT));
        let all = home.nodes().iter().map(|n| n.id);
        let body: BTreeSet<ItemId> = all.filter(|n| !starts.contains(n) && !stops.contains(n)).collect();
        let Some(edges) = self.edges(graph, &body, width) else { return Ok(()) };
        let places = &mut self.graph(graph)?.places;
        for node in starts {
            places.entry(node).and_modify(|[x, _]| *x = x.min(edges.left - 256.0));
        }
        for node in stops {
            places.entry(node).and_modify(|[x, _]| *x = x.max(edges.right + 96.0));
        }
        Ok(())
    }

    /// Moves nodes out of a group, beside it, in every place the group is used, so no picture changes. Gives the new
    /// nodes by the group node they came out of.
    pub fn separate(
        &mut self,
        graph: GraphId,
        nodes: &BTreeSet<ItemId>,
        width: Width<'_>,
    ) -> Result<BTreeMap<ItemId, BTreeSet<ItemId>>, EditError> {
        let before = self.project.clone();
        let wiring = before.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let home = wiring.graph;
        let nodes = movable(&before, graph, nodes);
        let edges = self.edges(graph, &nodes, width).ok_or(EditError::Missing("a node to separate"))?;
        let users: Vec<ItemId> = before.users(graph);
        let end = self.first_of(graph, kind::OUT).ok_or(EditError::Missing("the Output node"))?;
        if !home.is_group() || users.is_empty() {
            return Err(refused("this is not a group that is used"));
        }
        let is_end = |n: ItemId| home.is_kind(n, kind::IN) || home.is_kind(n, kind::OUT);
        let rest = |n: &ItemId| !nodes.contains(n) && !is_end(*n);
        let fed = |n: &ItemId| home.before(*n).iter().any(rest);
        let between = |n: ItemId| rest(&n) && home.before(n).iter().any(|m| nodes.contains(m) && fed(m));
        if home.nodes().iter().any(|n| between(n.id)) {
            return Err(refused("nodes between others can not go out"));
        }
        // What the nodes take from the rest must come out of the group, and what they give the rest must go into it.
        let (mut outs, mut ins): (BTreeMap<Socket, ParamKey>, BTreeMap<(Socket, bool), ParamKey>) = Default::default();
        for link in home.links.iter().filter(|l| nodes.contains(&l.to.node) && rest(&l.from.node)) {
            if !outs.contains_key(&link.from) {
                let have = home.links_into(end).find(|l| l.from == link.from).map(|l| l.to.key.clone());
                let key = match have {
                    Some(key) => key,
                    None => self.add_output(graph, wiring.flow_out(&link.from))?,
                };
                self.put_link(graph, link.from.clone(), Socket::new(end, key.as_str()))?;
                outs.insert(link.from.clone(), key);
            }
        }
        let start = self.inputs_node(graph)?;
        for link in home.links.iter().filter(|l| nodes.contains(&l.from.node) && rest(&l.to.node)) {
            let shared = shares(&wiring, link);
            let key = match ins.get(&shared) {
                Some(key) => key.clone(),
                None => self.add_input(graph, input_for_wire(&wiring, link).ok_or(EditError::Missing("the value"))?)?,
            };
            self.put_link(graph, Socket::new(start, key.as_str()), link.to.clone())?;
            ins.insert(shared, key);
        }
        let straight: Vec<Link> = home.links_into(end).filter(|l| nodes.contains(&l.from.node)).cloned().collect();
        let after = nodes.iter().any(fed) || ins.is_empty() && home.nodes().iter().any(|n| rest(&n.id));
        let mut out = BTreeMap::new();
        for (i, user) in users.iter().enumerate() {
            let Some(Thing::Graph(outer)) = before.holder(*user) else { continue };
            // In the last place they are still the same nodes, so what follows their values goes along.
            let copies = if i + 1 == users.len() {
                self.move_nodes(graph, outer, &nodes)?;
                nodes.iter().map(|n| (*n, *n)).collect()
            } else {
                self.copy_nodes(&before, graph, &nodes, outer, [0.0; 2])?
            };
            let [x, y] = before.graph(outer).map_or([0.0; 2], |g| g.place(*user));
            let beside = if after { x + width(*user) + 64.0 - edges.left } else { x - 64.0 - edges.right };
            let new: BTreeSet<ItemId> = copies.values().copied().collect();
            self.shift(outer, &new, [beside, y - edges.top])?;
            let there = |s: &Socket| copies.get(&s.node).map(|n| Socket { node: *n, ..s.clone() });
            for link in home.links.iter().filter(|l| nodes.contains(&l.to.node) && !nodes.contains(&l.from.node)) {
                let Some(to) = there(&link.to) else { continue };
                let wired = before.graph(outer).and_then(|g| g.link_to(&Socket::new(*user, link.from.key.as_str())));
                match (outs.get(&link.from), wired) {
                    (Some(key), _) => self.put_link(outer, Socket::new(*user, key.as_str()), to)?,
                    (None, Some(from)) => self.put_link(outer, from.clone(), to)?,
                    (None, None) => self.carry_value(*user, link.from.key.as_str(), &to),
                }
            }
            for link in &straight {
                let used = before.graph(outer).into_iter().flat_map(|g| g.links_from(*user));
                for old in used.filter(|l| l.from.key == link.to.key) {
                    if let Some(from) = there(&link.from) {
                        self.put_link(outer, from, old.to.clone())?;
                    }
                }
            }
            for ((from, _), key) in &ins {
                if let Some(from) = there(from) {
                    self.put_link(outer, from, Socket::new(*user, key.as_str()))?;
                }
            }
            out.insert(*user, new);
        }
        for link in &straight {
            self.remove_output(graph, link.to.key.as_str())?;
        }
        let used = |project: &Project, key: &ParamKey| {
            project.graph(graph).is_some_and(|g| g.links.iter().any(|l| l.from.key == *key))
        };
        let unused: Vec<_> = home
            .inputs
            .iter()
            .map(|i| &i.key)
            .filter(|k| home.links.iter().any(|l| l.from.key == **k) && !used(self.project, k))
            .cloned()
            .collect();
        for key in unused {
            self.remove_input(graph, key.as_str())?;
        }
        Ok(out)
    }

    /// Deletes a graph. Where it was a group its nodes take its place; an effect on a layer that used it goes too.
    pub fn delete_graph(&mut self, graph: GraphId) -> Result<(), EditError> {
        for user in self.project.users(graph) {
            match self.project.holder(user) {
                Some(Thing::Graph(outer)) => {
                    self.ungroup(outer, user)?;
                }
                _ => self.remove(&[Thing::Item(user)], app_time::Frame(0))?,
            }
        }
        self.remove(&[Thing::Graph(graph)], app_time::Frame(0))
    }
}
