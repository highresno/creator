use crate::schema::{self, ParamSpec, Sizes};
use crate::{
    Address, AnyId, CompId, GraphId, Home, Item, ItemId, Items, Layer, LayerId, LayerKind, MaskId, MediaId, Name,
    ParamKey, ParamSet, Prop, Span, Thing, TrackId, Value,
};
use app_time::{Fps, Frame};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Everything that is saved. Cheap to copy: the parts are shared until one of them changes, so undo, the engine and a
/// running export each keep their own whole project without waiting for each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// The next free id. Only goes up, also through undo.
    pub(crate) next_id: u64,
    #[serde(default)]
    pub(crate) comps: BTreeMap<CompId, Arc<Comp>>,
    #[serde(default)]
    pub(crate) media: BTreeMap<MediaId, Arc<MediaItem>>,
    #[serde(default)]
    pub(crate) graphs: BTreeMap<GraphId, Arc<Graph>>,
    /// Where each id is kept. Worked out by `check`, kept up to date by `Edit`, never saved.
    #[serde(skip)]
    pub(crate) homes: Arc<Homes>,
}

pub(crate) type Homes = HashMap<u64, Home>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comp {
    pub id: CompId,
    pub name: Name,
    pub size: [u32; 2],
    pub fps: Fps,
    /// The part that is played and exported.
    pub range: Span,
    /// From the bottom up.
    pub tracks: Vec<Track>,
    pub(crate) layers: BTreeMap<LayerId, Arc<Layer>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) masks: BTreeMap<MaskId, Arc<Mask>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: TrackId,
    /// `None` = named by its place: T1, T2 ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub muted: bool,
    /// Code name of one of the label colours, none = no colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Arc<str>>,
}

/// A shape in the comp's own space that cuts or limits things. It is shared: effects point at it with a
/// `Value::Ref`, and feather, invert and the like belong to who uses it, not to the mask.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    pub id: MaskId,
    pub name: Name,
    /// Moves with this layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<LayerId>,
    #[serde(default)]
    pub params: ParamSet,
    /// Its shapes, from the bottom up.
    #[serde(default)]
    pub items: Items,
}

/// Nodes that work a picture or a value out. Shared by everything that points at it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    pub id: GraphId,
    pub name: Name,
    /// The rate its own keys count in: it can be used in comps with different rates.
    pub fps: Fps,
    /// The nodes.
    #[serde(default)]
    pub items: Items,
    /// Where each node lies on the canvas.
    #[serde(default)]
    pub places: BTreeMap<ItemId, [f64; 2]>,
    #[serde(default)]
    pub links: Vec<Link>,
}

/// A line between two nodes. An input has at most one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub from: Socket,
    pub to: Socket,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Socket {
    pub node: ItemId,
    pub key: ParamKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
    Audio,
}

/// What a file turned out to be. Found out before the file goes into the project, never filled in after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaFacts {
    pub kind: MediaKind,
    /// 0 for sound.
    pub size: [u32; 2],
    /// `None` for pictures and sound.
    pub fps: Option<Fps>,
    pub seconds: f64,
    pub has_sound: bool,
}

/// A file he works with. The file itself is never changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaItem {
    pub id: MediaId,
    pub name: Name,
    pub path: String,
    pub facts: MediaFacts,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            next_id: 1,
            comps: BTreeMap::new(),
            media: BTreeMap::new(),
            graphs: BTreeMap::new(),
            homes: Arc::default(),
        }
    }
}

impl Project {
    pub fn comps(&self) -> impl Iterator<Item = &Arc<Comp>> {
        self.comps.values()
    }

    pub fn comp(&self, id: CompId) -> Option<&Arc<Comp>> {
        self.comps.get(&id)
    }

    pub fn media(&self) -> impl Iterator<Item = &Arc<MediaItem>> {
        self.media.values()
    }

    pub fn media_item(&self, id: MediaId) -> Option<&Arc<MediaItem>> {
        self.media.get(&id)
    }

    pub fn graphs(&self) -> impl Iterator<Item = &Arc<Graph>> {
        self.graphs.values()
    }

    pub fn graph(&self, id: GraphId) -> Option<&Arc<Graph>> {
        self.graphs.get(&id)
    }

    pub fn layer(&self, id: LayerId) -> Option<&Arc<Layer>> {
        self.comp_of(Thing::Layer(id))?.layers.get(&id)
    }

    pub fn mask(&self, id: MaskId) -> Option<&Arc<Mask>> {
        self.comp_of(Thing::Mask(id))?.masks.get(&id)
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items(self.holder(id)?)?.get(id).map(|(_, item)| item)
    }

    /// The layer, mask or graph whose list a part is in.
    pub fn holder(&self, id: ItemId) -> Option<Thing> {
        match self.homes.get(&id.number())? {
            Home::Holder(thing) => Some(*thing),
            Home::Project | Home::Comp(_) => None,
        }
    }

    /// The parts of a layer, mask or graph.
    pub fn items(&self, holder: Thing) -> Option<&Items> {
        match holder {
            Thing::Layer(id) => self.layer(id).map(|l| &l.items),
            Thing::Mask(id) => self.mask(id).map(|m| &m.items),
            Thing::Graph(id) => self.graph(id).map(|g| &g.items),
            Thing::Comp(_) | Thing::Track(_) | Thing::Item(_) | Thing::Media(_) => None,
        }
    }

    /// The comp a thing is in. `None` for what belongs to the whole project, such as graphs and their nodes.
    pub fn comp_of(&self, thing: Thing) -> Option<&Arc<Comp>> {
        let number = match thing {
            Thing::Comp(id) => return self.comp(id),
            Thing::Item(id) => return self.comp_of(self.holder(id)?),
            Thing::Track(id) => id.number(),
            Thing::Layer(id) => id.number(),
            Thing::Mask(id) => id.number(),
            Thing::Graph(_) | Thing::Media(_) => return None,
        };
        match self.homes.get(&number)? {
            Home::Comp(id) => self.comp(*id),
            Home::Project | Home::Holder(_) => None,
        }
    }

    /// The frame rate the keys of a thing count in.
    pub fn fps_of(&self, thing: Thing) -> Option<Fps> {
        match thing {
            Thing::Graph(id) => self.graph(id).map(|g| g.fps),
            Thing::Item(id) => self.fps_of(self.holder(id)?),
            _ => self.comp_of(thing).map(|c| c.fps),
        }
    }

    pub fn params(&self, owner: Thing) -> Option<&ParamSet> {
        match owner {
            Thing::Layer(id) => self.layer(id).map(|l| &l.params),
            Thing::Mask(id) => self.mask(id).map(|m| &m.params),
            Thing::Item(id) => self.item(id).map(|i| &i.params),
            Thing::Comp(_) | Thing::Track(_) | Thing::Graph(_) | Thing::Media(_) => None,
        }
    }

    pub fn prop(&self, address: &Address) -> Option<&Prop> {
        self.params(address.owner)?.get(address.param.as_str())
    }

    /// The description of a value. The ONE place to ask: some descriptions are made while the app runs.
    pub fn spec(&self, address: &Address) -> Option<Cow<'static, ParamSpec>> {
        let key = address.param.as_str();
        let fixed = match address.owner {
            Thing::Layer(id) => self.layer(id)?.spec(key),
            Thing::Item(id) => {
                let (family, item) = self.items(self.holder(id)?)?.get(id)?;
                schema::item_params(family, item.spec(family)?).find(|s| s.key == key)
            }
            _ => None,
        };
        fixed.map(Cow::Borrowed)
    }

    /// The value on a frame of the comp or graph it is in, without expressions. For showing and drawing ask an `Eval`,
    /// which has them.
    pub fn value(&self, address: &Address, frame: Frame) -> Option<Value> {
        crate::Eval::new(self).on_frame(address, frame)
    }

    /// The size of the layer's own picture, before scale.
    pub fn layer_size(&self, comp: &Comp, layer: &Layer) -> [f64; 2] {
        let whole = |[w, h]: [u32; 2]| [f64::from(w), f64::from(h)];
        match &layer.kind {
            LayerKind::Solid => match layer.params.get("solid_size").map(|p| &p.base) {
                Some(Value::Pair(size)) => *size,
                _ => whole(comp.size),
            },
            LayerKind::Empty => [100.0, 100.0],
            LayerKind::Adjustment => whole(comp.size),
            LayerKind::Image { media } | LayerKind::Video { media } | LayerKind::Audio { media } => {
                self.media_item(*media).map_or([0.0; 2], |m| whole(m.facts.size))
            }
            LayerKind::Comp { comp } => self.comp(*comp).map_or([0.0; 2], |c| whole(c.size)),
        }
    }

    pub fn sizes(&self, comp: &Comp, layer: &Layer) -> Sizes {
        Sizes { comp: comp.size.map(f64::from), layer: self.layer_size(comp, layer) }
    }

    /// Where everything is, for a project fresh from a file. `check` finds the same, and faults too.
    pub(crate) fn work_out_homes(&self) -> Homes {
        let mut homes = Homes::new();
        for comp in self.comps.values() {
            let home = Home::Comp(comp.id);
            homes.extend(comp.tracks.iter().map(|t| (t.id.number(), home)));
            homes.extend(comp.layers.keys().map(|l| (l.number(), home)));
            homes.extend(comp.masks.keys().map(|m| (m.number(), home)));
        }
        for holder in self.holders() {
            let items = match holder {
                Thing::Layer(id) => self.comps.values().find_map(|c| c.layer(id)).map(|l| &l.items),
                Thing::Mask(id) => self.comps.values().find_map(|c| c.masks.get(&id)).map(|m| &m.items),
                Thing::Graph(id) => self.graph(id).map(|g| &g.items),
                _ => None,
            };
            homes.extend(items.into_iter().flat_map(|i| i.all()).map(|(_, i)| (i.id.number(), Home::Holder(holder))));
        }
        homes
    }

    /// Same content, whatever ids have been used up on the way.
    pub fn same_content(&self, other: &Self) -> bool {
        self.comps == other.comps && self.media == other.media && self.graphs == other.graphs
    }
}

impl Comp {
    pub fn layers(&self) -> impl Iterator<Item = &Arc<Layer>> {
        self.layers.values()
    }

    pub fn layer(&self, id: LayerId) -> Option<&Arc<Layer>> {
        self.layers.get(&id)
    }

    pub fn masks(&self) -> impl Iterator<Item = &Arc<Mask>> {
        self.masks.values()
    }

    /// Bottom to top: by track, then by time, then by age.
    pub fn draw_order(&self) -> Vec<&Arc<Layer>> {
        let place = |layer: &Layer| self.tracks.iter().position(|t| t.id == layer.track);
        let mut layers: Vec<_> = self.layers.values().collect();
        layers.sort_by_key(|l| (place(l), l.span.start, l.id));
        layers
    }

    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    /// A layer on a locked track is never changed.
    pub fn is_locked(&self, layer: &Layer) -> bool {
        self.track(layer.track).is_some_and(|t| t.locked)
    }

    /// Is there room on the track for this time? `ignore` = the layer being moved.
    pub fn is_free(&self, track: TrackId, span: Span, ignore: Option<LayerId>) -> bool {
        self.layers.values().all(|l| l.track != track || Some(l.id) == ignore || !l.span.overlaps(span))
    }
}
