use crate::{
    AnyId, BinId, CompId, GraphId, GroupId, ItemId, LayerId, MarkerId, MaskId, MediaId, ParamKey, SmartBinId, TrackId,
};
use serde::{Deserialize, Serialize};

/// Anything that can be pointed at, by its id. The ONE type for "which one": the owner of a value, the source of a
/// driver, the mask of an effect, what an expression names, what a command is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Thing {
    Comp(CompId),
    Track(TrackId),
    Layer(LayerId),
    /// An effect, a shape, a node ... (`Family`).
    Item(ItemId),
    Mask(MaskId),
    Graph(GraphId),
    Media(MediaId),
    Marker(MarkerId),
    /// A saved choice of layers.
    Group(GroupId),
    Bin(BinId),
    SmartBin(SmartBinId),
}

/// The kinds of `Thing`, for a value that may only point at one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThingKind {
    Comp,
    Track,
    Layer,
    /// A `Thing::Layer` that follows something in a film, see `LayerKind::Trace`.
    Trace,
    Item,
    Mask,
    /// A `Thing::Mask` that is painted in, see `Mask::paints`.
    Painting,
    Graph,
    Media,
    Marker,
    Group,
    Bin,
    SmartBin,
}

impl Thing {
    pub fn number(self) -> u64 {
        match self {
            Self::Comp(id) => id.number(),
            Self::Track(id) => id.number(),
            Self::Layer(id) => id.number(),
            Self::Item(id) => id.number(),
            Self::Mask(id) => id.number(),
            Self::Graph(id) => id.number(),
            Self::Media(id) => id.number(),
            Self::Marker(id) => id.number(),
            Self::Group(id) => id.number(),
            Self::Bin(id) => id.number(),
            Self::SmartBin(id) => id.number(),
        }
    }

    /// The same kind of thing with another number, for what is brought from another project.
    pub(crate) fn with_number(self, number: u64) -> Self {
        match self {
            Self::Comp(_) => Self::Comp(AnyId::from_number(number)),
            Self::Track(_) => Self::Track(AnyId::from_number(number)),
            Self::Layer(_) => Self::Layer(AnyId::from_number(number)),
            Self::Item(_) => Self::Item(AnyId::from_number(number)),
            Self::Mask(_) => Self::Mask(AnyId::from_number(number)),
            Self::Graph(_) => Self::Graph(AnyId::from_number(number)),
            Self::Media(_) => Self::Media(AnyId::from_number(number)),
            Self::Marker(_) => Self::Marker(AnyId::from_number(number)),
            Self::Group(_) => Self::Group(AnyId::from_number(number)),
            Self::Bin(_) => Self::Bin(AnyId::from_number(number)),
            Self::SmartBin(_) => Self::SmartBin(AnyId::from_number(number)),
        }
    }

    pub fn kind(self) -> ThingKind {
        match self {
            Self::Comp(_) => ThingKind::Comp,
            Self::Track(_) => ThingKind::Track,
            Self::Layer(_) => ThingKind::Layer,
            Self::Item(_) => ThingKind::Item,
            Self::Mask(_) => ThingKind::Mask,
            Self::Graph(_) => ThingKind::Graph,
            Self::Media(_) => ThingKind::Media,
            Self::Marker(_) => ThingKind::Marker,
            Self::Group(_) => ThingKind::Group,
            Self::Bin(_) => ThingKind::Bin,
            Self::SmartBin(_) => ThingKind::SmartBin,
        }
    }
}

/// Where a thing is kept. Worked out from the project, never saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// Comps, media, bins and graphs belong to the project itself.
    Project,
    /// Tracks, layers, masks, groups of layers and the comp's own markers.
    Comp(CompId),
    /// Items: the layer, mask or graph whose list they are in. Markers on a layer: that layer.
    Holder(Thing),
}

/// Where a value is: the ONE way to point at a value, for fields, keys, drivers, expressions and undo. It does not say
/// which comp, so it stays true when a layer moves to another one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub owner: Thing,
    pub param: ParamKey,
}

impl Address {
    pub fn new(owner: Thing, param: &str) -> Self {
        Self { owner, param: ParamKey::new(param) }
    }

    pub fn layer(layer: LayerId, param: &str) -> Self {
        Self::new(Thing::Layer(layer), param)
    }
}
