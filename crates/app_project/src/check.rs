//! Does the project hang together? Runs after every change; a change that fails is refused as a whole.

use crate::edit::{check_library, key_number};
use crate::eval::MAX_CHAIN;
use crate::graph::{GraphInput, kind};
use crate::project::Homes;
use crate::refs::Refs;
use crate::schema;
use crate::{
    Address, AnyId, Comp, CompId, CompInput, EditError, Family, Graph, GraphId, Home, ItemId, Items, Layer, LayerId,
    LayerKind, Marker, ParamKey, ParamSet, Project, Thing, Value,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Checks everything and works out where each id is kept.
pub fn check(project: &Project) -> Result<Homes, EditError> {
    let mut ids = Ids { next: project.next_id, homes: HashMap::with_capacity(project.homes.len()) };
    for (id, item) in &project.media {
        ids.take(item.id, Home::Project, "media")?;
        same(id == &item.id, || format!("media {} is filed under another id", item.id.number()))?;
        let length = item.facts.seconds;
        same(length.is_finite() && length >= 0.0, || format!("media {} has no real length", item.id.number()))?;
    }
    for (id, graph) in &project.graphs {
        ids.take(graph.id, Home::Project, "graph")?;
        same(id == &graph.id, || format!("graph {} is filed under another id", graph.id.number()))?;
        check_graph(graph, &mut ids)?;
    }
    for (id, comp) in &project.comps {
        ids.take(comp.id, Home::Project, "comp")?;
        same(id == &comp.id, || format!("comp {} is filed under another id", comp.id.number()))?;
        check_comp(comp, &mut ids)?;
    }
    for (id, bin) in &project.bins {
        ids.take(bin.id, Home::Project, "bin")?;
        same(id == &bin.id, || format!("bin {} is filed under another id", bin.id.number()))?;
    }
    for (id, bin) in &project.smart_bins {
        ids.take(bin.id, Home::Project, "smart bin")?;
        same(id == &bin.id, || format!("smart bin {} is filed under another id", bin.id.number()))?;
    }
    check_library(project)?;
    check_inputs(project)?;
    check_file_graphs(project)?;
    check_refs(project, &ids.homes)?;
    let mut fine = BTreeSet::new();
    for id in project.comps.keys() {
        check_nesting(*id, &|c| comps_in(project, c), &mut Vec::new(), &mut fine)?;
    }
    let mut fine = BTreeSet::new();
    for id in project.graphs.keys() {
        check_nesting(*id, &|g| graphs_in(project, g), &mut Vec::new(), &mut fine)?;
    }
    check_drivers(project)?;
    Ok(ids.homes)
}

struct Ids {
    next: u64,
    homes: Homes,
}

impl Ids {
    fn take(&mut self, id: impl AnyId, home: Home, what: &str) -> Result<(), EditError> {
        let number = id.number();
        same(number < self.next, || format!("{what} {number} has an id that was never given out"))?;
        let new = self.homes.insert(number, home).is_none();
        same(new, || format!("{what} {number} has the id of something else"))
    }

    fn take_markers(&mut self, markers: &[Marker], home: Home) -> Result<(), EditError> {
        for marker in markers {
            self.take(marker.id, home, "marker")?;
            let sane = marker.length.0 >= 0 && marker.frame.0.abs() <= MAX_FRAME && marker.length.0 <= MAX_FRAME;
            same(sane, || format!("marker {} is not at a real time", marker.id.number()))?;
        }
        Ok(())
    }

    fn take_items(&mut self, items: &Items, holder: Thing) -> Result<(), EditError> {
        for (family, item) in items.all() {
            self.take(item.id, Home::Holder(holder), family.code())?;
        }
        check_items(items)
    }
}

pub(crate) fn check_items(items: &Items) -> Result<(), EditError> {
    for (family, item) in items.all() {
        let name = item.id.number();
        let spec = item.spec(family).ok_or_else(|| {
            EditError::Broken(format!("{} {name} is of an unknown kind: {}", family.code(), item.kind.as_str()))
        })?;
        check_params(&item.params, name, |key, value| {
            let known = schema::item_params(family, spec).find(|s| s.key == key);
            known.map(|s| s.accept(value).as_ref() == Some(value))
        })?;
        for wanted in schema::item_params(family, spec) {
            same(item.params.get(&wanted.key).is_some(), || format!("part {name} lacks {}", wanted.key))?;
        }
    }
    Ok(())
}

fn same(ok: bool, why: impl FnOnce() -> String) -> Result<(), EditError> {
    if ok { Ok(()) } else { Err(EditError::Broken(why())) }
}

/// Longer than anybody makes: over a month at 24 frames per second. Keeps a slip of the keyboard from asking for a
/// waveform or an export without end.
const MAX_FRAME: i64 = 100_000_000;

fn check_comp(comp: &Comp, ids: &mut Ids) -> Result<(), EditError> {
    let (name, home) = (comp.id.number(), Home::Comp(comp.id));
    same(comp.size.iter().all(|s| (1..=32768).contains(s)), || format!("comp {name} has an impossible size"))?;
    same(comp.range.start < comp.range.end, || format!("comp {name} has no length"))?;
    let sane = comp.range.start.0 >= -MAX_FRAME && comp.range.end.0 <= MAX_FRAME;
    same(sane, || format!("comp {name} is longer than a comp can be"))?;
    for track in &comp.tracks {
        ids.take(track.id, home, "track")?;
    }
    for guide in &comp.ruler_guides {
        ids.take(guide.id, home, "ruler guide")?;
    }
    for (id, layer) in &comp.layers {
        ids.take(layer.id, home, "layer")?;
        same(id == &layer.id, || format!("layer {} is filed under another id", layer.id.number()))?;
        check_layer(comp, layer)?;
        ids.take_items(&layer.items, Thing::Layer(layer.id))?;
        ids.take_markers(&layer.markers, Home::Holder(Thing::Layer(layer.id)))?;
    }
    for (id, mask) in &comp.masks {
        ids.take(mask.id, home, "mask")?;
        same(id == &mask.id, || format!("mask {} is filed under another id", mask.id.number()))?;
        let there = mask.follows.is_none_or(|l| comp.layers.contains_key(&l));
        same(there, || format!("mask {} follows a layer that is not in its comp", mask.id.number()))?;
        check_params(&mask.params, mask.id.number(), |_, _| None)?;
        ids.take_items(&mask.items, Thing::Mask(mask.id))?;
    }
    ids.take_markers(&comp.markers, home)?;
    let mut seen = BTreeSet::new();
    let fine = |i: &CompInput| key_number(i.key.as_str()).is_some_and(|n| n < ids.next) && seen.insert(i.key.clone());
    same(comp.inputs.iter().all(fine), || format!("comp {name} has an input with a wrong key"))?;
    for group in &comp.groups {
        ids.take(group.id, home, "group")?;
        let there = group.layers.iter().all(|l| comp.layers.contains_key(l));
        same(there, || format!("group {} has a layer that is not in its comp", group.id.number()))?;
    }
    Ok(())
}

fn check_graph(graph: &Graph, ids: &mut Ids) -> Result<(), EditError> {
    let name = graph.id.number();
    ids.take_items(&graph.items, Thing::Graph(graph.id))?;
    let nodes: BTreeSet<_> = graph.items.of(Family::Node).iter().map(|n| n.id).collect();
    let ends = graph.links.iter().flat_map(|l| [l.from.node, l.to.node]);
    let known = ends.chain(graph.places.keys().copied()).all(|n| nodes.contains(&n));
    same(known, || format!("graph {name} has a line or a place for a node that is not there"))?;
    let inputs: BTreeSet<_> = graph.links.iter().map(|l| &l.to).collect();
    same(inputs.len() == graph.links.len(), || format!("graph {name} has two lines into one input"))?;
    let listed = graph.looks.keys().chain(graph.lists.keys()).chain(graph.repeats.iter().flat_map(|(a, b)| [a, b]));
    same(listed.into_iter().all(|n| nodes.contains(n)), || format!("graph {name} knows a node that is not there"))?;
    let ends = |(a, b): (&ItemId, &ItemId)| graph.is_kind(*a, kind::REPEAT_IN) && graph.is_kind(*b, kind::REPEAT_OUT);
    let all = nodes.iter().filter(|n| graph.is_kind(**n, kind::REPEAT_IN) || graph.is_kind(**n, kind::REPEAT_OUT));
    let paired = graph.repeats.iter().all(ends) && all.count() == graph.repeats.len() * 2;
    same(paired, || format!("graph {name} has a repeat without both its ends"))?;
    check_made_keys(graph, ids.next)?;
    check_order(graph)
}

/// What is set from outside is in the comp itself, and who shows the comp has a value for it.
fn check_inputs(project: &Project) -> Result<(), EditError> {
    for comp in project.comps.values() {
        let name = comp.id.number();
        for input in &comp.inputs {
            let is_here = project.comp_of(input.of.owner).is_some_and(|c| c.id == comp.id);
            let there = is_here && project.can_be_set_outside(&input.of);
            same(there, || format!("comp {name} has an input for a value that is not in it"))?;
        }
        for layer in comp.layers.values().filter(|l| l.shown_comp().is_some()) {
            let fits = |s: &schema::ParamSpec| {
                layer.params.get(&s.key).is_some_and(|p| p.fault(|v| s.accept(v).as_ref() == Some(v)).is_none())
            };
            let name = layer.id.number();
            same(project.comp_specs(layer).iter().all(fits), || format!("layer {name} lacks a value for its comp"))?;
        }
    }
    Ok(())
}

/// Only what makes files has comps and files. When it is no group it stands alone: nothing uses it, and it asks nobody
/// for anything. A group that makes files stands only in others that do.
fn check_file_graphs(project: &Project) -> Result<(), EditError> {
    for graph in project.graphs.values() {
        let name = graph.id.number();
        let fits = graph.nodes().iter().all(|n| graph.may_hold(n.kind.as_str()));
        same(fits, || format!("graph {name} has a node that can not lie there"))?;
        if graph.makes_files && !graph.is_group() {
            let alone = graph.inputs.is_empty() && graph.sections.is_empty();
            let alone = alone && graph.asset.as_ref().is_none_or(|a| !a.linked);
            same(alone, || format!("graph {name} makes files and is something else too"))?;
            same(project.users(graph.id).is_empty(), || format!("graph {name} makes files and is used as a group"))?;
        } else if graph.makes_files {
            same(project.is_only_in_files(graph.id), || format!("graph {name} makes files and is used by a layer"))?;
        }
    }
    Ok(())
}

/// The keys that are made while the app runs: never twice, and never one that can be given out again.
fn check_made_keys(graph: &Graph, next: u64) -> Result<(), EditError> {
    let name = graph.id.number();
    let own = graph.inputs.iter().map(|i| &i.key).chain(graph.sections.iter().map(|s| &s.key));
    let own = own.chain(graph.outputs.iter().flatten().map(|e| &e.key));
    let mut seen = BTreeSet::new();
    let mut fine = |key: &ParamKey| key_number(key.as_str()).is_some_and(|n| n < next) && seen.insert(key.clone());
    same(own.into_iter().all(&mut fine), || format!("graph {name} has an input or output with a wrong key"))?;
    for list in graph.lists.values() {
        let keys: BTreeSet<_> = list.iter().map(|e| e.key.as_str()).collect();
        let known = keys.iter().all(|k| key_number(k).is_some_and(|n| n < next));
        same(known && keys.len() == list.len(), || format!("graph {name} has a list with a wrong key"))?;
    }
    let fits = |i: &GraphInput| i.spec().accept(&i.default).as_ref() == Some(&i.default);
    same(graph.inputs.iter().all(fits), || format!("graph {name} has an input with an impossible default"))
}

/// Longer than anybody makes. What works a graph out goes as deep as its longest chain.
const MAX_IN_A_ROW: usize = 1000;

/// No node needs itself, and no chain is without end. The ends of a repeat hang together too.
fn check_order(graph: &Graph) -> Result<(), EditError> {
    let mut waits: BTreeMap<ItemId, usize> = graph.nodes().iter().map(|n| (n.id, 0)).collect();
    let mut feeds: BTreeMap<ItemId, Vec<ItemId>> = BTreeMap::new();
    let ways = graph.links.iter().map(|l| (l.from.node, l.to.node)).chain(graph.repeats.iter().map(|(a, b)| (*a, *b)));
    for (from, to) in ways {
        *waits.entry(to).or_default() += 1;
        feeds.entry(from).or_default().push(to);
    }
    let mut ready: Vec<ItemId> = waits.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id).collect();
    let (mut rounds, mut done) = (0, 0);
    while !ready.is_empty() {
        rounds += 1;
        done += ready.len();
        let mut next = Vec::new();
        for to in ready.iter().filter_map(|n| feeds.get(n)).flatten() {
            if let Some(left) = waits.get_mut(to) {
                *left -= 1;
                if *left == 0 {
                    next.push(*to);
                }
            }
        }
        ready = next;
    }
    let name = graph.id.number();
    same(done == waits.len(), || format!("graph {name} goes in a ring"))?;
    same(rounds <= MAX_IN_A_ROW, || format!("graph {name} has too many nodes in a row"))
}

pub(crate) fn check_layer(comp: &Comp, layer: &Layer) -> Result<(), EditError> {
    let name = layer.id.number();
    same(comp.track(layer.track).is_some(), || format!("layer {name} is on a track that does not exist"))?;
    same(layer.span.start < layer.span.end, || format!("layer {name} has no length"))?;
    same(layer.source_start.is_finite(), || format!("layer {name} starts at no real time"))?;
    same(layer.time.is_whole(), || format!("the time of layer {name} does not hang together"))?;
    same(layer.time.is_plain() || layer.kind.has_time(), || format!("layer {name} has no time to change"))?;
    check_parents(comp, layer)?;
    check_params(&layer.params, name, |key, value| layer.spec(key).map(|s| s.accept(value).as_ref() == Some(value)))?;
    for spec in schema::layer_params(&layer.kind) {
        same(layer.params.get(&spec.key).is_some(), || format!("layer {name} lacks {}", spec.key))?;
    }
    Ok(())
}

fn check_parents(comp: &Comp, layer: &Layer) -> Result<(), EditError> {
    let mut seen: BTreeSet<LayerId> = BTreeSet::from([layer.id]);
    let mut next = layer.parent;
    while let Some(id) = next {
        same(seen.insert(id), || format!("layer {} is its own parent", layer.id.number()))?;
        same(seen.len() <= MAX_CHAIN, || format!("layer {} has too many parents above it", layer.id.number()))?;
        let parent = comp.layers.get(&id);
        same(parent.is_some(), || format!("layer {} has a parent that is not in its comp", layer.id.number()))?;
        next = parent.and_then(|p| p.parent);
    }
    Ok(())
}

/// `fits`: may the value with this name be this? `None` = the name is not known here (a newer app wrote it, or it is
/// described while the app runs): then it only has to be well formed.
fn check_params(params: &ParamSet, owner: u64, fits: impl Fn(&str, &Value) -> Option<bool>) -> Result<(), EditError> {
    for (key, prop) in params.iter() {
        let key = key.as_str();
        let ok = |v: &Value| fits(key, v).unwrap_or_else(|| v.is_finite() && v.same_kind(&prop.base));
        if let Some(fault) = prop.fault(ok) {
            return Err(EditError::Broken(format!("{key} of {owner} has {fault}")));
        }
    }
    Ok(())
}

/// Whatever is pointed at must be there.
fn check_refs(project: &Project, homes: &Homes) -> Result<(), EditError> {
    let mut lost = None;
    let mut see = |thing: Thing| {
        let there = match thing {
            Thing::Comp(id) => project.comps.contains_key(&id),
            Thing::Media(id) => project.media.contains_key(&id),
            Thing::Graph(id) => project.graphs.contains_key(&id),
            Thing::Bin(id) => project.bins.contains_key(&id),
            Thing::SmartBin(id) => project.smart_bins.contains_key(&id),
            Thing::Track(id) => homes.contains_key(&id.number()),
            Thing::Layer(id) => homes.contains_key(&id.number()),
            Thing::Mask(id) => homes.contains_key(&id.number()),
            Thing::Item(id) => homes.contains_key(&id.number()),
            Thing::Marker(id) => homes.contains_key(&id.number()),
            Thing::Group(id) => homes.contains_key(&id.number()),
        };
        if !there {
            lost = Some(thing);
        }
    };
    project.graphs.values().for_each(|g| g.refs(&mut see));
    for comp in project.comps.values() {
        comp.inputs.iter().for_each(|i| i.refs(&mut see));
        comp.layers.values().for_each(|l| l.refs(&mut see));
        comp.masks.values().for_each(|m| m.refs(&mut see));
    }
    lost.map_or(Ok(()), |thing| Err(EditError::Broken(format!("something points at {thing:?}, which is not there"))))
}

fn comps_in(project: &Project, comp: CompId) -> Vec<CompId> {
    let inside = |l: &Layer| if let LayerKind::Comp { comp } = l.kind { Some(comp) } else { None };
    project.comps.get(&comp).map_or(Vec::new(), |c| c.layers.values().filter_map(|l| inside(l)).collect())
}

impl Project {
    /// Can a layer of this kind be in the comp? Not when what it shows is gone, nor a comp that has this one in it.
    pub fn can_show(&self, comp: CompId, kind: &LayerKind) -> bool {
        let LayerKind::Comp { comp: shown } = kind else {
            return kind.media().is_none_or(|m| self.media_item(m).is_some());
        };
        let (mut seen, mut next) = (BTreeSet::new(), vec![*shown]);
        while let Some(id) = next.pop() {
            if id == comp || self.comp(id).is_none() {
                return false;
            }
            if seen.insert(id) {
                next.extend(comps_in(self, id));
            }
        }
        true
    }
}

fn graphs_in(project: &Project, graph: GraphId) -> Vec<GraphId> {
    let mut out = Vec::new();
    if let Some(graph) = project.graphs.get(&graph) {
        graph.items.refs(&mut |t| {
            if let Thing::Graph(id) = t {
                out.push(id)
            }
        });
    }
    out
}

/// Nothing holds itself, also not through others.
fn check_nesting<T: Copy + Ord>(
    id: T,
    inside: &dyn Fn(T) -> Vec<T>,
    path: &mut Vec<T>,
    fine: &mut BTreeSet<T>,
) -> Result<(), EditError> {
    same(!path.contains(&id), || "a comp or graph would hold itself".to_owned())?;
    same(path.len() < MAX_CHAIN, || "comps or graphs lie too deep inside each other".to_owned())?;
    if fine.contains(&id) {
        return Ok(());
    }
    path.push(id);
    for inner in inside(id) {
        check_nesting(inner, inside, path, fine)?;
    }
    path.pop();
    fine.insert(id);
    Ok(())
}

/// Every value that follows others, and which.
fn driven(project: &Project) -> BTreeMap<Address, Vec<Address>> {
    let mut out = BTreeMap::new();
    let mut look = |owner: Thing, params: &ParamSet| {
        for (key, prop) in params.iter().filter(|(_, p)| !p.drivers.is_empty()) {
            let sources = prop.drivers.iter().map(|d| d.source.clone()).collect();
            out.insert(Address { owner, param: key.clone() }, sources);
        }
    };
    let mut look_at = |holder: Thing, params: Option<&ParamSet>, items: &Items| {
        params.into_iter().for_each(|p| look(holder, p));
        items.all().for_each(|(_, i)| look(Thing::Item(i.id), &i.params));
    };
    for comp in project.comps.values() {
        comp.layers.values().for_each(|l| look_at(Thing::Layer(l.id), Some(&l.params), &l.items));
        comp.masks.values().for_each(|m| look_at(Thing::Mask(m.id), Some(&m.params), &m.items));
    }
    project.graphs.values().for_each(|g| look_at(Thing::Graph(g.id), None, &g.items));
    out
}

fn check_drivers(project: &Project) -> Result<(), EditError> {
    let driven = driven(project);
    let mut depth = BTreeMap::new();
    for (address, sources) in &driven {
        for source in sources {
            // `prop` needs the finished index of the project; a new thing is there too, `Edit` keeps it up to date.
            let there = project.prop(source).is_some();
            same(there, || format!("{} follows a value that does not exist", address.param.as_str()))?;
        }
        chain_length(address, &driven, &mut Vec::new(), &mut depth)?;
    }
    Ok(())
}

fn chain_length<'a>(
    address: &'a Address,
    driven: &'a BTreeMap<Address, Vec<Address>>,
    path: &mut Vec<&'a Address>,
    known: &mut BTreeMap<&'a Address, usize>,
) -> Result<usize, EditError> {
    if let Some(length) = known.get(address) {
        return Ok(*length);
    }
    same(!path.contains(&address), || format!("{} would follow itself", address.param.as_str()))?;
    same(path.len() <= MAX_CHAIN, || format!("{} is in a chain of too many drivers", address.param.as_str()))?;
    path.push(address);
    let mut longest = 0;
    for source in driven.get(address).into_iter().flatten() {
        longest = longest.max(chain_length(source, driven, path, known)? + 1);
    }
    path.pop();
    same(longest <= MAX_CHAIN, || format!("{} is at the end of too many drivers", address.param.as_str()))?;
    known.insert(address, longest);
    Ok(longest)
}
