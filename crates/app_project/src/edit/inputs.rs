//! What a graph asks for and gives: inputs, their sections, and the outputs of a group.

use super::Edit;
use crate::graph::{Carried, Entry, Flow, GraphInput, IN, InputRange, Section, Socket, kind};
use crate::schema::ParamSpec;
use crate::{Driver, EditError, Family, GraphId, ItemId, Name, ParamKey, Project, Prop, Thing, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

impl GraphInput {
    /// A picture: another layer, or what is wired to the group.
    pub fn picture(name: Name) -> Self {
        Self {
            key: ParamKey::new(""),
            name,
            default: Value::Ref(None),
            range: InputRange::default(),
            choices: Vec::new(),
            media: false,
            file: false,
            setting: false,
            from_source: false,
            section: None,
            hidden: false,
            note: None,
        }
    }

    /// A film that is packed.
    pub fn film(name: Name) -> Self {
        Self { file: true, ..Self::picture(name) }
    }

    pub fn value(name: Name, default: Value) -> Self {
        Self { default, ..Self::picture(name) }
    }

    /// An input that is like a value: the same field, range and choices, starting with what it is now.
    pub fn like(spec: &ParamSpec, now: Value, part: Option<u8>) -> Self {
        let name = spec.name.clone().unwrap_or_else(|| Name::Word(format!("param.{}", spec.key).into()));
        let now = match (now, part) {
            (Value::Pair(pair), Some(part)) => Value::Number(pair.get(usize::from(part)).copied().unwrap_or(0.0)),
            (now, _) => now,
        };
        let word = |code: &str| match &spec.choices {
            crate::schema::Choices::Own(list) => list.iter().find(|(c, _)| c.as_str() == code).map(|(_, n)| n.clone()),
            crate::schema::Choices::Fixed(_) => Some(Name::Word(format!("enum.{}.{code}", spec.key).into())),
        };
        let choices = spec.choices.codes().into_iter();
        let choices = choices.filter_map(|code| Some((ParamKey::new(code), word(code)?))).collect();
        let (media, setting) = (Flow::of(spec) == Flow::Media, spec.setting);
        Self { setting, range: InputRange::of(spec), choices, media, ..Self::value(name, now) }
    }
}

impl Edit<'_> {
    /// Adds an input after the others of its section. Everybody who uses the graph starts with its default.
    pub fn add_input(&mut self, graph: GraphId, mut input: GraphInput) -> Result<ParamKey, EditError> {
        self.asks_for_values(graph)?;
        input.key = self.new_key("input");
        let key = input.key.clone();
        let home = self.graph(graph)?;
        home.inputs.push(input);
        home.sort_inputs();
        self.settle_users(graph);
        Ok(key)
    }

    /// What makes files and is no group has nobody outside to ask.
    fn asks_for_values(&mut self, graph: GraphId) -> Result<(), EditError> {
        let home = self.graph(graph)?;
        if home.makes_files && !home.is_group() {
            return Err(EditError::BadValue("a graph that makes files has no inputs or outputs".to_owned()));
        }
        Ok(())
    }

    /// The input a wire from the empty socket makes: named and shaped as the value it goes to.
    pub fn input_for(&mut self, graph: GraphId, to: &Socket) -> Result<ParamKey, EditError> {
        let wiring = self.project.wiring(graph).ok_or(EditError::Missing("the graph"))?;
        let item = wiring.graph.node(to.node).ok_or(EditError::Missing("the node"))?;
        let as_port = wiring.ports_in(to.node).into_iter().find(|p| p.key == to.key && to.part.is_none());
        let input = match (as_port, self.project.node_spec(item, to.key.as_str())) {
            (Some(port), _) if port.flow == Flow::File => GraphInput::film(port.name),
            (Some(port), _) if port.flow.is_value() => {
                GraphInput::value(Name::Word("port.value".into()), port.flow.start())
            }
            (Some(port), _) => {
                let plain = matches!(port.name, Name::Word(ref w) if matches!(&**w, "port.any" | "port.film"));
                GraphInput::picture(if plain { Name::Word("port.picture".into()) } else { port.name })
            }
            (None, Some(spec)) => {
                let now = item.params.get(to.key.as_str()).ok_or(EditError::Missing("the value"))?;
                let now = now.keys.first().map_or(&now.base, |k| &k.value).clone();
                let input = GraphInput::like(&spec, now, to.part);
                let key = self.add_input(graph, input)?;
                self.hand_out(graph, &key, to)?;
                return Ok(key);
            }
            (None, None) => return Err(EditError::Missing("the value")),
        };
        self.add_input(graph, input)
    }

    /// Everybody who uses the graph gets the keys and what else the value has that becomes this input, so nothing
    /// stands still. The value itself is a plain one from then on.
    fn hand_out(&mut self, graph: GraphId, input: &ParamKey, to: &Socket) -> Result<(), EditError> {
        let users = self.project.users(graph);
        let old = self.project.item(to.node).and_then(|i| i.params.get(to.key.as_str())).cloned();
        let is_plain = |p: &Prop| p.keys.is_empty() && p.drivers.is_empty() && p.expression.is_none();
        let Some(old) = old.filter(|p| !is_plain(p) && !users.is_empty()) else { return Ok(()) };
        let mine = |v: &Value| match (to.part, v) {
            (Some(part), Value::Pair(pair)) => Value::Number(pair.get(usize::from(part)).copied().unwrap_or(0.0)),
            _ => v.clone(),
        };
        let rates = [Thing::Item(to.node)].map(|t| self.project.fps_of(t));
        for user in users {
            let mut new = Prop { base: mine(&old.base), held: None, ..old.clone() };
            for key in &mut new.keys {
                (key.id, key.value) = (self.new_id(), mine(&key.value));
            }
            if to.part.is_some() {
                // Code gives both numbers at once, and is of no use to one of them.
                new.expression = None;
                new.drivers.retain(|d| d.component.is_none() || d.component == to.part);
                for driver in &mut new.drivers {
                    driver.source_component = driver.source_component.or(driver.component.map_or(to.part, |_| None));
                    driver.component = None;
                }
            }
            if let ([Some(from)], Some(there)) = (rates, self.project.fps_of(Thing::Item(user))) {
                super::nodes::retime(&mut new, from, there);
            }
            self.item(user)?.params.insert(input.as_str(), new);
        }
        // With a wire on one number of a pair the other one goes on by itself.
        if to.part.is_none() {
            let now = old.keys.first().map_or(old.base, |k| k.value.clone());
            self.item(to.node)?.params.insert(to.key.as_str(), Prop::fixed(now));
        }
        Ok(())
    }

    /// For its name, default, range and the like. The range is held to what it drives, and values to the range.
    pub fn input(&mut self, graph: GraphId, key: &str) -> Result<&mut GraphInput, EditError> {
        let found = self.graph(graph)?.inputs.iter_mut().find(|i| i.key.as_str() == key);
        found.ok_or(EditError::Missing("the input"))
    }

    /// Takes an input away. What it drove inside goes back to its own value.
    pub fn remove_input(&mut self, graph: GraphId, key: &str) -> Result<(), EditError> {
        let users = self.project.users(graph);
        let home = self.graph(graph)?;
        home.inputs.retain(|i| i.key.as_str() != key);
        let views: BTreeSet<ItemId> =
            home.nodes().iter().filter(|n| n.kind.as_str() == kind::IN).map(|n| n.id).collect();
        home.links.retain(|l| !(l.from.key.as_str() == key && views.contains(&l.from.node)));
        home.sections
            .iter_mut()
            .filter(|s| s.switch.as_ref().is_some_and(|k| k.as_str() == key))
            .for_each(|s| s.switch = None);
        let lost: Vec<ItemId> = home
            .looks
            .iter()
            .filter(|(_, l)| l.only.as_ref().is_some_and(|k| k.as_str() == key))
            .map(|(n, _)| *n)
            .collect();
        // The last view of the inputs shows all of them again.
        if lost.len() == views.len()
            && let Some(look) = lost.first().and_then(|n| home.looks.get_mut(n))
        {
            look.only = None;
        }
        let gone: Vec<Thing> = lost.into_iter().skip(usize::from(views.len() < 2)).map(Thing::Item).collect();
        for user in users {
            if let Some(Thing::Graph(outer)) = self.project.holder(user) {
                self.graph(outer)?.links.retain(|l| !(l.to.node == user && l.to.key.as_str() == key));
            }
        }
        self.remove(&gone, app_time::Frame(0))
    }

    /// The order of the list at the side: an input belongs to the section it comes after.
    pub fn order_inputs(&mut self, graph: GraphId, order: &[ParamKey]) -> Result<(), EditError> {
        let home = self.graph(graph)?;
        let (mut inputs, mut sections, mut section) = (Vec::new(), Vec::new(), None);
        for key in order {
            if let Some(at) = home.sections.iter().position(|s| s.key == *key) {
                section = Some(key.clone());
                sections.push(home.sections.remove(at));
            } else if let Some(at) = home.inputs.iter().position(|i| i.key == *key) {
                let input = home.inputs.remove(at);
                inputs.push(GraphInput { section: section.clone(), ..input });
            }
        }
        inputs.append(&mut home.inputs);
        sections.append(&mut home.sections);
        (home.inputs, home.sections) = (inputs, sections);
        home.sort_inputs();
        Ok(())
    }

    pub fn add_section(&mut self, graph: GraphId, input: Option<&str>) -> Result<ParamKey, EditError> {
        self.asks_for_values(graph)?;
        let key = self.new_key("section");
        let home = self.graph(graph)?;
        let name = Name::next("section", home.sections.iter().map(|s| &s.name));
        home.sections.push(Section { key: key.clone(), name, closed: false, switch: None });
        if let Some(input) = input.and_then(|i| home.inputs.iter_mut().find(|x| x.key.as_str() == i)) {
            input.section = Some(key.clone());
        }
        home.sort_inputs();
        Ok(key)
    }

    /// Its inputs stay, without a section.
    pub fn remove_section(&mut self, graph: GraphId, key: &str) -> Result<(), EditError> {
        let home = self.graph(graph)?;
        home.sections.retain(|s| s.key.as_str() != key);
        home.looks.values_mut().for_each(|l| l.turned.retain(|k| k.as_str() != key));
        home.sort_inputs();
        Ok(())
    }

    /// Gives a section a switch on its line, or takes it away: the input stays then, as an ordinary one.
    pub fn switch_section(&mut self, graph: GraphId, key: &str) -> Result<(), EditError> {
        let section =
            self.project.graph(graph).and_then(|g| g.section(key)).ok_or(EditError::Missing("the section"))?;
        let switch = if section.switch.is_some() {
            None
        } else {
            let section = Some(section.key.clone());
            let name = Name::Word("port.switch".into());
            Some(self.add_input(graph, GraphInput { section, ..GraphInput::value(name, Value::Bool(true)) })?)
        };
        let found = self.graph(graph)?.sections.iter_mut().find(|s| s.key.as_str() == key);
        found.ok_or(EditError::Missing("the section"))?.switch = switch;
        Ok(())
    }

    // ---------- outputs of a group ----------

    pub fn add_output(&mut self, graph: GraphId, flow: Flow) -> Result<ParamKey, EditError> {
        let key = self.new_key("output");
        let list = self.outputs(graph)?;
        let flow = if flow == Flow::Any { Flow::Picture } else { flow };
        let name = Name::next(flow.word(), list.iter().map(|e| &e.name));
        list.push(Entry { key: key.clone(), name, flow });
        Ok(key)
    }

    pub fn outputs(&mut self, graph: GraphId) -> Result<&mut Vec<Entry>, EditError> {
        self.graph(graph)?.outputs.as_mut().ok_or_else(|| EditError::BadValue("it is not a group".to_owned()))
    }

    pub fn remove_output(&mut self, graph: GraphId, key: &str) -> Result<(), EditError> {
        self.outputs(graph)?.retain(|e| e.key.as_str() != key);
        let home = self.graph(graph)?;
        let ends: BTreeSet<ItemId> =
            home.nodes().iter().filter(|n| n.kind.as_str() == kind::OUT).map(|n| n.id).collect();
        home.links.retain(|l| !(l.to.key.as_str() == key && ends.contains(&l.to.node)));
        for user in self.project.users(graph) {
            if let Some(Thing::Graph(outer)) = self.project.holder(user) {
                self.graph(outer)?.links.retain(|l| !(l.from.node == user && l.from.key.as_str() == key));
            }
        }
        Ok(())
    }

    // ---------- values that go with a wire that is no more ----------

    /// Gives a value what it got through the wire: the value, keys, drivers and all.
    pub(super) fn carry_value(&mut self, from: ItemId, key: &str, to: &Socket) {
        let Some(new) = self.carried_value(from, key, to) else { return };
        if let Ok(item) = self.item(to.node) {
            item.params.insert(to.key.as_str(), new);
        }
    }

    fn carried_value(&mut self, from: ItemId, key: &str, to: &Socket) -> Option<Prop> {
        let source = self.project.item(from)?;
        let from_spec = self.project.spec(&crate::Address::new(Thing::Item(from), key))?;
        let old = source.params.get(key)?.clone();
        let to_item = self.project.item(to.node)?;
        let to_spec = self.project.node_spec(to_item, to.key.as_str())?;
        let own = to_item.params.get(to.key.as_str())?.base.clone();
        let turned = |v: &Value| Carried::leaving(v, &from_spec).arriving(&to_spec, &own, to.part);
        let mut new = Prop { base: turned(&old.base)?, held: None, ..old.clone() };
        for (key, old) in new.keys.iter_mut().zip(&old.keys) {
            key.value = turned(&old.value)?;
        }
        let same = to.part.is_none() && old.base.same_kind(&new.base) && from_spec.unit == to_spec.unit;
        if !same {
            // What it follows is counted in the old numbers, and there is one curve for each of them.
            if old.base.numbers().len() != new.base.numbers().len() {
                new.keys.iter_mut().for_each(|k| (k.before, k.after, k.swings) = Default::default());
            }
            (new.drivers, new.expression) = (Vec::new(), None);
        }
        let rates = [Thing::Item(from), Thing::Item(to.node)].map(|t| self.project.fps_of(t));
        if let [Some(from), Some(to)] = rates {
            super::nodes::retime(&mut new, from, to);
        }
        new.keys.iter_mut().for_each(|k| k.id = self.new_id());
        Some(new)
    }

    // ---------- keeping users in step ----------

    fn settle_users(&mut self, graph: GraphId) {
        for user in self.project.users(graph) {
            self.settle_item(user);
        }
    }

    /// Gives a part a value for every description it has now, inside its range.
    pub(super) fn settle_item(&mut self, id: ItemId) -> bool {
        let Some(item) = self.project.item(id) else { return false };
        let made = self.project.made_specs(item);
        let sizes = crate::schema::Sizes::none();
        let wrong = |spec: &ParamSpec| {
            let Some(prop) = item.params.get(&spec.key) else { return true };
            let values = std::iter::once(&prop.base).chain(prop.keys.iter().map(|k| &k.value));
            values.into_iter().any(|v| spec.accept(v).as_ref() != Some(v))
        };
        if !made.iter().any(wrong) {
            return false;
        }
        let Ok(item) = self.item(id) else { return false };
        super::parts::fit(&mut item.params, || made.iter(), sizes, &mut Vec::new());
        self.free(id);
        true
    }

    /// A layer on a locked track must have what its graph asks for too.
    fn free(&mut self, item: ItemId) {
        if let Some(Thing::Layer(layer)) = self.project.holder(item) {
            self.freed.insert(layer);
        }
    }

    /// After every change: whoever uses a graph has exactly the values it asks for now, an input goes no further than
    /// what it drives, and no wire hangs loose. `before` = nothing to do for graphs that are the same as there.
    pub(crate) fn settle_graphs(&mut self, before: Option<&Project>) {
        let changed: Vec<GraphId> = self.project.graphs().map(|g| g.id).filter(|id| self.is_new(before, *id)).collect();
        for graph in &changed {
            self.settle_graph(*graph);
        }
        let mut gone = BTreeSet::new();
        for user in self.users_to_settle(before, !changed.is_empty()) {
            self.settle_item(user);
            if self.drop_old_values(user, &mut gone) {
                self.free(user);
            }
        }
        if !gone.is_empty() {
            self.drop_drivers(&gone);
        }
    }

    fn is_new(&self, before: Option<&Project>, graph: GraphId) -> bool {
        let (now, old) = (self.project.graph(graph), before.and_then(|b| b.graph(graph)));
        !matches!((now, old), (Some(now), Some(old)) if Arc::ptr_eq(now, old))
    }

    fn users_to_settle(&self, before: Option<&Project>, all: bool) -> Vec<ItemId> {
        let layers = self.project.comps().filter(|c| {
            let old = before.and_then(|b| b.comp(c.id));
            all || old.is_none_or(|old| !Arc::ptr_eq(old, c))
        });
        let effects = layers.flat_map(|c| c.layers()).flat_map(|l| l.items.of(Family::Effect));
        let effects = effects.filter(|i| i.kind.as_str() == kind::EFFECT);
        let nodes = self.project.graphs().filter(|_| all).flat_map(|g| g.nodes());
        let made = |kind: &str| kind == kind::GROUP || kind::has_lines(kind);
        effects.chain(nodes.filter(|n| made(n.kind.as_str()))).map(|i| i.id).collect()
    }

    fn settle_graph(&mut self, graph: GraphId) {
        let Some(wiring) = self.project.wiring(graph) else { return };
        let loose = |s: &Socket, out: bool| {
            let Some(item) = wiring.graph.node(s.node) else { return true };
            let known = |ports: Vec<crate::graph::Port>| ports.iter().any(|p| p.key == s.key);
            if out {
                !known(wiring.ports_out(s.node))
            } else {
                !known(wiring.ports_in(s.node)) && self.project.node_spec(item, s.key.as_str()).is_none()
            }
        };
        let loose: Vec<Socket> = wiring
            .graph
            .links
            .iter()
            .filter(|l| loose(&l.from, true) || loose(&l.to, false))
            .map(|l| l.to.clone())
            .collect();
        let ranges: Vec<_> = wiring
            .graph
            .inputs
            .iter()
            .filter(|i| i.flow() == Flow::Number)
            .filter_map(|i| Some((i.key.clone(), wiring.widest(i)?)))
            .collect();
        let fits = |i: &GraphInput| i.spec().accept(&i.default).as_ref() == Some(&i.default);
        if loose.is_empty() && ranges.is_empty() && wiring.graph.inputs.iter().all(fits) {
            return;
        }
        let Ok(home) = self.graph(graph) else { return };
        home.links.retain(|l| !loose.contains(&l.to));
        for (key, [min, max]) in ranges {
            if let Some(input) = home.inputs.iter_mut().find(|i| i.key == key) {
                (input.range.min, input.range.max) = input.range.within(min, max);
            }
        }
        for input in &mut home.inputs {
            if let Some(fits) = input.spec().accept(&input.default) {
                input.default = fits;
            }
        }
    }

    /// Values for inputs that are nowhere any more. Those of another graph stay: he may go back to it.
    fn drop_old_values(&mut self, user: ItemId, gone: &mut BTreeSet<crate::Address>) -> bool {
        let Some(item) = self.project.item(user) else { return false };
        let made: BTreeSet<_> = self.project.made_specs(item).into_iter().map(|s| s.key).collect();
        let is_input = |key: &str| self.project.graphs().any(|g| g.input(key).is_some());
        let old = |key: &str| {
            let ours = ["input.", "choice.", "state.", "source.", "rule."].iter().any(|p| key.starts_with(p));
            ours && !made.contains(key) && !(key.starts_with("input.") && is_input(key))
        };
        let keys: Vec<ParamKey> = item.params.iter().map(|(k, _)| k).filter(|k| old(k.as_str())).cloned().collect();
        let Ok(item) = (if keys.is_empty() { return false } else { self.item(user) }) else { return false };
        for key in &keys {
            item.params.remove(key.as_str());
            gone.insert(crate::Address { owner: Thing::Item(user), param: key.clone() });
        }
        true
    }

    /// What followed a value that is gone stays as it is.
    pub(super) fn drop_drivers(&mut self, gone: &BTreeSet<crate::Address>) {
        let follows = |d: &Driver| gone.contains(&d.source);
        for holder in self.project.holders() {
            for owner in self.project.owners_in(holder) {
                let params = self.project.params(owner).into_iter().flat_map(|p| p.iter());
                let keys: Vec<ParamKey> =
                    params.filter(|(_, p)| p.drivers.iter().any(follows)).map(|(k, _)| k.clone()).collect();
                for param in keys {
                    if let Ok(prop) = self.prop(&crate::Address { owner, param }) {
                        prop.drivers.retain(|d| !follows(d));
                    }
                    if let Thing::Layer(id) = holder {
                        self.freed.insert(id);
                    }
                }
            }
        }
    }
}

impl InputRange {
    /// Its ends when the values it drives go from `low` to `high`. Ends he set himself stay, inside those.
    fn within(&self, low: Option<f64>, high: Option<f64>) -> (Option<f64>, Option<f64>) {
        if !self.own {
            return (low, high);
        }
        let inside = |end: f64| end.max(low.unwrap_or(end)).min(high.unwrap_or(end));
        match (self.min.map(inside).or(low), self.max.map(inside).or(high)) {
            (Some(min), Some(max)) if min >= max => (low, high),
            ends => ends,
        }
    }
}

impl crate::graph::Wiring<'_> {
    /// How far an input can go: as far as the widest of the values it drives. `None` = its range can stay as it is.
    fn widest(&self, input: &GraphInput) -> Option<[Option<f64>; 2]> {
        let unit = |spec: &ParamSpec| if spec.unit == crate::schema::Unit::Percent { 100.0 } else { 1.0 };
        let own = unit(&input.spec());
        let mut ends: Option<[Option<f64>; 2]> = None;
        let mut next: Vec<Socket> = Vec::new();
        let views = self.graph.nodes().iter().filter(|n| n.kind.as_str() == kind::IN);
        views.for_each(|n| next.push(Socket::new(n.id, input.key.as_str())));
        let mut seen = BTreeSet::new();
        while let Some(from) = next.pop() {
            for link in self.graph.links.iter().filter(|l| l.from == from) {
                let item = self.graph.node(link.to.node)?;
                if item.kind.as_str() == kind::REROUTE {
                    let passed = Socket::new(item.id, crate::graph::OUT);
                    if link.to.key.as_str() == IN && seen.insert(item.id) {
                        next.push(passed);
                    }
                    continue;
                }
                let spec = self.project.node_spec(item, link.to.key.as_str())?;
                if Flow::of(&spec) != Flow::Number {
                    return None;
                }
                let turned = |end: Option<f64>| end.map(|e| e * own / unit(&spec));
                let [low, high] = spec.ends().map(turned);
                let wider = |a: Option<f64>, b: Option<f64>, pick: fn(f64, f64) -> f64| Some(pick(a?, b?));
                ends = Some(
                    ends.map_or([low, high], |[min, max]| [wider(min, low, f64::min), wider(max, high, f64::max)]),
                );
            }
        }
        let [low, high] = ends?;
        let held = |own: Option<f64>, end: Option<f64>, pick: fn(f64, f64) -> f64| match (own, end) {
            (Some(own), Some(end)) => Some(pick(own, end)),
            (own, end) => own.or(end),
        };
        let new = [held(input.range.min, low, f64::max), held(input.range.max, high, f64::min)];
        // Never the wrong way round.
        let fine = !matches!(new, [Some(min), Some(max)] if min > max);
        (fine && new != [input.range.min, input.range.max]).then_some(new)
    }
}

impl Flow {
    /// The code name of what a new line, input or output of this kind is called.
    pub fn word(self) -> &'static str {
        match self {
            Self::Picture | Self::Any => "picture",
            Self::File => "file",
            _ => "value",
        }
    }
}

impl crate::Graph {
    /// In the order they are shown: those without a section first, then section by section.
    fn sort_inputs(&mut self) {
        let at = |key: &Option<ParamKey>| {
            let place = |key: &ParamKey| self.sections.iter().position(|s| s.key == *key);
            key.as_ref().and_then(place).map_or(0, |i| i + 1)
        };
        let places: Vec<usize> = self.inputs.iter().map(|i| at(&i.section)).collect();
        let mut order: Vec<_> = std::mem::take(&mut self.inputs).into_iter().zip(places).collect();
        order.sort_by_key(|(_, place)| *place);
        for (input, place) in order {
            let section = input.section.clone().filter(|_| place > 0);
            self.inputs.push(GraphInput { section, ..input });
        }
        let (inputs, sections) = (&self.inputs, &mut self.sections);
        // A switch that is dragged out of its section is an ordinary value again.
        for section in sections {
            let there = |k: &ParamKey| inputs.iter().any(|i| i.key == *k && i.section.as_ref() == Some(&section.key));
            if !section.switch.as_ref().is_none_or(there) {
                section.switch = None;
            }
        }
    }
}

/// The number at the end of a key that was made while the app ran.
pub(crate) fn key_number(key: &str) -> Option<u64> {
    let (of, number) = key.split_once('.')?;
    ["input", "output", "choice", "state", "section", "source", "rule"].contains(&of).then(|| number.parse().ok())?
}
