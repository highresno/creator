use crate::content::{Font, FontAxis};
use crate::graph::AssetLink;
use crate::schema::{self, AXIS, LENS_FLARE, ParamSpec, REFLECTION, ReflectionKey, Sizes, axis_spec};
use crate::{
    Address, AnyId, Bin, BinId, ColorChoice, CompId, CompInput, FileAbout, Filing, Graph, GraphId, GroupId, Home, Item,
    ItemId, Items, Layer, LayerGroup, LayerId, LayerKind, Marker, MarkerId, Mask, MaskId, MediaId, Name, ParamSet,
    Prop, RulerGuide, SceneSource, SmartBin, SmartBinId, Span, Thing, TrackId, Value,
};
use app_time::{Fps, Frame};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

mod moved;

pub(crate) use moved::MovedMedia;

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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) bins: BTreeMap<BinId, Arc<Bin>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) smart_bins: BTreeMap<SmartBinId, Arc<SmartBin>>,
    /// Folders on his disks that belong to this project, in the order he pinned them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) pinned_folders: Vec<Arc<str>>,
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
    /// The link button between the two: one side grows as much as the other.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub size_linked: bool,
    pub fps: Fps,
    /// The part that is played and exported.
    pub range: Span,
    /// From the bottom up.
    pub tracks: Vec<Track>,
    pub(crate) layers: BTreeMap<LayerId, Arc<Layer>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) masks: BTreeMap<MaskId, Arc<Mask>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// In the order they are listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<LayerGroup>,
    #[serde(default, skip_serializing_if = "Filing::is_plain")]
    pub filing: Filing,
    /// How its light is shown.
    #[serde(default, skip_serializing_if = "ColorView::is_standard")]
    pub color_view: ColorView,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ruler_guides: Vec<RulerGuide>,
    /// Values in it that are set by who shows it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<CompInput>,
    /// What it is in his library, when it is kept there or comes from there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<AssetLink>,
}

/// How the light of a comp becomes the colours of a screen. It counts for the comp that is open or exported, not for one
/// inside another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorView {
    /// Colours are exactly as they were picked.
    #[default]
    Standard,
    /// Bright light goes softly towards white, as in Blender.
    Agx,
    /// All the light of an HDR film, dimmed so that it fits on an ordinary screen.
    HdrPq,
    HdrHlg,
}

impl ColorView {
    pub const ALL: [Self; 4] = [Self::Standard, Self::Agx, Self::HdrPq, Self::HdrHlg];

    /// The words are in `app_labels` under `color_view.`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Agx => "agx",
            Self::HdrPq => "hdr_pq",
            Self::HdrHlg => "hdr_hlg",
        }
    }

    /// Light above white is shown as it is, so it is not softened in the films either.
    pub fn is_hdr(self) -> bool {
        matches!(self, Self::HdrPq | Self::HdrHlg)
    }

    fn is_standard(&self) -> bool {
        *self == Self::Standard
    }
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
    /// As on a layer.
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
    #[serde(default, skip_serializing_if = "FileAbout::is_plain")]
    pub about: FileAbout,
    #[serde(default, skip_serializing_if = "ColorChoice::is_plain")]
    pub color: ColorChoice,
    #[serde(default, skip_serializing_if = "Filing::is_plain")]
    pub filing: Filing,
    /// It is a 3D scene, and its pictures have to be made: `path` is the file the scene is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<SceneSource>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            next_id: 1,
            comps: BTreeMap::new(),
            media: BTreeMap::new(),
            graphs: BTreeMap::new(),
            bins: BTreeMap::new(),
            smart_bins: BTreeMap::new(),
            pinned_folders: Vec::new(),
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

    /// Folders he has pinned in this project.
    pub fn pinned_folders(&self) -> &[Arc<str>] {
        &self.pinned_folders
    }

    pub fn media_item(&self, id: MediaId) -> Option<&Arc<MediaItem>> {
        self.media.get(&id)
    }

    /// In the order they were made.
    pub fn bins(&self) -> impl Iterator<Item = &Arc<Bin>> {
        self.bins.values()
    }

    pub fn bin(&self, id: BinId) -> Option<&Arc<Bin>> {
        self.bins.get(&id)
    }

    pub fn smart_bins(&self) -> impl Iterator<Item = &Arc<SmartBin>> {
        self.smart_bins.values()
    }

    pub fn smart_bin(&self, id: SmartBinId) -> Option<&Arc<SmartBin>> {
        self.smart_bins.get(&id)
    }

    /// The bin itself and every bin it lies in, from the outside in.
    pub fn bin_path(&self, id: BinId) -> Vec<&Arc<Bin>> {
        let mut path: Vec<&Arc<Bin>> = Vec::new();
        let mut next = self.bin(id);
        while let Some(bin) = next.filter(|b| !path.iter().any(|p| p.id == b.id)) {
            path.push(bin);
            next = bin.parent.and_then(|p| self.bin(p));
        }
        path.reverse();
        path
    }

    /// Does this bin lie in the other, or is it the same?
    pub fn is_in_bin(&self, bin: BinId, outer: BinId) -> bool {
        self.bin_path(bin).iter().any(|b| b.id == outer)
    }

    /// How a file or comp lies in the Media panel. `None` for everything else.
    pub fn filing(&self, thing: Thing) -> Option<&Filing> {
        match thing {
            Thing::Media(id) => self.media_item(id).map(|m| &m.filing),
            Thing::Comp(id) => self.comp(id).map(|c| &c.filing),
            _ => None,
        }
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

    /// Is this a value inside a graph?
    pub fn is_on_a_node(&self, at: &Address) -> bool {
        matches!(at.owner, Thing::Item(id) if matches!(self.holder(id), Some(Thing::Graph(_))))
    }

    /// The marker, and the layer it is on. `None` there = it is on the comp itself.
    pub fn marker(&self, id: MarkerId) -> Option<(&Marker, Option<&Arc<Layer>>)> {
        match self.homes.get(&id.number())? {
            Home::Comp(comp) => self.comp(*comp)?.markers.iter().find(|m| m.id == id).map(|m| (m, None)),
            Home::Holder(Thing::Layer(layer)) => {
                let layer = self.layer(*layer)?;
                layer.markers.iter().find(|m| m.id == id).map(|m| (m, Some(layer)))
            }
            _ => None,
        }
    }

    pub fn group(&self, id: GroupId) -> Option<&LayerGroup> {
        self.comp_of(Thing::Group(id))?.groups.iter().find(|g| g.id == id)
    }

    /// The parts of a layer, mask or graph.
    pub fn items(&self, holder: Thing) -> Option<&Items> {
        match holder {
            Thing::Layer(id) => self.layer(id).map(|l| &l.items),
            Thing::Mask(id) => self.mask(id).map(|m| &m.items),
            Thing::Graph(id) => self.graph(id).map(|g| &g.items),
            _ => None,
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
            Thing::Marker(id) => id.number(),
            Thing::Group(id) => id.number(),
            Thing::Graph(_) | Thing::Media(_) | Thing::Bin(_) | Thing::SmartBin(_) => return None,
        };
        match self.homes.get(&number)? {
            Home::Comp(id) => self.comp(*id),
            Home::Holder(holder) => self.comp_of(*holder),
            Home::Project => None,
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

    /// The name a thing has, if it has one of its own: a track, a part and a marker may have none.
    pub fn name(&self, thing: Thing) -> Option<&Name> {
        match thing {
            Thing::Comp(id) => self.comp(id).map(|c| &c.name),
            Thing::Track(id) => self.comp_of(thing)?.track(id)?.name.as_ref(),
            Thing::Layer(id) => self.layer(id).map(|l| &l.name),
            Thing::Item(id) => self.item(id)?.name.as_ref(),
            Thing::Mask(id) => self.mask(id).map(|m| &m.name),
            Thing::Graph(id) => self.graph(id).map(|g| &g.name),
            Thing::Media(id) => self.media_item(id).map(|m| &m.name),
            Thing::Marker(id) => self.marker(id)?.0.name.as_ref(),
            Thing::Group(id) => self.group(id).map(|g| &g.name),
            Thing::Bin(id) => self.bin(id).map(|b| &b.name),
            Thing::SmartBin(id) => self.smart_bin(id).map(|b| &b.name),
        }
    }

    pub fn params(&self, owner: Thing) -> Option<&ParamSet> {
        match owner {
            Thing::Layer(id) => self.layer(id).map(|l| &l.params),
            Thing::Mask(id) => self.mask(id).map(|m| &m.params),
            Thing::Item(id) => self.item(id).map(|i| &i.params),
            _ => None,
        }
    }

    pub fn prop(&self, address: &Address) -> Option<&Prop> {
        self.params(address.owner)?.get(address.param.as_str())
    }

    /// Whether a value is another than it was when its owner was new.
    pub fn is_changed(&self, address: &Address) -> bool {
        let (Some(prop), Some(new)) = (self.prop(address), self.default_of(address)) else { return false };
        *prop != Prop::fixed(new)
    }

    /// The description of a value. The ONE place to ask: some descriptions are made while the app runs.
    pub fn spec(&self, address: &Address) -> Option<Cow<'static, ParamSpec>> {
        let key = address.param.as_str();
        if let Some(tag) = key.strip_prefix(AXIS) {
            return self.font_of(address.owner)?.axis(tag).map(|a| Cow::Owned(axis_spec(a)));
        }
        if key.starts_with(REFLECTION) {
            let is_flare = matches!(address.owner, Thing::Item(id) if self.item(id)?.kind.as_str() == LENS_FLARE);
            return ReflectionKey::read(key).filter(|_| is_flare).map(|k| Cow::Owned(k.spec()));
        }
        let fixed = match address.owner {
            Thing::Layer(id) => {
                let layer = self.layer(id)?;
                let made = || self.comp_specs(layer).into_iter().find(|s| s.key == key).map(Cow::Owned);
                return layer.spec(key).map(Cow::Borrowed).or_else(made);
            }
            Thing::Item(id) => {
                let (family, item) = self.items(self.holder(id)?)?.get(id)?;
                let fixed = schema::item_params(family, item.spec(family)?).find(|s| s.key == key).map(Cow::Borrowed);
                let made = || self.made_specs(item).into_iter().find(|s| s.key == key).map(Cow::Owned);
                return fixed.map(|s| self.reworded(item, s)).or_else(made);
            }
            _ => None,
        };
        fixed.map(Cow::Borrowed)
    }

    /// The font of a text layer, or of the text layer an animator is on.
    pub fn font_of(&self, owner: Thing) -> Option<&Arc<Font>> {
        let layer = match owner {
            Thing::Item(id) => self.holder(id)?,
            _ => owner,
        };
        match &self.params(layer)?.get("font")?.base {
            Value::Font(font) => Some(font),
            _ => None,
        }
    }

    /// The description of every value a thing has, in the order they are shown. The axes of its font are among them.
    pub fn specs(&self, owner: Thing) -> Vec<Cow<'static, ParamSpec>> {
        let item = if let Thing::Item(id) = owner { self.item(id) } else { None };
        let (list, axes_after): (Vec<_>, _) = match owner {
            Thing::Layer(id) => {
                let list = self.layer(id).map(|l| schema::layer_params(&l.kind).collect());
                (list.unwrap_or_default(), schema::TEXT_AXES_AFTER)
            }
            Thing::Item(id) => {
                let found = self.holder(id).and_then(|h| self.items(h)?.get(id));
                let list = found.and_then(|(family, i)| Some(schema::item_params(family, i.spec(family)?).collect()));
                (list.unwrap_or_default(), schema::ANIMATOR_AXES_AFTER)
            }
            _ => return Vec::new(),
        };
        let params = self.params(owner);
        let has = |a: &&FontAxis| params.is_some_and(|p| p.get(&format!("{AXIS}{}", a.tag)).is_some());
        let mut out = Vec::with_capacity(list.len());
        // The inputs of a graph come before what every effect has.
        let mut made = item.map(|i| self.made_specs(i)).unwrap_or_default();
        made.extend(item.into_iter().flat_map(crate::flare::changed_reflections));
        // And those of a comp come first of all: they are what he made it for.
        if let Thing::Layer(id) = owner {
            out.extend(self.layer(id).into_iter().flat_map(|l| self.comp_specs(l)).map(Cow::Owned));
        }
        for spec in list {
            if spec.key == "blend" {
                out.extend(std::mem::take(&mut made).into_iter().map(Cow::Owned));
            }
            let spec = Cow::Borrowed(spec);
            out.push(if let Some(item) = item { self.reworded(item, spec) } else { spec });
            let Some(spec) = out.last() else { continue };
            if spec.key == axes_after {
                let font = self.font_of(owner);
                out.extend(font.iter().flat_map(|f| &f.axes).filter(has).map(|a| Cow::Owned(axis_spec(a))));
            }
        }
        out.extend(made.into_iter().map(Cow::Owned));
        out
    }

    /// Those that have a row now, in every panel. The ONE place that knows which values come and go with a choice.
    pub fn rows(&self, owner: Thing) -> Vec<Cow<'static, ParamSpec>> {
        let Some(params) = self.params(owner) else { return Vec::new() };
        // There is nothing of an empty layer to fade or to lay on others.
        let is_empty = matches!(owner, Thing::Layer(id) if self.layer(id).is_some_and(|l| l.kind == LayerKind::Empty));
        let fades = |s: &ParamSpec| schema::TRANSFORM.iter().take(schema::FADE).any(|f| f.key == s.key);
        let here = |s: &ParamSpec| match s.shown {
            schema::Shown::Film(key) => self.points_at_film(params.get(key).map(|p| &p.base)),
            schema::Shown::Spreads(_) => self.spreads(owner),
            schema::Shown::Heard => self.is_heard(owner),
            _ => true,
        };
        // What is followed through a film is an area and nothing more: it has no colour and cuts nothing.
        let is_followed = matches!(owner, Thing::Item(id) if self.is_on_trace(id));
        let is_area = |s: &ParamSpec| !is_followed || schema::OF_AN_AREA.contains(&&*s.key);
        // A reflection he has set back is as if he never touched it.
        let is_used = |s: &ParamSpec| !s.key.starts_with(REFLECTION) || self.is_changed(&Address::new(owner, &s.key));
        let is_here = |s: &ParamSpec| here(s) && is_area(s) && is_used(s);
        self.specs(owner)
            .into_iter()
            .filter(|s| !s.hidden && s.shown.holds(params) && is_here(s) && !(is_empty && fades(s)))
            .collect()
    }

    /// It is a part of what is followed through a film.
    pub fn is_on_trace(&self, part: ItemId) -> bool {
        matches!(self.holder(part), Some(Thing::Layer(id)) if self.layer(id).is_some_and(|l| l.kind == LayerKind::Trace))
    }

    /// Does it do anything as its neighbours are now? Its row is grey if not.
    pub fn counts(&self, owner: Thing, spec: &ParamSpec) -> bool {
        // An adjustment layer ends where the comp ends, so there it always matters what a blur does at the edge.
        let holder = if let Thing::Item(id) = owner { self.holder(id) } else { None };
        let kind = if let Some(Thing::Layer(id)) = holder { self.layer(id).map(|l| &l.kind) } else { None };
        kind == Some(&LayerKind::Adjustment) || self.params(owner).is_none_or(|p| spec.counts.holds(p))
    }

    /// Has a layer something to spread in depth? A flat picture by itself has not.
    fn spreads(&self, owner: Thing) -> bool {
        let Thing::Layer(id) = owner else { return false };
        let Some((comp, layer)) = self.comp_of(owner).and_then(|c| Some((c, c.layer(id)?))) else { return false };
        layer.kind == LayerKind::Empty || comp.layers().any(|l| l.parent == Some(id) && l.is_in_space())
    }

    fn is_heard(&self, owner: Thing) -> bool {
        let layer = if let Thing::Layer(id) = owner { self.layer(id) } else { None };
        layer.is_some_and(|l| self.has_sound(&l.kind))
    }

    /// The value on a frame of the comp or graph it is in, without expressions. For showing and drawing ask an `Eval`,
    /// which has them.
    pub fn value(&self, address: &Address, frame: Frame) -> Option<Value> {
        crate::Eval::new(self).on_frame(address, frame)
    }

    /// Is there anything to hear in a layer of this kind? A comp has sound when something in it has. Says nothing about
    /// mute and volume.
    pub fn has_sound(&self, kind: &LayerKind) -> bool {
        let (mut seen, mut next) = (BTreeSet::new(), vec![kind]);
        while let Some(kind) = next.pop() {
            match kind {
                LayerKind::Video { media } | LayerKind::Audio { media }
                    if self.media_item(*media).is_some_and(|m| m.facts.has_sound) =>
                {
                    return true;
                }
                LayerKind::Comp { comp } if seen.insert(*comp) => {
                    let mut files = self.comp(*comp).into_iter().flat_map(|c| c.layers()).flat_map(|l| l.files());
                    if files.any(|m| self.media_item(m).is_some_and(|m| m.facts.has_sound)) {
                        return true;
                    }
                    next.extend(self.comp(*comp).into_iter().flat_map(|c| c.layers()).map(|l| &l.kind));
                }
                _ => {}
            }
        }
        false
    }

    /// How long the source of a layer is, in seconds. `None` = it has no time of its own: a still, a solid, a text.
    pub fn source_seconds(&self, layer: &Layer) -> Option<f64> {
        match layer.kind {
            LayerKind::Video { media } | LayerKind::Audio { media } => self.media_item(media).map(|m| m.facts.seconds),
            LayerKind::Comp { comp } => {
                self.comp(comp).map(|c| (c.range.end - c.range.start).0 as f64 / c.fps.per_second())
            }
            _ => None,
        }
    }

    /// Where in its comp the source of a clip begins and ends, whatever the clip shows of it, when it goes on as it does
    /// at the ends of the clip. A frame that is partly there counts. `None` = it has no time of its own, or nobody knows how long it is.
    pub fn source_span(&self, layer: &Layer, fps: Fps) -> Option<Span> {
        let long = self.source_seconds(layer).filter(|s| *s > 0.0)?;
        /// Where a clip that stands still at an end is let out to: farther than any comp.
        const FAR: f64 = 1e12;
        let at = |time: f64| Frame((layer.frame_of(time, fps).clamp(-FAR, FAR) - 1e-3).ceil() as i64);
        let [start, end] = layer.time.reach(long).map(at);
        Some(Span { start, end })
    }

    /// How far the ends of a clip may be let out. The one place that says so. A clip that already reaches past its
    /// source may stay as it is. `None` = as far as he likes.
    pub fn longest(&self, layer: &Layer, fps: Fps) -> Option<Span> {
        let source = self.source_span(layer, fps)?;
        Some(Span { start: source.start.min(layer.span.start), end: source.end.max(layer.span.end) })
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
            // A camera is as large as the picture it films.
            LayerKind::Adjustment
            | LayerKind::Vector
            | LayerKind::Paint
            | LayerKind::Camera
            | LayerKind::Trace
            | LayerKind::Survey => whole(comp.size),
            // Letters can only be measured with the font: ask `app_text`. Point text starts at 0, 0.
            LayerKind::Text => [0.0; 2],
            LayerKind::Image { media } | LayerKind::Video { media } | LayerKind::Audio { media } => {
                self.media_item(*media).map_or([0.0; 2], |m| whole(m.facts.size))
            }
            LayerKind::Comp { comp } => self.comp(*comp).map_or([0.0; 2], |c| whole(c.size)),
        }
    }

    pub fn sizes(&self, comp: &Comp, layer: &Layer) -> Sizes {
        let focal = layer.params.get("focal").and_then(|p| p.base.number());
        let whole = Sizes::of_comp(comp.size.map(f64::from));
        Sizes { layer: self.layer_size(comp, layer), focal: focal.unwrap_or(whole.focal), ..whole }
    }

    /// What the defaults of this thing's values may depend on.
    pub fn sizes_of(&self, owner: Thing) -> Option<Sizes> {
        let holder = if let Thing::Item(id) = owner { self.holder(id)? } else { owner };
        let Some(comp) = self.comp_of(holder) else { return Some(Sizes::none()) };
        let whole = comp.size.map(f64::from);
        Some(match holder {
            Thing::Layer(id) => self.sizes(comp, comp.layer(id)?),
            _ => Sizes::of_comp(whole),
        })
    }

    /// What a value is before he touches it.
    pub fn default_of(&self, at: &Address) -> Option<Value> {
        Some(self.spec(at)?.default_value(self.sizes_of(at.owner)?))
    }

    /// Where everything is, for a project fresh from a file. `check` finds the same, and faults too.
    pub(crate) fn work_out_homes(&self) -> Homes {
        let mut homes = Homes::new();
        for comp in self.comps.values() {
            let home = Home::Comp(comp.id);
            homes.extend(comp.tracks.iter().map(|t| (t.id.number(), home)));
            homes.extend(comp.layers.keys().map(|l| (l.number(), home)));
            homes.extend(comp.masks.keys().map(|m| (m.number(), home)));
            homes.extend(comp.ruler_guides.iter().map(|g| (g.id.number(), home)));
            homes.extend(comp.markers.iter().map(|m| (m.id.number(), home)));
            homes.extend(comp.groups.iter().map(|g| (g.id.number(), home)));
            for layer in comp.layers.values() {
                let home = Home::Holder(Thing::Layer(layer.id));
                homes.extend(layer.markers.iter().map(|m| (m.id.number(), home)));
            }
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
        is_like(&self.comps, &other.comps, |a, b| a.is_same_but_layers(b) && is_like(&a.layers, &b.layers, Layer::eq))
            && is_like(&self.media, &other.media, MediaItem::eq)
            && is_like(&self.graphs, &other.graphs, Graph::eq)
            && is_like(&self.bins, &other.bins, Bin::eq)
            && is_like(&self.smart_bins, &other.smart_bins, SmartBin::eq)
            && self.pinned_folders == other.pinned_folders
    }
}

/// Most things are shared by a project and the one before it, so they need not be compared.
fn is_like<K: PartialEq, V>(a: &BTreeMap<K, Arc<V>>, b: &BTreeMap<K, Arc<V>>, alike: impl Fn(&V, &V) -> bool) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((a, x), (b, y))| a == b && (Arc::ptr_eq(x, y) || alike(x, y)))
}

impl Comp {
    /// Everything but its layers. All that a comp has is named here, so nothing new can be forgotten.
    pub(crate) fn is_same_but_layers(&self, other: &Self) -> bool {
        let Self {
            id,
            name,
            size,
            size_linked,
            fps,
            range,
            tracks,
            layers: _,
            masks,
            markers,
            groups,
            filing,
            color_view,
            ruler_guides,
            inputs,
            asset,
        } = self;
        (id, name, size, fps, range) == (&other.id, &other.name, &other.size, &other.fps, &other.range)
            && *size_linked == other.size_linked
            && (tracks, markers, groups) == (&other.tracks, &other.markers, &other.groups)
            && (filing, color_view, ruler_guides) == (&other.filing, &other.color_view, &other.ruler_guides)
            && (inputs, asset) == (&other.inputs, &other.asset)
            && is_like(masks, &other.masks, Mask::eq)
    }
}

impl MediaItem {
    /// Which picture of the file is seen at this time in it, counted in its own rate. A still has only one; a film
    /// stands still on its last. The ONE place for this: the engine shows it, and scenes are made ready after it.
    pub fn frame_at(&self, seconds: f64) -> Option<Frame> {
        let Some(fps) = self.facts.fps else { return Some(Frame(0)) };
        let last = fps.frame_at(self.facts.seconds).0 - 1;
        let frame = fps.frame_at(seconds);
        (frame.0 >= 0).then(|| Frame(frame.0.min(last.max(0))))
    }

    /// The colour profile its pictures are read with, and whether light above white is made soft. The ONE place that
    /// knows what wins.
    pub fn color(&self) -> (&'static app_color::Profile, bool) {
        let picked = self.color.picked.as_deref().and_then(app_color::profile);
        let profile = picked.unwrap_or_else(|| self.usual_color());
        (profile, profile.is_bright() && self.color.soft_highlights)
    }

    /// The colour profile when none is picked.
    pub fn usual_color(&self) -> &'static app_color::Profile {
        let usual = app_color::usual(self.facts.kind == MediaKind::Image);
        let own = self.color.from_file.as_deref().and_then(app_color::profile);
        own.or_else(|| app_color::profile(usual)).unwrap_or(app_color::PLAIN)
    }

    /// The name of the file on the disk, whichever PC the path is from.
    pub fn file_name(&self) -> &str {
        self.path.rsplit(['/', '\\']).next().unwrap_or(&self.path)
    }
}

impl Comp {
    pub fn layers(&self) -> impl Iterator<Item = &Arc<Layer>> {
        self.layers.values()
    }

    pub fn layer(&self, id: LayerId) -> Option<&Arc<Layer>> {
        self.layers.get(&id)
    }

    /// It is one of these, or one of them is its parent or above that.
    pub fn hangs_on(&self, layer: LayerId, these: &[LayerId]) -> bool {
        let above = std::iter::successors(Some(layer), |id| self.layer(*id)?.parent);
        above.take(self.layers().count()).any(|id| these.contains(&id))
    }

    /// Whose time it is in, when it hangs on this layer: what is found out from a film has none of its own, but that of the film.
    pub fn moves_with(&self, on: Option<LayerId>) -> Option<LayerId> {
        let found = self.layer(on?).filter(|l| l.kind.is_from_film());
        found.map_or(on, |layer| layer.parent.or(on))
    }

    pub fn masks(&self) -> impl Iterator<Item = &Arc<Mask>> {
        self.masks.values()
    }

    /// Bottom to top: by track, then by its place there, then by time, then by age.
    pub fn draw_order(&self) -> Vec<&Arc<Layer>> {
        let places: BTreeMap<_, _> = self.tracks.iter().enumerate().map(|(at, t)| (t.id, at)).collect();
        let place = |l: &Arc<Layer>| (places.get(&l.track).copied(), l.place, l.span.start, l.id);
        let mut layers: Vec<_> = self.layers.values().map(|l| (place(l), l)).collect();
        layers.sort_unstable_by_key(|(place, _)| *place);
        layers.into_iter().map(|(_, layer)| layer).collect()
    }

    /// The layers of each track that has some, the one at the back first.
    pub fn by_track(&self) -> BTreeMap<TrackId, Vec<&Arc<Layer>>> {
        let mut tracks: BTreeMap<_, Vec<_>> = BTreeMap::new();
        self.layers.values().for_each(|l| tracks.entry(l.track).or_default().push(l));
        tracks.values_mut().for_each(|on| on.sort_by_key(|l| (l.place, l.span.start, l.id)));
        tracks
    }

    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    /// A layer on a locked track is never changed.
    pub fn is_locked(&self, layer: &Layer) -> bool {
        self.track(layer.track).is_some_and(|t| t.locked)
    }

    /// Out of the result, by its own mute or that of its track: no picture and no sound.
    pub fn is_muted(&self, layer: &Layer) -> bool {
        layer.muted || self.track(layer.track).is_some_and(|t| t.muted)
    }

    /// Its sound is not turned off in any way. The mix and the waveforms both ask here.
    pub fn is_sound_on(&self, layer: &Layer) -> bool {
        !layer.sound_off && !self.is_muted(layer)
    }

    /// The frame a comp layer shows of this comp, with its fraction, from the layer's `source_time`: the source begins
    /// where the range begins. Outside the range (`Span::holds`) there is no picture and no sound.
    pub fn frame_inside(&self, source_time: f64) -> f64 {
        self.range.start.0 as f64 + source_time * self.fps.per_second()
    }

    /// The other way: `Layer::source_time` of who shows this frame.
    pub fn source_time_of(&self, frame: f64) -> f64 {
        (frame - self.range.start.0 as f64) / self.fps.per_second()
    }

    /// Is there room on the track for this time? `ignore` = the layer being moved.
    pub fn is_free(&self, track: TrackId, span: Span, ignore: Option<LayerId>) -> bool {
        self.layers.values().all(|l| l.track != track || Some(l.id) == ignore || !l.span.overlaps(span))
    }
}
