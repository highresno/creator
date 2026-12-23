use crate::schema::{self, ParamSpec, Sizes};
use crate::{CompId, EffectId, LayerId, MediaId, Name, Prop, TrackId, Value};
use app_time::Frame;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The code name of a parameter.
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
    /// The default for every value that is not there.
    pub fn add_missing(&mut self, specs: impl Iterator<Item = &'static ParamSpec>, sizes: Sizes) {
        for spec in specs.filter(|s| self.get(s.key).is_none()).collect::<Vec<_>>() {
            self.insert(spec.key, Prop::fixed(spec.default_value(sizes)));
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = (&ParamKey, &Prop)> {
        self.0.iter()
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&ParamKey, &mut Prop)> {
        self.0.iter_mut()
    }
}

/// When a layer is there: frames of its comp, `end` is the first frame without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: Frame,
    pub end: Frame,
}

impl Span {
    pub fn contains(self, frame: Frame) -> bool {
        self.start <= frame && frame < self.end
    }
    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum LayerKind {
    Solid,
    Empty,
    Adjustment,
    Image { media: MediaId },
    Video { media: MediaId },
    Audio { media: MediaId },
    Comp { comp: CompId },
}

impl LayerKind {
    /// The code name of the kind, for names, icons and search.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Empty => "empty",
            Self::Adjustment => "adjustment",
            Self::Image { .. } => "image",
            Self::Video { .. } => "video",
            Self::Audio { .. } => "audio",
            Self::Comp { .. } => "comp",
        }
    }

    /// The file it shows, if it shows one.
    pub fn media(&self) -> Option<MediaId> {
        match self {
            Self::Image { media } | Self::Video { media } | Self::Audio { media } => Some(*media),
            Self::Solid | Self::Empty | Self::Adjustment | Self::Comp { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: EffectId,
    /// Which effect: the key in `schema::EFFECTS`.
    pub kind: ParamKey,
    /// Magnus's own name for it, if he gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub enabled: bool,
    pub params: ParamSet,
}

impl Effect {
    pub fn spec(&self, key: &str) -> Option<&'static ParamSpec> {
        schema::effect_params(schema::effect(self.kind.as_str())?).find(|s| s.key == key)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub kind: LayerKind,
    pub name: Name,
    pub track: TrackId,
    pub span: Span,
    /// Where in the source `span.start` is, in seconds. Seconds, because the source has its own frame rate.
    #[serde(default)]
    pub source_start: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<LayerId>,
    /// Out of the result: no picture and no sound.
    #[serde(default)]
    pub muted: bool,
    /// Only the sound is off.
    #[serde(default)]
    pub sound_off: bool,
    pub params: ParamSet,
    /// First in the list is worked out first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
}

impl Layer {
    pub fn spec(&self, key: &str) -> Option<&'static ParamSpec> {
        schema::layer_params(&self.kind).find(|s| s.key == key)
    }

    pub fn effect(&self, id: EffectId) -> Option<&Effect> {
        self.effects.iter().find(|e| e.id == id)
    }

    /// Every set of values on the layer: its own and those of its effects.
    pub fn param_sets(&self) -> impl Iterator<Item = &ParamSet> {
        std::iter::once(&self.params).chain(self.effects.iter().map(|e| &e.params))
    }

    pub fn param_sets_mut(&mut self) -> impl Iterator<Item = &mut ParamSet> {
        std::iter::once(&mut self.params).chain(self.effects.iter_mut().map(|e| &mut e.params))
    }

    /// The value from base and keys, without drivers, expressions or an open drag.
    pub fn keyed_value(&self, key: &str, frame: Frame) -> Option<Value> {
        self.params.get(key).map(|p| p.keyed_value(frame))
    }
}
