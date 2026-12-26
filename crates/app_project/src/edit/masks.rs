use super::Edit;
use crate::refs::Refs;
use crate::{Address, EditError, Eval, Home, LayerId, Mask, MaskId, Moment, Name, Thing};
use app_geom::Mat3;
use app_time::Frame;
use std::collections::BTreeMap;
use std::sync::Arc;

impl Edit<'_> {
    /// Ties a mask to a layer, or frees it. Its shapes stay where they are at `frame`, and so do their keys to each
    /// other.
    pub fn set_follows(&mut self, id: MaskId, layer: Option<LayerId>, frame: Frame) -> Result<(), EditError> {
        let comp = self.home_comp(Thing::Mask(id))?;
        let now = Moment::new(comp, frame);
        let tied_at = layer.and_then(|l| Eval::new(self.project).trace_frame(l, now));
        let old = Arc::clone(self.project.mask(id).ok_or(EditError::Missing("the mask"))?);
        let new = Mask { follows: layer, tied_at, ..Mask::clone(&old) };
        let place = |edit: &Self, mask: &Mask| edit.runner.eval(edit.project).mask_matrix(mask, now);
        let change = place(self, &new).inverse().map_or(Mat3::IDENTITY, |new| new.after(&place(self, &old)));
        let mask = self.mask(id)?;
        (mask.follows, mask.tied_at) = (layer, tied_at);
        if change != Mat3::IDENTITY {
            mask.items.all_mut().for_each(|(_, shape)| super::loose::put_in_front(&mut shape.params, &change));
        }
        Ok(())
    }

    /// One more mask with the same shapes and keys, for somebody who shall no longer share it.
    pub fn copy_mask(&mut self, id: MaskId) -> Result<MaskId, EditError> {
        let comp = self.home_comp(Thing::Mask(id))?;
        let missing = EditError::Missing("the mask");
        let home = Arc::clone(self.project.comp(comp).ok_or(missing.clone())?);
        let mut mask = Mask::clone(home.masks.get(&id).ok_or(missing)?);
        mask.id = self.new_id();
        mask.name = Name::next(mask.code(), home.masks().map(|m| &m.name));
        let mut ids = BTreeMap::from([(Thing::Mask(id), Thing::Mask(mask.id))]);
        self.renew(&mut mask.params, &mut mask.items, &mut ids);
        mask.change_refs(&|t| Some(ids.get(&t).copied().unwrap_or(t)));
        self.file_items(&mask.items, Thing::Mask(mask.id));
        self.file(mask.id, Home::Comp(comp));
        let new = mask.id;
        self.comp(comp)?.masks.insert(new, Arc::new(mask));
        Ok(new)
    }
}

impl crate::Project {
    /// The values that point at a thing, outside the thing itself. An effect that uses a mask, a layer that shows a
    /// file through a value and code that names it all count.
    pub fn users_of(&self, thing: Thing) -> Vec<Address> {
        let holders = self.holders().into_iter().filter(|h| *h != thing && self.points_at(*h, |t| t == thing));
        let owners = holders.flat_map(|h| self.owners_in(h));
        let values = |owner: Thing| {
            let all = self.params(owner).into_iter().flat_map(|p| p.iter());
            all.filter(move |(_, prop)| prop.points_at(|t| t == thing))
                .map(move |(key, _)| Address::new(owner, key.as_str()))
        };
        owners.flat_map(values).collect()
    }
}
