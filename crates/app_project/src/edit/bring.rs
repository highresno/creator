//! A comp or a graph from another project, with everything it is made of. Used in both ways between a project and his
//! library, so what he keeps and what he gets are made by the same few lines.

use super::Edit;
use crate::refs::Refs;
use crate::{
    Address, AnyId, Comp, CompId, EditError, Graph, GraphId, ItemId, Items, Layer, Mask, MediaItem, Name, ParamSet,
    Project, Thing,
};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

impl Project {
    /// What comes along when it goes to another project: itself first, then the comps, graphs and files it is made of,
    /// in the order they are met. A graph that makes files comes without what is put into it: that is another project's.
    pub fn comes_with(&self, thing: Thing) -> Vec<Thing> {
        let mut out = vec![thing];
        let mut next = 0;
        while let Some(one) = out.get(next).copied() {
            next += 1;
            let makes_files = matches!(one, Thing::Graph(g) if self.graph(g).is_some_and(|g| g.makes_files));
            for part in self.made_of(one) {
                let is_put_in = makes_files && !matches!(part, Thing::Graph(_));
                if self.has(part) && !is_put_in && !out.contains(&part) {
                    out.push(part);
                }
            }
        }
        out
    }

    /// The comp or graph it lies in, or itself.
    fn root_of(&self, thing: Thing) -> Option<Thing> {
        match thing {
            Thing::Comp(_) | Thing::Graph(_) | Thing::Media(_) => Some(thing),
            _ => self.comp_of(thing).map(|c| Thing::Comp(c.id)).or_else(|| self.graph_around(thing)),
        }
    }

    fn graph_around(&self, thing: Thing) -> Option<Thing> {
        let Thing::Item(item) = thing else { return None };
        self.holder(item).filter(|h| matches!(h, Thing::Graph(_)))
    }

    /// The values in it that follow something, or have code about something, that does not come along.
    pub fn reaching_out(&self, thing: Thing) -> Vec<Address> {
        let with: BTreeSet<Thing> = self.comes_with(thing).into_iter().collect();
        let is_out = |t: Thing| self.root_of(t).is_none_or(|root| !with.contains(&root));
        let is_in = |h: &Thing| self.root_of(*h).is_some_and(|root| with.contains(&root));
        let mut out = Vec::new();
        for owner in self.holders().into_iter().filter(is_in).flat_map(|h| self.owners_in(h)) {
            for (key, prop) in self.params(owner).into_iter().flat_map(|p| p.iter()) {
                let code = prop.expression.iter().flat_map(|e| &e.refs).flatten().copied();
                if prop.drivers.iter().map(|d| d.source.owner).chain(code).any(is_out) {
                    out.push(Address { owner, param: key.clone() });
                }
            }
        }
        out
    }
}

/// What each number of the other project is here.
#[derive(Default)]
struct Numbers(BTreeMap<u64, u64>);

impl Numbers {
    fn of<T: AnyId>(&self, id: T) -> T {
        self.0.get(&id.number()).map_or(id, |n| T::from_number(*n))
    }

    fn thing(&self, thing: Thing) -> Option<Thing> {
        self.0.get(&thing.number()).map(|n| thing.with_number(*n))
    }

    fn params(&self, params: &mut ParamSet, owner: Thing) {
        for (_, prop) in params.iter_mut() {
            prop.keys.iter_mut().for_each(|k| k.id = self.of(k.id));
            // What looks like chance is the same wherever it goes.
            prop.expression.iter_mut().for_each(|e| e.seed = Some(e.seed.unwrap_or(owner)));
        }
    }

    fn items(&self, items: &mut Items) {
        for (_, item) in items.all_mut() {
            let owner = Thing::Item(item.id);
            item.id = self.of(item.id);
            self.params(&mut item.params, owner);
        }
    }

    fn comp(&self, from: &Comp, id: CompId, name: Name) -> Comp {
        let to = |thing| self.thing(thing);
        let mut comp = Comp { id, name, filing: Default::default(), asset: None, ..from.clone() };
        comp.tracks.iter_mut().for_each(|t| t.id = self.of(t.id));
        comp.markers.iter_mut().for_each(|m| m.id = self.of(m.id));
        comp.ruler_guides.iter_mut().for_each(|g| g.id = self.of(g.id));
        for group in &mut comp.groups {
            group.id = self.of(group.id);
            group.layers.iter_mut().for_each(|l| *l = self.of(*l));
        }
        comp.inputs.iter_mut().for_each(|i| i.change_refs(&to));
        let layers = std::mem::take(&mut comp.layers).into_values().map(|layer| {
            let mut layer = Layer::clone(&layer);
            let owner = Thing::Layer(layer.id);
            (layer.id, layer.track) = (self.of(layer.id), self.of(layer.track));
            layer.markers.iter_mut().for_each(|m| m.id = self.of(m.id));
            self.params(&mut layer.params, owner);
            self.items(&mut layer.items);
            layer.change_refs(&to);
            (layer.id, Arc::new(layer))
        });
        comp.layers = layers.collect();
        let masks = std::mem::take(&mut comp.masks).into_values().map(|mask| {
            let mut mask = Mask::clone(&mask);
            let owner = Thing::Mask(mask.id);
            mask.id = self.of(mask.id);
            self.params(&mut mask.params, owner);
            self.items(&mut mask.items);
            mask.change_refs(&to);
            (mask.id, Arc::new(mask))
        });
        comp.masks = masks.collect();
        comp
    }

    fn graph(&self, from: &Graph, id: GraphId, name: Name) -> Graph {
        let mut graph = Graph { id, name, asset: None, ..from.clone() };
        self.items(&mut graph.items);
        graph.change_refs(&|thing| self.thing(thing));
        graph
    }
}

fn of_params(params: &ParamSet, out: &mut Vec<u64>) {
    out.extend(params.iter().flat_map(|(_, p)| &p.keys).map(|k| k.id.number()));
}

fn of_items(items: &Items, out: &mut Vec<u64>) {
    items.all().for_each(|(_, item)| {
        out.push(item.id.number());
        of_params(&item.params, out);
    });
}

/// Everything in a comp that has a number, in order: what lies above what does not change on the way.
fn numbers_in(comp: &Comp) -> Vec<u64> {
    let mut out: Vec<u64> = comp.tracks.iter().map(|t| t.id.number()).collect();
    out.extend(comp.markers.iter().map(|m| m.id.number()));
    out.extend(comp.ruler_guides.iter().map(|g| g.id.number()));
    out.extend(comp.groups.iter().map(|g| g.id.number()));
    for layer in comp.layers.values() {
        out.push(layer.id.number());
        out.extend(layer.markers.iter().map(|m| m.id.number()));
        of_params(&layer.params, &mut out);
        of_items(&layer.items, &mut out);
    }
    for mask in comp.masks.values() {
        out.push(mask.id.number());
        of_params(&mask.params, &mut out);
        of_items(&mask.items, &mut out);
    }
    out.sort_unstable();
    out
}

impl Edit<'_> {
    /// A comp or a graph from another project. Files that are here already are used as they are.
    pub fn bring(&mut self, from: &Project, thing: Thing) -> Result<Thing, EditError> {
        self.bring_as(from, thing, None)
    }

    /// `known` = what it becomes here, when that is there already and empty.
    pub(super) fn bring_as(&mut self, from: &Project, thing: Thing, known: Option<Thing>) -> Result<Thing, EditError> {
        if !from.has(thing) || !matches!(thing, Thing::Comp(_) | Thing::Graph(_)) {
            return Err(EditError::Missing("what is brought"));
        }
        let mut numbers = Numbers::default();
        let with = from.comes_with(thing);
        let mut files = Vec::new();
        for one in &with {
            let there = match one {
                Thing::Media(id) => from.media_item(*id).and_then(|m| self.same_file(m)),
                _ => known.filter(|_| *one == thing),
            };
            let new = there.map_or_else(|| self.new_number(), Thing::number);
            numbers.0.insert(one.number(), new);
            let inside = match one {
                Thing::Comp(id) => from.comp(*id).map(|c| numbers_in(c)).unwrap_or_default(),
                Thing::Graph(id) => {
                    let mut out = Vec::new();
                    from.graph(*id).into_iter().for_each(|g| of_items(&g.items, &mut out));
                    out.sort_unstable();
                    out
                }
                Thing::Media(id) => {
                    files.extend(from.media_item(*id).filter(|_| there.is_none()));
                    Vec::new()
                }
                _ => Vec::new(),
            };
            for old in inside {
                let new = self.new_number();
                numbers.0.insert(old, new);
            }
        }
        // The keys of inputs have numbers too, and a new one must never get one that is taken.
        self.project.next_id = self.project.next_id.max(from.next_id);
        for file in files {
            let id = numbers.of(file.id);
            let new = MediaItem { id, filing: Default::default(), ..MediaItem::clone(file) };
            self.project.media.insert(id, Arc::new(new));
        }
        for one in with {
            match one {
                Thing::Comp(id) => {
                    let old = from.comp(id).ok_or(EditError::Missing("the comp"))?;
                    let taken: Vec<_> = self.project.comps().map(|c| c.name.clone()).collect();
                    let new = numbers.comp(old, numbers.of(id), free_name(&old.name, &taken));
                    self.project.comps.insert(new.id, Arc::new(new));
                }
                Thing::Graph(id) => {
                    let old = from.graph(id).ok_or(EditError::Missing("the graph"))?;
                    let taken: Vec<_> = self.project.graphs().map(|g| g.name.clone()).collect();
                    let new = numbers.graph(old, numbers.of(id), free_name(&old.name, &taken));
                    self.project.graphs.insert(new.id, Arc::new(new));
                }
                _ => {}
            }
        }
        self.project.homes = Arc::new(self.project.work_out_homes());
        numbers.thing(thing).ok_or(EditError::Missing("what is brought"))
    }

    fn new_number(&mut self) -> u64 {
        self.new_id::<ItemId>().number()
    }

    /// The same file with the same choices about its colours.
    fn same_file(&self, wanted: &MediaItem) -> Option<Thing> {
        let is_same = |m: &&Arc<MediaItem>| m.path == wanted.path && m.color == wanted.color && m.scene == wanted.scene;
        self.project.media().find(is_same).map(|m| Thing::Media(m.id))
    }

    /// Values in it that follow what does not come along stay as they are at `frame`, or move as they did.
    pub fn cut_loose(&mut self, thing: Thing) -> Result<(), EditError> {
        for at in self.project.reaching_out(thing) {
            let before = self.project.clone();
            let Some(prop) = before.prop(&at).filter(|p| !p.drivers.is_empty()) else { continue };
            let layer = crate::Eval::new(&before).layer_of(at.owner).and_then(|l| before.layer(l));
            let start = layer.map_or(Frame(0), |l| l.span.start);
            let loose = self.without_drivers(&before, &at, prop, start);
            *self.prop(&at)? = crate::Prop { drivers: Vec::new(), ..loose };
        }
        Ok(())
    }
}

/// A numbered name gets the lowest free number when its own is taken.
fn free_name(name: &Name, taken: &[Name]) -> Name {
    match name {
        Name::Numbered { kind, .. } if taken.contains(name) => Name::next(kind, taken.iter()),
        _ => name.clone(),
    }
}
