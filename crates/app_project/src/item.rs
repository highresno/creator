use crate::schema::{self, ItemSpec, ParamSpec, Sizes};
use crate::{ItemId, LayerKind, Name, Prop, Thing, Value};
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A code name: of a parameter, an effect, a choice.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ParamKey(Arc<str>);

impl ParamKey {
    pub fn new(key: &str) -> Self {
        Self(key.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for ParamKey {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// Values by code name. A key this version does not know is kept, so a file from a newer app loses nothing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ParamSet(BTreeMap<ParamKey, Prop>);

impl ParamSet {
    pub fn get(&self, key: &str) -> Option<&Prop> {
        self.0.get(key)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Prop> {
        self.0.get_mut(key)
    }
    pub fn insert(&mut self, key: &str, prop: Prop) {
        self.0.insert(ParamKey::new(key), prop);
    }
    pub fn remove(&mut self, key: &str) -> Option<Prop> {
        self.0.remove(key)
    }
    /// Leaves out every value whose key is not wanted.
    pub fn keep(&mut self, wanted: impl Fn(&str) -> bool) {
        self.0.retain(|key, _| wanted(key.as_str()));
    }
    /// The default for every value that is not there.
    pub fn add_missing<'a>(&mut self, specs: impl Iterator<Item = &'a ParamSpec>, sizes: Sizes) {
        for spec in specs.filter(|s| self.get(&s.key).is_none()).collect::<Vec<_>>() {
            self.insert(&spec.key, Prop::fixed(spec.default_value(sizes)));
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = (&ParamKey, &Prop)> {
        self.0.iter()
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&ParamKey, &mut Prop)> {
        self.0.iter_mut()
    }
}

/// The lists of parts there are. A new family needs a line here and a table in `schema`; then adding, removing, copying,
/// keys, drivers and undo work for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    /// On a layer: changes its picture, first in the list is worked out first.
    Effect,
    /// On a vector layer, on a trace or in a mask.
    Shape,
    /// On a text layer: moves its letters.
    Animator,
    /// In a graph.
    Node,
}

impl Family {
    pub const ALL: [Self; 4] = [Self::Effect, Self::Shape, Self::Animator, Self::Node];

    /// May it be on this kind of thing? `layer` = the kind, when the holder is a layer.
    pub fn belongs(self, holder: Thing, layer: Option<&LayerKind>) -> bool {
        match self {
            Self::Effect => matches!(holder, Thing::Layer(_)),
            Self::Shape => {
                matches!(holder, Thing::Mask(_)) || matches!(layer, Some(LayerKind::Vector | LayerKind::Trace))
            }
            Self::Animator => layer == Some(&LayerKind::Text),
            Self::Node => matches!(holder, Thing::Graph(_)),
        }
    }

    /// The code name. With the kind it makes the name of the command and the label: `effect.gaussian_blur`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Effect => "effect",
            Self::Shape => "shape",
            Self::Animator => "animator",
            Self::Node => "node",
        }
    }
}

/// One part of a layer, a mask or a graph: an effect, a shape, a node. It has a kind from the schema and values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: ItemId,
    /// The key in its family's table.
    pub kind: ParamKey,
    /// `None` = called what its kind is called.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    pub enabled: bool,
    pub params: ParamSet,
}

impl Item {
    /// The folders among its values: that of an Output folder, and those a group asks its user for.
    pub(crate) fn folders<'a>(&'a self, keys: &'a BTreeSet<ParamKey>) -> impl Iterator<Item = (&'a ParamKey, &'a str)> {
        self.params.iter().filter(|(key, _)| keys.contains(*key)).filter_map(|(key, prop)| match &prop.base {
            Value::Text(folder) if !folder.is_empty() => Some((key, &**folder)),
            _ => None,
        })
    }
}

/// Where the films of an Output folder go, when he has chosen that.
pub(crate) const FILM_FOLDER: &str = "file_folder";

/// The lists of one layer, mask or graph.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Items(BTreeMap<Family, Vec<Item>>);

impl Items {
    pub fn of(&self, family: Family) -> &[Item] {
        self.0.get(&family).map_or(&[], |list| list)
    }

    /// For adding and sorting. Give new parts their id with `Edit::new_id`.
    pub fn of_mut(&mut self, family: Family) -> &mut Vec<Item> {
        self.0.entry(family).or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.0.values().all(Vec::is_empty)
    }

    pub fn all(&self) -> impl Iterator<Item = (Family, &Item)> {
        self.0.iter().flat_map(|(family, list)| list.iter().map(|i| (*family, i)))
    }

    pub fn all_mut(&mut self) -> impl Iterator<Item = (Family, &mut Item)> {
        self.0.iter_mut().flat_map(|(family, list)| list.iter_mut().map(|i| (*family, i)))
    }

    pub fn get(&self, id: ItemId) -> Option<(Family, &Item)> {
        self.all().find(|(_, i)| i.id == id)
    }

    pub fn get_mut(&mut self, id: ItemId) -> Option<&mut Item> {
        self.all_mut().map(|(_, i)| i).find(|i| i.id == id)
    }

    pub(crate) fn remove(&mut self, id: ItemId) -> Option<Item> {
        let list = self.0.values_mut().find(|l| l.iter().any(|i| i.id == id))?;
        let at = list.iter().position(|i| i.id == id)?;
        let gone = list.remove(at);
        self.0.retain(|_, list| !list.is_empty());
        Some(gone)
    }
}

impl Item {
    pub fn spec(&self, family: Family) -> Option<&'static ItemSpec> {
        schema::item(family, self.kind.as_str())
    }
}
