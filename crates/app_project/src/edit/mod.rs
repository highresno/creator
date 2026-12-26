//! The changes that can be made. A new kind of change is a function in this folder, so every panel, command and test
//! makes it the same way.

mod assets;
mod bring;
mod clips;
mod copies;
mod exposed;
mod fades;
mod fixes;
mod groups;
mod inputs;
mod layers;
mod library;
mod loose;
mod markers;
mod masks;
mod nest;
mod nodes;
mod parts;
mod remove;
mod resize;
mod retime;
mod sources;
mod space;
mod speed;
mod stack;
mod values;

pub(crate) use assets::linked_are_left_alone;
pub use copies::CopyTo;
pub(crate) use inputs::key_number;
pub(crate) use library::check_library;
pub use nodes::SwapTo;
pub use stack::{Between, Laid, Lands};

use crate::Mask;
use crate::project::{Comp, MediaFacts, MediaItem, Project, Track};
use crate::{
    AnyId, Axis, CompId, EditError, Graph, GraphId, Home, LayerId, MaskId, MediaId, Name, RulerGuide, RulerGuideId,
    Runner, Span, Thing, TrackId,
};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The only thing that can change a project. Handed out by `Store::edit` and `Store::drag`, nowhere else.
#[derive(Debug)]
pub struct Edit<'a> {
    pub(crate) project: &'a mut Project,
    /// Layers that changed only because something they pointed at went away. The one change a locked layer allows.
    pub(crate) freed: BTreeSet<LayerId>,
    /// Linked graphs and comps that get another version.
    pub(crate) updated: BTreeSet<Thing>,
    /// To know where things are that move by code.
    pub(crate) runner: Runner,
}

impl<'a> Edit<'a> {
    pub(crate) fn new(project: &'a mut Project) -> Self {
        Self { project, freed: BTreeSet::new(), updated: BTreeSet::new(), runner: Runner::default() }
    }

    pub fn project(&self) -> &Project {
        self.project
    }

    pub fn new_id<T: AnyId>(&mut self) -> T {
        let id = T::from_number(self.project.next_id);
        self.project.next_id = self.project.next_id.saturating_add(1);
        id
    }

    /// Every new thing is filed here, so it can be found by its id at once.
    fn file(&mut self, id: impl AnyId, home: Home) {
        Arc::make_mut(&mut self.project.homes).insert(id.number(), home);
    }

    // ---------- comps, tracks, media, masks and graphs ----------

    pub fn add_comp(&mut self, name: Name, size: [u32; 2], fps: Fps, length: Frame) -> CompId {
        let id = self.new_id();
        self.file(id, Home::Project);
        let range = Span { start: Frame(0), end: length };
        let (markers, groups, filing, color_view, ruler_guides) = Default::default();
        let (tracks, layers, masks) = (Default::default(), Default::default(), Default::default());
        self.project.comps.insert(
            id,
            Arc::new(Comp {
                id,
                name,
                size,
                size_linked: false,
                fps,
                range,
                tracks,
                layers,
                masks,
                markers,
                groups,
                filing,
                color_view,
                ruler_guides,
                inputs: Vec::new(),
                asset: None,
            }),
        );
        let _ = self.add_track(id, None);
        id
    }

    /// For range and tracks. Size and rate have `resize_comp` and `retime_comp`, layers and masks have their own functions.
    pub fn comp(&mut self, id: CompId) -> Result<&mut Comp, EditError> {
        self.project.comps.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the comp"))
    }

    /// A new track right above `below`, or on top.
    pub fn add_track(&mut self, comp: CompId, below: Option<TrackId>) -> Result<TrackId, EditError> {
        let id = self.new_id();
        let home = self.comp(comp)?;
        let at = below.and_then(|b| home.tracks.iter().position(|t| t.id == b)).map_or(home.tracks.len(), |i| i + 1);
        home.tracks.insert(at, Track { id, name: None, locked: false, muted: false, color: None });
        self.file(id, Home::Comp(comp));
        Ok(id)
    }

    /// A line in the viewer to place things by.
    pub fn add_ruler_guide(&mut self, comp: CompId, axis: Axis, at: i32) -> Result<RulerGuideId, EditError> {
        let id = self.new_id();
        self.comp(comp)?.ruler_guides.push(RulerGuide { id, axis, at });
        self.file(id, Home::Comp(comp));
        Ok(id)
    }

    pub fn track(&mut self, id: TrackId) -> Result<&mut Track, EditError> {
        let comp = self.home_comp(Thing::Track(id))?;
        self.comp(comp)?.tracks.iter_mut().find(|t| t.id == id).ok_or(EditError::Missing("the track"))
    }

    /// The file is looked at first: its facts are part of the same step.
    pub fn add_media(&mut self, name: &str, path: &str, facts: MediaFacts) -> MediaId {
        let id = self.new_id();
        self.file(id, Home::Project);
        let item = MediaItem {
            id,
            name: Name::own(name),
            path: path.to_owned(),
            facts,
            about: Default::default(),
            color: Default::default(),
            filing: Default::default(),
            scene: None,
        };
        self.project.media.insert(id, Arc::new(item));
        id
    }

    pub fn media_item(&mut self, id: MediaId) -> Result<&mut MediaItem, EditError> {
        self.project.media.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the media"))
    }

    pub fn add_mask(&mut self, comp: CompId, name: Name, follows: Option<LayerId>) -> Result<MaskId, EditError> {
        self.new_mask(comp, name, follows, false)
    }

    /// For what is painted in colour. It is shared, moved and copied as a mask is.
    pub fn add_painting(&mut self, comp: CompId, name: Name, follows: Option<LayerId>) -> Result<MaskId, EditError> {
        self.new_mask(comp, name, follows, true)
    }

    fn new_mask(
        &mut self,
        comp: CompId,
        name: Name,
        follows: Option<LayerId>,
        paints: bool,
    ) -> Result<MaskId, EditError> {
        let id = self.new_id();
        let mask =
            Mask { id, name, follows, tied_at: None, params: Default::default(), items: Default::default(), paints };
        self.comp(comp)?.masks.insert(id, Arc::new(mask));
        self.file(id, Home::Comp(comp));
        Ok(id)
    }

    pub fn mask(&mut self, id: MaskId) -> Result<&mut Mask, EditError> {
        let comp = self.home_comp(Thing::Mask(id))?;
        self.comp(comp)?.masks.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the mask"))
    }

    pub fn add_graph(&mut self, name: Name, fps: Fps) -> GraphId {
        let id = self.new_id();
        self.file(id, Home::Project);
        self.project.graphs.insert(id, Arc::new(Graph::empty(id, name, fps)));
        id
    }

    pub fn graph(&mut self, id: GraphId) -> Result<&mut Graph, EditError> {
        self.project.graphs.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the graph"))
    }

    /// Gives something the name he typed. Nothing typed = the name it had first.
    /// The ONE place where text from him becomes a name.
    pub fn rename(&mut self, thing: Thing, typed: &str) -> Result<(), EditError> {
        let typed = Some(typed.trim()).filter(|t| !t.is_empty());
        let slot = match thing {
            Thing::Track(id) => {
                self.track(id)?.name = typed.map(Name::own);
                return Ok(());
            }
            Thing::Item(id) => {
                self.item(id)?.name = typed.map(Name::own);
                return Ok(());
            }
            Thing::Marker(id) => {
                self.marker(id)?.name = typed.map(Name::own);
                return Ok(());
            }
            Thing::Group(id) => &mut self.group(id)?.name,
            Thing::Comp(id) => &mut self.comp(id)?.name,
            Thing::Layer(id) => &mut self.layer(id)?.name,
            Thing::Mask(id) => &mut self.mask(id)?.name,
            Thing::Graph(id) => &mut self.graph(id)?.name,
            Thing::Media(id) => &mut self.media_item(id)?.name,
            Thing::Bin(id) => &mut self.bin(id)?.name,
            Thing::SmartBin(id) => {
                self.smart_bin(id)?.name = typed.map_or(Name::Source, Name::own);
                return Ok(());
            }
        };
        *slot = slot.renamed(typed.unwrap_or_default());
        Ok(())
    }

    fn home_comp(&self, thing: Thing) -> Result<CompId, EditError> {
        self.project.comp_of(thing).map(|c| c.id).ok_or(EditError::Missing("the comp it is in"))
    }
}
