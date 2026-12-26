use super::Edit;
use super::layers::shift_keys;
use super::nest::change_values;
use super::sources::sources_of;
use super::stack::Lands;
use crate::refs::Refs;
use crate::{
    Address, CompId, EditError, Eval, Family, Home, ItemId, Items, Layer, LayerId, LayerKind, Mask, ParamSet, Project,
    Prop, Thing, TrackId,
};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Where a copy goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyTo {
    pub layer: LayerId,
    pub track: TrackId,
    /// How much later than the original.
    pub by: Frame,
}

fn copy_of<T: Clone>(one: &Arc<T>) -> T {
    T::clone(one)
}

impl Edit<'_> {
    /// Copies layers, with all that is on them and the masks that follow them, into `comp`. Things that pointed at each
    /// other point at each other's copies; what they pointed at outside stays the same, except parents and masks when
    /// the copy lands in another comp. The new layers come back in the order asked for.
    pub fn copy_layers(&mut self, comp: CompId, copies: &[CopyTo]) -> Result<Vec<LayerId>, EditError> {
        self.paste_layers(&self.project.clone(), comp, copies)
    }

    /// The same from an earlier state of this project, where the layers may be gone since. What the copies point at
    /// and is not there any more is let go.
    ///
    /// In another comp they look the same as where they were: masks come along, movement they got from a layer that does
    /// not becomes keyframes, and what cuts them out comes as a copy nobody sees.
    pub fn paste_layers(&mut self, from: &Project, comp: CompId, copies: &[CopyTo]) -> Result<Vec<LayerId>, EditError> {
        let mut from = from.clone();
        let mut all = copies.to_vec();
        let away = |from: &Project, layer| from.comp_of(Thing::Layer(layer)).is_some_and(|c| c.id != comp);
        if copies.iter().any(|c| away(&from, c.layer)) {
            all = self.with_sources(&mut from, comp, copies)?;
            Edit::new(&mut from).loosen(&all)?;
        }
        self.keep_movement(&mut from, &all)?;
        let made = self.paste(&from, comp, &all)?;
        for source in made.iter().skip(copies.len()) {
            self.layer(*source)?.muted = true;
        }
        Ok(made.into_iter().take(copies.len()).collect())
    }

    /// Were these cut out of this comp, and are they still gone?
    pub fn can_come_back(&self, before: &Project, comp: CompId, layers: &[LayerId]) -> bool {
        let is_from_here = |l: &LayerId| before.comp_of(Thing::Layer(*l)).is_some_and(|c| c.id == comp);
        layers.iter().all(|l| is_from_here(l) && !self.project.has(Thing::Layer(*l)))
    }

    /// Layers that were cut, put in again as themselves: what pointed at them does so again, unless it was changed
    /// since. `before` and `after` = the project on both sides of the cut.
    pub fn bring_back_layers(
        &mut self,
        before: &Project,
        after: &Project,
        comp: CompId,
        back: &[CopyTo],
    ) -> Result<Vec<LayerId>, EditError> {
        let there_before = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        let mut from = before.clone();
        self.keep_movement(&mut from, back)?;
        let coming: BTreeSet<Thing> = back.iter().flat_map(|c| before.inside(Thing::Layer(c.layer))).collect();
        for copy in back {
            let mut layer = Layer::clone(from.layer(copy.layer).ok_or(EditError::Missing("the layer"))?);
            layer.track = copy.track;
            self.file_items(&layer.items, Thing::Layer(layer.id));
            layer.markers.iter().for_each(|m| self.file(m.id, Home::Holder(Thing::Layer(copy.layer))));
            self.comp(comp)?.layers.insert(copy.layer, Arc::new(layer));
            self.file(copy.layer, Home::Comp(comp));
            self.move_layer(copy.layer, copy.by)?;
        }
        let there = Arc::clone(&self.project.homes);
        let stays = |thing: Thing| (self.project.has(thing) || there.contains_key(&thing.number())).then_some(thing);
        let mut again = Vec::new();
        for holder in before.holders() {
            let is_cut = coming.contains(&holder);
            if !is_cut && !before.points_at(holder, |t| coming.contains(&t)) {
                continue;
            }
            let (mut layer, mut mask, mut graph) = (None, None, None);
            match holder {
                Thing::Layer(id) if is_cut => layer = self.project.layer(id).map(copy_of),
                Thing::Layer(id) if self.project.layer(id) == after.layer(id) => layer = before.layer(id).map(copy_of),
                Thing::Mask(id) if self.project.mask(id) == after.mask(id) => mask = before.mask(id).map(copy_of),
                Thing::Graph(id) if self.project.graph(id) == after.graph(id) => graph = before.graph(id).map(copy_of),
                _ => {}
            }
            layer.iter_mut().for_each(|l| l.change_refs(&stays));
            mask.iter_mut().for_each(|m| m.change_refs(&stays));
            graph.iter_mut().for_each(|g| g.change_refs(&stays));
            again.push((holder, layer, mask, graph));
        }
        for (holder, layer, mask, graph) in again {
            if let (Thing::Layer(id), Some(new)) = (holder, layer) {
                *self.layer(id)? = new;
                self.freed.insert(id);
            }
            if let (Thing::Mask(id), Some(mut new)) = (holder, mask) {
                // It follows a layer that is back at another time.
                if let Some(copy) = back.iter().find(|c| Some(c.layer) == new.follows) {
                    new.param_sets_mut().for_each(|params| shift_keys(params, copy.by));
                }
                *self.mask(id)? = new;
            }
            if let (Thing::Graph(id), Some(new)) = (holder, graph) {
                *self.graph(id)? = new;
            }
        }
        let groups = before.comp(comp).map(|c| c.groups.clone()).unwrap_or_default();
        for group in &mut self.comp(comp)?.groups {
            let Some(old) = groups.iter().find(|g| g.id == group.id) else { continue };
            let is_back = |l: &&LayerId| coming.contains(&Thing::Layer(**l)) && !group.layers.contains(l);
            let back: Vec<_> = old.layers.iter().filter(is_back).copied().collect();
            group.layers.extend(back);
        }
        let depth = before.comp(comp).map(|c| c.draw_order()).unwrap_or_default();
        let is_back = |l: &LayerId| back.iter().any(|c| c.layer == *l);
        let laid: Vec<_> = depth.iter().map(|l| l.id).filter(is_back).map(|l| (l, None)).collect();
        self.lay(&there_before, &laid, &|_| Lands::Beside, Frame(0))?;
        Ok(back.iter().map(|c| c.layer).collect())
    }

    /// Also the layers in the other comp that are needed to see these, each to a new track on top.
    fn with_sources(&mut self, from: &mut Project, comp: CompId, copies: &[CopyTo]) -> Result<Vec<CopyTo>, EditError> {
        let mut out = copies.to_vec();
        let homes: BTreeSet<CompId> =
            copies.iter().filter_map(|c| from.comp_of(Thing::Layer(c.layer))).map(|c| c.id).collect();
        for home in homes {
            let by = copies.first().map_or(Frame(0), |c| c.by);
            for layer in sources_of(from, home, &|l| copies.iter().any(|c| c.layer == l)) {
                out.push(CopyTo { layer, track: self.add_track(comp, None)?, by });
            }
        }
        Ok(out)
    }

    /// Before they are copied out of their comp, in a project that is only made for it: nothing hangs on what stays.
    fn loosen(&mut self, copies: &[CopyTo]) -> Result<(), EditError> {
        let comes = |l: LayerId| copies.iter().any(|c| c.layer == l);
        for copy in copies {
            let Some(layer) = self.project.layer(copy.layer).cloned() else { continue };
            let start = layer.span.start;
            if layer.kind == LayerKind::Camera {
                self.loosen_camera(layer.id, &comes, start)?;
            } else if layer.parent.is_some_and(|p| !comes(p)) {
                self.loosen_layer(layer.id, start)?;
            }
            let home = self.home_comp(Thing::Layer(layer.id))?;
            let masks: Vec<_> = self.project.comp(home).into_iter().flat_map(|c| c.masks()).cloned().collect();
            let used = masks.iter().filter(|m| layer.points_at(|t| t == Thing::Mask(m.id)));
            for mask in used.filter(|m| m.follows.is_some_and(|l| !comes(l))) {
                let loose = self.loose_mask(mask.id, start)?;
                *self.mask(mask.id)? = loose;
            }
        }
        Ok(())
    }

    /// A value that follows one that is gone by now moves on as it did.
    fn keep_movement(&mut self, from: &mut Project, copies: &[CopyTo]) -> Result<(), EditError> {
        let before = from.clone();
        let eval = Eval::new(&before);
        for copy in copies {
            let Some(start) = before.layer(copy.layer).map(|l| l.span.start) else { continue };
            for owner in before.owners_in(Thing::Layer(copy.layer)) {
                for (key, prop) in before.params(owner).into_iter().flat_map(|p| p.iter()) {
                    let comes = |t: Thing| copies.iter().any(|c| eval.layer_of(t) == Some(c.layer));
                    let is_gone = |t: Thing| !comes(t) && !self.project.has(t);
                    if prop.drivers.iter().any(|d| is_gone(d.source.owner)) {
                        let at = Address { owner, param: key.clone() };
                        let kept = self.without_drivers(&before, &at, prop, start);
                        *Edit::new(from).prop(&at)? = Prop { drivers: Vec::new(), ..kept };
                    }
                }
            }
        }
        Ok(())
    }

    fn paste(&mut self, from: &Project, comp: CompId, copies: &[CopyTo]) -> Result<Vec<LayerId>, EditError> {
        let before = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        let mut new_ids: BTreeMap<Thing, Thing> = BTreeMap::new();
        let mut layers = Vec::new();
        let mut masks = Vec::new();
        for copy in copies {
            let mut layer = Layer::clone(from.layer(copy.layer).ok_or(EditError::Missing("the layer"))?);
            let id: LayerId = self.new_id();
            new_ids.insert(Thing::Layer(layer.id), Thing::Layer(id));
            let home = from.comp_of(Thing::Layer(layer.id)).ok_or(EditError::Missing("the comp"))?;
            let is_away = home.id != comp;
            let is_used = |id| is_away && layer.points_at(|t| t == Thing::Mask(id));
            for original in home.masks().filter(|m| m.follows == Some(layer.id) || is_used(m.id)) {
                if is_away && new_ids.contains_key(&Thing::Mask(original.id)) {
                    continue;
                }
                let mut mask = Mask::clone(original);
                mask.id = self.new_id();
                new_ids.insert(Thing::Mask(original.id), Thing::Mask(mask.id));
                self.renew(&mut mask.params, &mut mask.items, &mut new_ids);
                let followed = copies.iter().find(|c| Some(c.layer) == original.follows).unwrap_or(copy);
                mask.param_sets_mut().for_each(|params| shift_keys(params, followed.by));
                masks.push(mask);
            }
            (layer.id, layer.track) = (id, copy.track);
            layer.markers.iter_mut().for_each(|m| m.id = self.new_id());
            self.renew(&mut layer.params, &mut layer.items, &mut new_ids);
            layers.push((layer, copy.by));
        }
        let there = Arc::clone(&self.project.homes);
        // A value that follows another one, and code, may reach into another comp.
        let far = |thing: Thing| {
            let stays = || there.contains_key(&thing.number()).then_some(thing);
            new_ids.get(&thing).copied().or_else(stays)
        };
        let is_new: BTreeSet<Thing> = new_ids.values().copied().collect();
        let near = |thing: Thing| {
            let here = || from.comp_of(thing).is_none_or(|c| c.id == comp);
            (is_new.contains(&thing) || !matches!(thing, Thing::Layer(_) | Thing::Mask(_)) || here()).then_some(thing)
        };
        let mut made = Vec::new();
        for (mut layer, by) in layers {
            layer.change_refs(&far);
            layer.parent = layer.parent.filter(|p| near(Thing::Layer(*p)).is_some());
            layer.param_sets_mut().for_each(|p| change_values(p, &near));
            let id = layer.id;
            self.file_items(&layer.items, Thing::Layer(id));
            layer.markers.iter().for_each(|m| self.file(m.id, Home::Holder(Thing::Layer(id))));
            self.comp(comp)?.layers.insert(id, Arc::new(layer));
            self.file(id, Home::Comp(comp));
            self.move_layer(id, by)?;
            made.push(id);
        }
        // They lie to each other as those they are copies of.
        let depth: Vec<_> = from.comps().flat_map(|c| c.draw_order()).map(|l| l.id).collect();
        let mut laid: Vec<_> = made.iter().zip(copies).map(|(new, copy)| (*new, Some(copy.layer))).collect();
        laid.sort_by_key(|(_, of)| depth.iter().position(|l| Some(*l) == *of));
        self.lay(&before, &laid, &|_| Lands::Beside, Frame(0))?;
        for mut mask in masks {
            mask.change_refs(&far);
            mask.follows = mask.follows.filter(|l| near(Thing::Layer(*l)).is_some());
            change_values(&mut mask.params, &near);
            mask.items.all_mut().for_each(|(_, i)| change_values(&mut i.params, &near));
            self.file_items(&mask.items, Thing::Mask(mask.id));
            self.file(mask.id, Home::Comp(comp));
            self.comp(comp)?.masks.insert(mask.id, Arc::new(mask));
        }
        Ok(made)
    }

    /// A copy of one effect, shape, node ... right after it in its list, with its keyframes.
    pub fn copy_item(&mut self, id: ItemId) -> Result<ItemId, EditError> {
        let gone = EditError::Missing("the part");
        let holder = self.project.holder(id).ok_or(gone.clone())?;
        let (family, item) = self.project.items(holder).and_then(|i| i.get(id)).ok_or(gone)?;
        let mut copy = item.clone();
        if let Some(name) = &item.name {
            let taken =
                self.project.items(holder).into_iter().flat_map(|i| i.of(family)).filter_map(|i| i.name.as_ref());
            copy.name = Some(name.of_copy(taken));
        }
        copy.id = self.new_id();
        self.renew_keys(&mut copy.params);
        let new = copy.id;
        let list = self.items(holder)?.of_mut(family);
        let at = list.iter().position(|i| i.id == id).map_or(list.len(), |i| i + 1);
        list.insert(at, copy);
        self.file(new, Home::Holder(holder));
        Ok(new)
    }

    /// Effects of a layer in `from`, an earlier state of this project, at the end of those on another layer. Their
    /// keyframes are as far from the start of the clip as they were. What they point at that is gone, or is a layer or a
    /// mask of another comp, is let go.
    pub fn paste_effects(
        &mut self,
        from: &Project,
        layer: LayerId,
        effects: &[ItemId],
        to: LayerId,
    ) -> Result<Vec<ItemId>, EditError> {
        let gone = EditError::Missing("the layer");
        let was = from.layer(layer).ok_or(gone.clone())?;
        let by = self.project.layer(to).ok_or(gone)?.span.start - was.span.start;
        let mut new_ids: BTreeMap<Thing, Thing> = BTreeMap::from([(Thing::Layer(layer), Thing::Layer(to))]);
        let mut copies: Vec<_> =
            was.items.of(Family::Effect).iter().filter(|i| effects.contains(&i.id)).cloned().collect();
        for copy in &mut copies {
            let id = self.new_id();
            new_ids.insert(Thing::Item(copy.id), Thing::Item(id));
            copy.id = id;
            self.renew_keys(&mut copy.params);
            shift_keys(&mut copy.params, by);
        }
        let project = &*self.project;
        let home = project.comp_of(Thing::Layer(to)).map(|c| c.id);
        let far = |thing: Thing| {
            let stays = || project.homes.contains_key(&thing.number()).then_some(thing);
            new_ids.get(&thing).copied().or_else(stays)
        };
        let near = |thing: Thing| {
            let is_here = project.comp_of(thing).is_some_and(|c| Some(c.id) == home);
            (is_here || !matches!(thing, Thing::Layer(_) | Thing::Mask(_))).then_some(thing)
        };
        for copy in &mut copies {
            copy.change_refs(&far);
            change_values(&mut copy.params, &near);
        }
        let made: Vec<_> = copies.iter().map(|i| i.id).collect();
        self.items(Thing::Layer(to))?.of_mut(Family::Effect).extend(copies);
        made.iter().for_each(|id| self.file(*id, Home::Holder(Thing::Layer(to))));
        Ok(made)
    }

    /// `after` is the rest of the same clip: what looks like chance in it goes on as it was.
    pub(super) fn go_on_with_chance(&mut self, id: LayerId, after: LayerId) -> Result<(), EditError> {
        let layer = self.project.layer(id).ok_or(EditError::Missing("the layer"))?;
        let owners = std::iter::once(Thing::Layer(id)).chain(layer.items.all().map(|(_, i)| Thing::Item(i.id)));
        let seed = |(owner, set): (Thing, &ParamSet)| -> Vec<_> {
            set.iter().map(|(_, p)| p.expression.as_ref().map(|e| e.seed.unwrap_or(owner))).collect()
        };
        let seeds: Vec<_> = owners.zip(layer.param_sets()).map(seed).collect();
        if seeds.iter().flatten().all(Option::is_none) {
            return Ok(());
        }
        for (set, seeds) in self.layer(after)?.param_sets_mut().zip(seeds) {
            for ((_, prop), seed) in set.iter_mut().zip(seeds) {
                prop.expression.iter_mut().for_each(|e| e.seed = seed);
            }
        }
        Ok(())
    }

    /// New ids for the parts and keys of a copy.
    pub(super) fn renew(&mut self, params: &mut ParamSet, items: &mut Items, new_ids: &mut BTreeMap<Thing, Thing>) {
        self.renew_keys(params);
        for (_, item) in items.all_mut() {
            let id = self.new_id();
            new_ids.insert(Thing::Item(item.id), Thing::Item(id));
            item.id = id;
            self.renew_keys(&mut item.params);
        }
    }

    fn renew_keys(&mut self, params: &mut ParamSet) {
        for (_, prop) in params.iter_mut() {
            prop.keys.iter_mut().for_each(|k| k.id = self.new_id());
            // A copy that wiggled just like the first one would look like a mistake.
            prop.expression.iter_mut().for_each(|e| e.seed = None);
        }
    }

    pub(super) fn file_items(&mut self, items: &Items, holder: Thing) {
        items.all().for_each(|(_, i)| self.file(i.id, Home::Holder(holder)));
    }
}
