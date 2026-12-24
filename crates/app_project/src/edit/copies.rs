use super::Edit;
use crate::refs::Refs;
use crate::{CompId, EditError, Home, Items, Layer, LayerId, Mask, ParamSet, Thing, TrackId};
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
        let from = self.project.clone();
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
        let project = &from;
        let to = |thing: Thing| {
            let new = new_ids.get(&thing).copied();
            let here = || project.comp_of(thing).is_none_or(|c| c.id == comp);
            new.or_else(|| (here() || !matches!(thing, Thing::Layer(_) | Thing::Mask(_))).then_some(thing))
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

    /// New ids for the parts and keys of a copy.
    fn renew(&mut self, params: &mut ParamSet, items: &mut Items, new_ids: &mut BTreeMap<Thing, Thing>) {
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
        }
    }

    fn file_items(&mut self, items: &Items, holder: Thing) {
        items.all().for_each(|(_, i)| self.file(i.id, Home::Holder(holder)));
    }
}
