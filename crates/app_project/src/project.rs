use crate::schema::Sizes;
use crate::{Address, CompId, Effect, Layer, LayerId, LayerKind, MediaId, Name, Owner, Prop, Span, TrackId, Value};
use app_time::{Fps, Frame};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Everything that is saved. Cheap to copy: the parts are shared until one of them changes, so undo, the engine and a
/// running export each keep their own whole project without waiting for each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// The next free id. Only goes up, also through undo.
    pub(crate) next_id: u64,
    #[serde(default)]
    pub(crate) comps: BTreeMap<CompId, Arc<Comp>>,
    #[serde(default)]
    pub(crate) media: BTreeMap<MediaId, Arc<MediaItem>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comp {
    pub id: CompId,
    pub name: Name,
    pub size: [u32; 2],
    pub fps: Fps,
    /// The part that is played and exported.
    pub range: Span,
    /// From the bottom up.
    pub tracks: Vec<Track>,
    pub layers: BTreeMap<LayerId, Arc<Layer>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    /// Empty = named by its place: T1, T2 ...
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub muted: bool,
    /// Code name of one of the label colours, none = no colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Arc<str>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
    Audio,
}

/// A file he works with. The file itself is never changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: MediaId,
    pub kind: MediaKind,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub size: [u32; 2],
    #[serde(default)]
    pub seconds: f64,
}

impl Default for Project {
    fn default() -> Self {
        Self { next_id: 1, comps: BTreeMap::new(), media: BTreeMap::new() }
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

    pub fn layer(&self, owner: Owner) -> Option<&Arc<Layer>> {
        self.comp(owner.comp())?.layers.get(&owner.layer())
    }

    pub fn effect(&self, owner: Owner) -> Option<&Effect> {
        match owner {
            Owner::Layer { .. } => None,
            Owner::Effect { effect, .. } => self.layer(owner)?.effect(effect),
        }
    }

    pub fn prop(&self, address: &Address) -> Option<&Prop> {
        let params = match address.owner {
            Owner::Layer { .. } => &self.layer(address.owner)?.params,
            Owner::Effect { .. } => &self.effect(address.owner)?.params,
        };
        params.get(address.param.as_str())
    }

    /// The description of the value at this address.
    pub fn spec(&self, address: &Address) -> Option<&'static crate::schema::ParamSpec> {
        match address.owner {
            Owner::Layer { .. } => self.layer(address.owner)?.spec(address.param.as_str()),
            Owner::Effect { .. } => self.effect(address.owner)?.spec(address.param.as_str()),
        }
    }

    /// The value at a frame: base, then keys, then drivers. The ONE way to ask for it, for fields, engine and export.
    pub fn value(&self, address: &Address, frame: Frame) -> Option<Value> {
        self.value_through(address, frame, 0)
    }

    fn value_through(&self, address: &Address, frame: Frame, depth: u8) -> Option<Value> {
        let prop = self.prop(address)?;
        let own = prop.keyed_value(frame);
        if depth > 64 {
            return Some(own); // a chain this long is refused by `check`; never hang on a damaged file
        }
        Some(prop.drivers.iter().fold(own, |value, driver| {
            let Some(source) = self.value_through(&driver.source, frame, depth + 1) else { return value };
            let Some(to) = driver.component else { return if source.same_kind(&value) { source } else { value } };
            let from = usize::from(driver.source_component.unwrap_or(0));
            let Some(number) = source.numbers().get(from).copied() else { return value };
            value.map(|i, n| if i == usize::from(to) { number } else { n })
        }))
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
                self.media_item(*media).map_or([0.0; 2], |m| whole(m.size))
            }
            LayerKind::Comp { comp } => self.comp(*comp).map_or([0.0; 2], |c| whole(c.size)),
        }
    }

    pub fn sizes(&self, comp: &Comp, layer: &Layer) -> Sizes {
        Sizes { comp: comp.size.map(f64::from), layer: self.layer_size(comp, layer) }
    }

    /// Same content, whatever ids have been used up on the way.
    pub fn same_content(&self, other: &Self) -> bool {
        self.comps == other.comps && self.media == other.media
    }
}

impl Comp {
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
