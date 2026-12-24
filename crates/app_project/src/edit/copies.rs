use super::Edit;
use crate::refs::Refs;
use crate::{CompId, EditError, Home, ItemId, Items, Layer, LayerId, Mask, Name, ParamSet, Project, Thing, TrackId};
use app_time::Frame;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Where a copy goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyTo {
    pub layer: LayerId,
    pub track: TrackId,
    /// How much later than the original.
    pub by: Frame,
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
    pub fn paste_layers(&mut self, from: &Project, comp: CompId, copies: &[CopyTo]) -> Result<Vec<LayerId>, EditError> {
        let mut new_ids: BTreeMap<Thing, Thing> = BTreeMap::new();
        let mut layers = Vec::new();
        let mut masks = Vec::new();
        for copy in copies {
            let mut layer = Layer::clone(from.layer(copy.layer).ok_or(EditError::Missing("the layer"))?);
            let id: LayerId = self.new_id();
            new_ids.insert(Thing::Layer(layer.id), Thing::Layer(id));
            let home = from.comp_of(Thing::Layer(layer.id)).ok_or(EditError::Missing("the comp"))?;
            for original in home.masks().filter(|m| m.follows == Some(layer.id)) {
                let mut mask = Mask::clone(original);
                mask.id = self.new_id();
                new_ids.insert(Thing::Mask(original.id), Thing::Mask(mask.id));
                self.renew(&mut mask.params, &mut mask.items, &mut new_ids);
                masks.push(mask);
            }
            (layer.id, layer.track) = (id, copy.track);
            layer.markers.iter_mut().for_each(|m| m.id = self.new_id());
            self.renew(&mut layer.params, &mut layer.items, &mut new_ids);
            layers.push((layer, copy.by));
        }
        let there = Arc::clone(&self.project.homes);
        let to = |thing: Thing| {
            let new = new_ids.get(&thing).copied();
            let here = || from.comp_of(thing).is_none_or(|c| c.id == comp);
            let stays = || there.contains_key(&thing.number());
            new.or_else(|| {
                let reaches = here() || !matches!(thing, Thing::Layer(_) | Thing::Mask(_));
                (reaches && stays()).then_some(thing)
            })
        };
        let mut made = Vec::new();
        for (mut layer, by) in layers {
            layer.change_refs(&to);
            let id = layer.id;
            self.file_items(&layer.items, Thing::Layer(id));
            layer.markers.iter().for_each(|m| self.file(m.id, Home::Holder(Thing::Layer(id))));
            self.comp(comp)?.layers.insert(id, Arc::new(layer));
            self.file(id, Home::Comp(comp));
            self.move_layer(id, by)?;
            made.push(id);
        }
        for mut mask in masks {
            mask.change_refs(&to);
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
        if let Some(Name::Numbered { kind, .. }) = &item.name {
            let taken =
                self.project.items(holder).into_iter().flat_map(|i| i.of(family)).filter_map(|i| i.name.as_ref());
            copy.name = Some(Name::next(kind, taken));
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
