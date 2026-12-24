use super::Edit;
use crate::schema;
use crate::{EditError, Family, Home, Item, ItemId, Items, ParamKey, ParamSet, Thing};
use std::sync::Arc;

impl Edit<'_> {
    /// A new effect, shape, node ... at the end of its list, with the default of every value.
    pub fn add_item(&mut self, holder: Thing, family: Family, kind: &str) -> Result<ItemId, EditError> {
        let spec = schema::item(family, kind).ok_or(EditError::Missing("that kind of part"))?;
        let layer = if let Thing::Layer(id) = holder { self.project.layer(id).map(|l| &l.kind) } else { None };
        if !family.belongs(holder, layer) {
            return Err(EditError::BadValue(format!("{} {kind} can not be on this", family.code())));
        }
        let mut params = ParamSet::default();
        params.add_missing(schema::item_params(family, spec), self.sizes(holder)?);
        let id = self.new_id();
        let item = Item { id, kind: ParamKey::new(kind), name: None, enabled: true, params };
        self.items(holder)?.of_mut(family).push(item);
        self.file(id, Home::Holder(holder));
        Ok(id)
    }

    /// A copy right after the original, with everything it has.
    pub fn copy_item(&mut self, id: ItemId) -> Result<ItemId, EditError> {
        let holder = self.project.holder(id).ok_or(EditError::Missing("the part"))?;
        let found = self.project.items(holder).and_then(|i| i.get(id));
        let (family, original) = found.map(|(f, i)| (f, i.clone())).ok_or(EditError::Missing("the part"))?;
        let new = self.new_id();
        let mut copy = Item { id: new, ..original };
        copy.params.iter_mut().flat_map(|(_, p)| &mut p.keys).for_each(|k| k.id = self.new_id());
        let list = self.items(holder)?.of_mut(family);
        let place = list.iter().position(|i| i.id == id).map_or(list.len(), |i| i + 1);
        list.insert(place, copy);
        self.file(new, Home::Holder(holder));
        Ok(new)
    }

    /// Puts a list in another order: the numbers of its parts as they stand now. Refused when one is missing.
    pub fn sort_items(&mut self, holder: Thing, family: Family, order: &[usize]) -> Result<(), EditError> {
        let list = self.items(holder)?.of_mut(family);
        let sorted: Vec<Item> = order.iter().filter_map(|i| list.get(*i).cloned()).collect();
        let mut once = order.to_vec();
        once.sort_unstable();
        once.dedup();
        if sorted.len() != list.len() || once.len() != list.len() {
            return Err(EditError::BadValue("not all parts are in the new order".to_owned()));
        }
        *list = sorted;
        Ok(())
    }

    /// A part, to switch it off or change its values. Adding and removing have their own functions.
    pub fn item(&mut self, id: ItemId) -> Result<&mut Item, EditError> {
        let holder = self.project.holder(id).ok_or(EditError::Missing("the part"))?;
        self.items(holder)?.get_mut(id).ok_or(EditError::Missing("the part"))
    }

    /// The lists of a layer, mask or graph, for sorting them.
    pub fn items(&mut self, holder: Thing) -> Result<&mut Items, EditError> {
        match holder {
            Thing::Layer(id) => Ok(&mut self.layer(id)?.items),
            Thing::Mask(id) => Ok(&mut self.mask(id)?.items),
            Thing::Graph(id) => Ok(&mut self.graph(id)?.items),
            _ => Err(EditError::Missing("a list of parts")),
        }
    }

    /// Brings a project from a file up to what this version knows: values that came later get their default, and a value
    /// outside its range is brought inside. Gives the code names of what was changed.
    pub(crate) fn modernise(&mut self) -> Result<Vec<String>, EditError> {
        self.project.homes = Arc::new(self.project.work_out_homes());
        let mut changed = Vec::new();
        for holder in self.project.holders() {
            let sizes = self.sizes(holder)?;
            if let Thing::Layer(id) = holder {
                let layer = self.layer(id)?;
                let kind = layer.kind.clone();
                fit(&mut layer.params, || schema::layer_params(&kind), sizes, &mut changed);
            }
            for (family, item) in self.items(holder)?.all_mut() {
                let Some(spec) = item.spec(family) else { continue }; // `check` says what is wrong
                fit(&mut item.params, || schema::item_params(family, spec), sizes, &mut changed);
            }
        }
        self.settle_graphs(None);
        Ok(changed)
    }
}

pub(super) fn fit<'a, I: Iterator<Item = &'a schema::ParamSpec>>(
    params: &mut ParamSet,
    specs: impl Fn() -> I,
    sizes: schema::Sizes,
    changed: &mut Vec<String>,
) {
    params.add_missing(specs(), sizes);
    for spec in specs() {
        let Some(prop) = params.get_mut(&spec.key) else { continue };
        for value in std::iter::once(&mut prop.base).chain(prop.keys.iter_mut().map(|k| &mut k.value)) {
            let fits = spec.accept(value).unwrap_or_else(|| spec.default_value(sizes));
            if fits != *value {
                changed.push(spec.key.to_string());
                *value = fits;
            }
        }
    }
}
