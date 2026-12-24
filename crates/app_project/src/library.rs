//! What the Media panel keeps in the project: bins, smart bins, and how files and comps lie in them.

use crate::{BinId, Name, SmartBinId};
use app_time::Fps;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Files and comps lie in the same list, so both have this.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bin: Option<BinId>,
    /// Code name of one of the label colours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Arc<str>>,
    #[serde(default, skip_serializing_if = "is_no")]
    pub favorite: bool,
    /// Seconds since 1970. 0 = not known.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub added: u64,
}

impl Filing {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

fn is_no(yes: &bool) -> bool {
    !yes
}

fn is_yes(yes: &bool) -> bool {
    *yes
}

fn yes() -> bool {
    true
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A bin of files and comps. Bins can lie in each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bin {
    pub id: BinId,
    pub name: Name,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<BinId>,
}

/// A saved search: it holds whatever fits its rule now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmartBin {
    pub id: SmartBinId,
    pub name: Name,
    pub rule: Rule,
}

/// What stands in the search field: the ONE rule, for searching and for smart bins. Every word must be found.
/// Filters about the same thing = one of them must fit, about different things = all must.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<Filter>,
}

impl Rule {
    pub fn is_empty(&self) -> bool {
        self.words.trim().is_empty() && self.filters.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    Kind(EntryKind),
    Resolution(Resolution),
    Upright,
    Rate(Fps),
    /// In seconds.
    LongerThan(f64),
    ShorterThan(f64),
    Used(bool),
    Favorite,
    /// Its file is not there.
    Missing,
    Alpha,
    /// Put into the project in the last so many days.
    AddedWithin(u32),
    Label(Arc<str>),
    Bin(BinId),
    NoBin,
}

impl Filter {
    /// What it is about. Filters about the same thing add to each other, others narrow it down. Its words are in
    /// `app_labels` under `filter.`; one without words says it all by itself.
    pub fn field(&self) -> &'static str {
        match self {
            Self::Kind(_) => "kind",
            Self::Resolution(_) => "resolution",
            Self::Upright => "upright",
            Self::Rate(_) => "rate",
            Self::LongerThan(_) => "longer",
            Self::ShorterThan(_) => "shorter",
            Self::Used(_) => "used",
            Self::Favorite => "favorite",
            Self::Missing => "missing",
            Self::Alpha => "alpha",
            Self::AddedWithin(_) => "added",
            Self::Label(_) => "label",
            Self::Bin(_) | Self::NoBin => "bin",
        }
    }
}

/// Code names of the label colours, for media, clips, tracks and markers, as they stand in the menus.
pub const LABEL_COLORS: [&str; 8] = ["red", "orange", "yellow", "green", "cyan", "blue", "violet", "pink"];

/// What lies in the Media panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Video,
    Image,
    Audio,
    Comp,
}

impl EntryKind {
    pub const ALL: [Self; 4] = [Self::Video, Self::Image, Self::Audio, Self::Comp];

    /// The same words as the layers have.
    pub fn code(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Comp => "comp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    Hd,
    Uhd,
    /// 5000 pixels wide and more.
    SixK,
}

/// How the colours of a file are read. Ask [`crate::MediaItem::color`] which profile that gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorChoice {
    /// Chosen by him: it wins over what the file says. Code names from `app_color`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picked: Option<Arc<str>>,
    /// What the file says about itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_file: Option<Arc<str>>,
    /// Light above white bends off softly. Means something for log and HDR only.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub soft_highlights: bool,
}

impl Default for ColorChoice {
    fn default() -> Self {
        Self { picked: None, from_file: None, soft_highlights: true }
    }
}

impl ColorChoice {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// More about a file, for the list and for search.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileAbout {
    /// The format's own short name: `prores`, `h264`, `png`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub format: String,
    #[serde(default, skip_serializing_if = "is_no")]
    pub alpha: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<SoundAbout>,
}

impl FileAbout {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundAbout {
    /// Sample moments per second.
    pub rate: u32,
    pub channels: u16,
}

/// What of a 3D file is shown. The names are his own, as they stand in that file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneSource {
    pub scene: String,
    /// `None` = the camera the scene itself uses, also when it changes on the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    #[serde(default, skip_serializing_if = "ScenePass::is_picture")]
    pub pass: ScenePass,
    /// The number the first picture has in the scene. The media itself counts from 0.
    #[serde(default)]
    pub first: i64,
}

/// What is shown of a scene. All but the picture itself are parts to build looks from; numbers are as they come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenePass {
    #[default]
    Picture,
    /// How far away, in the units of the scene.
    Depth,
    /// 0 near to 1 far, as the scene has set it.
    Mist,
    /// Which way a surface faces.
    Normal,
    SurfaceColor,
    Glow,
    Occlusion,
    Background,
}

impl ScenePass {
    pub const ALL: [Self; 8] = [
        Self::Picture,
        Self::Depth,
        Self::Mist,
        Self::Normal,
        Self::SurfaceColor,
        Self::Glow,
        Self::Occlusion,
        Self::Background,
    ];

    /// The words are in `app_labels` under `scene_pass.`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Depth => "depth",
            Self::Mist => "mist",
            Self::Normal => "normal",
            Self::SurfaceColor => "surface_color",
            Self::Glow => "glow",
            Self::Occlusion => "occlusion",
            Self::Background => "background",
        }
    }

    fn is_picture(&self) -> bool {
        *self == Self::Picture
    }
}

/// All that is found out about a file before it goes into the project.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMedia {
    pub path: String,
    pub facts: crate::MediaFacts,
    pub about: FileAbout,
    /// The profile the file says it has.
    pub color_profile: Option<Arc<str>>,
}
