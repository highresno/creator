//! What is picked, open and chosen in the timeline, beside layers. Like the rest of `Session` it is never saved with
//! the project and never an undo step.

use crate::speeds::TimePick;
use crate::value_rows::{OpenRows, shared_values};
use crate::{App, Gap};
use app_project::{
    Address, AnyId, Comp, EditError, GroupId, KeyId, Layer, LayerId, Marker, MarkerId, Project, Store, StoreId, Thing,
    TrackId,
};
use app_time::Frame;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What the pointer does with clips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum TimelineTool {
    #[default]
    Select,
    /// Picks everything after the pointer on a track.
    Track,
    Ripple,
    Roll,
    Razor,
    Slip,
    Slide,
}

impl TimelineTool {
    /// In the order of the pie menu. It never changes: the hand remembers it.
    pub const ALL: [Self; 7] =
        [Self::Select, Self::Track, Self::Ripple, Self::Roll, Self::Razor, Self::Slip, Self::Slide];

    /// The command that picks it. Its icon and its name have the same code name.
    pub fn command(self) -> &'static str {
        match self {
            Self::Select => "tool.select",
            Self::Track => "tool.track",
            Self::Ripple => "tool.ripple",
            Self::Roll => "tool.roll",
            Self::Razor => "tool.razor",
            Self::Slip => "tool.slip",
            Self::Slide => "tool.slide",
        }
    }

    /// With these a clip shows the time of its own source.
    pub fn cuts(self) -> bool {
        !matches!(self, Self::Select | Self::Track)
    }
}

/// The pages of the panel beside the clips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideTab {
    Map,
    #[default]
    Groups,
    Markers,
}

impl SideTab {
    pub const ALL: [Self; 3] = [Self::Map, Self::Groups, Self::Markers];

    /// What opens it. Its icon and its name are those of the page.
    pub fn command(self) -> &'static str {
        match self {
            Self::Map => "timeline.side_map",
            Self::Groups => "timeline.side_groups",
            Self::Markers => "timeline.side_markers",
        }
    }
}

/// Which part of the timeline the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Ruler,
    Rows,
    Groups,
}

/// Where the pointer is. The panel keeps it up to date, but not while a menu or the search is open: a row there does
/// what it said when it was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aim {
    pub over: Over,
    pub track: Option<TrackId>,
    pub frame: Frame,
}

/// Some layers alone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Solo {
    /// Empty = off.
    pub layers: BTreeSet<LayerId>,
    /// The viewer still shows everything.
    pub only_timeline: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Timeline {
    pub tool: TimelineTool,
    /// Tracks picked by their name: locked and empty ones too. The tracks of picked clips are picked with them; ask
    /// [`App::picked_tracks`].
    pub tracks: BTreeSet<TrackId>,
    /// May hold markers that are gone; ask [`App::picked_markers`].
    pub markers: BTreeSet<MarkerId>,
    /// May hold gaps that are gone; ask [`App::picked_gaps`].
    pub gaps: Vec<Gap>,
    /// Points in the time of clips. May hold some that are gone; ask [`App::picked_times`].
    pub times: BTreeSet<TimePick>,
    pub aim: Option<Aim>,
    pub solo: Solo,
    /// The tracks he has opened or closed: an open one has a row for each layer, and there they may lie over each
    /// other. Ask [`App::is_open`].
    pub open: BTreeMap<TrackId, bool>,
    /// No track is open before it is opened, also in Composite.
    pub stay_closed: bool,
    /// The rows of values that are open under each layer.
    pub rows: BTreeMap<LayerId, OpenRows>,
    /// The same two as he left them in the other mode.
    pub away: Folded,
    /// How high he has made the row with the volume of a layer.
    pub heights: BTreeMap<LayerId, f32>,
    /// The same for the row with its time.
    pub time_heights: BTreeMap<LayerId, f32>,
    /// How high he has made all other rows with a value, under every layer. `None` = as low as they can be.
    pub values_height: Option<f32>,
    /// The panel beside the clips is open.
    pub show_groups: bool,
    /// What it shows.
    pub side: SideTab,
    /// The group he last clicked: what the commands for groups work on.
    pub group: Option<GroupId>,
    /// The groups that are alone now.
    pub solo_groups: BTreeSet<GroupId>,
    /// Where what he holds over the picture will be. The timeline shows it and forgets it.
    pub landings: Vec<crate::Landing>,
}

/// What he has opened and closed in the timeline.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Folded {
    pub open: BTreeMap<TrackId, bool>,
    pub rows: BTreeMap<LayerId, OpenRows>,
}

/// Everything he has picked here, to put it back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picked {
    pub layers: BTreeSet<LayerId>,
    pub active: Option<LayerId>,
    pub keys: BTreeSet<KeyId>,
    pub markers: BTreeSet<MarkerId>,
    pub tracks: BTreeSet<TrackId>,
    pub gaps: Vec<Gap>,
    pub times: BTreeSet<TimePick>,
}

/// Clips as they were when they were copied.
#[derive(Debug, Clone)]
pub struct CopiedClips {
    /// Whose ids these are: another file has others with the same numbers.
    pub(crate) store: StoreId,
    pub(crate) project: Arc<Project>,
    pub(crate) layers: Vec<LayerId>,
    /// The project right after they were cut out of it.
    pub(crate) cut: Option<Arc<Project>>,
}

/// A picked keyframe: whose, which, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedKey {
    pub at: Address,
    pub key: KeyId,
    pub frame: Frame,
}

impl App {
    /// Not on a locked track, and not hidden by solo: what a click can pick.
    pub fn can_pick(&self, comp: &Comp, layer: &Layer) -> bool {
        !comp.is_locked(layer) && self.is_listed(layer.id)
    }

    /// It has a place in the timeline: solo has not hidden it.
    pub fn is_listed(&self, layer: LayerId) -> bool {
        let solo = &self.session.timeline.solo.layers;
        solo.is_empty() || solo.contains(&layer)
    }

    /// The layers that are alone in the viewer. `None` = it shows all of them.
    pub fn solo_in_viewer(&self) -> Option<&BTreeSet<LayerId>> {
        let solo = &self.session.timeline.solo;
        (!solo.layers.is_empty() && !solo.only_timeline).then_some(&solo.layers)
    }

    /// The tracks an action works on, from the lowest: those of picked clips and those picked by their name.
    pub fn picked_tracks(&self) -> Vec<TrackId> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let of_clips: BTreeSet<_> = self.selected().iter().map(|l| l.track).collect();
        let on = |id: &TrackId| of_clips.contains(id) || self.session.timeline.tracks.contains(id);
        comp.tracks.iter().map(|t| t.id).filter(on).collect()
    }

    /// The same as an action on `track` works on: all picked ones when it is one of them, else only itself.
    pub fn tracks_with(&self, track: TrackId) -> Vec<TrackId> {
        let picked = self.picked_tracks();
        if picked.contains(&track) { picked } else { vec![track] }
    }

    /// The picked markers of the open comp that are not on a locked track, in time.
    pub fn picked_markers(&self) -> Vec<Marker> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let picked = |m: &&Marker| self.session.timeline.markers.contains(&m.id);
        let on_clips = comp.layers().filter(|l| !comp.is_locked(l)).flat_map(|l| &l.markers);
        let mut all: Vec<_> = comp.markers.iter().chain(on_clips).filter(picked).cloned().collect();
        all.sort_by_key(|m| (m.frame, m.id.number()));
        all
    }

    /// Every marker he can see, in time: those of the comp and those on clips, but not on tracks that are hidden.
    pub fn shown_markers(&self) -> Vec<Marker> {
        let Some(comp) = self.comp() else { return Vec::new() };
        self.markers_on(|l| self.is_listed(l.id) && comp.track(l.track).is_some_and(|t| !t.muted))
    }

    /// Those of the open comp and of all its clips, also of what is hidden, in the order of time.
    pub fn all_markers(&self) -> Vec<Marker> {
        self.markers_on(|_| true)
    }

    fn markers_on(&self, wanted: impl Fn(&Layer) -> bool) -> Vec<Marker> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let on_clips = comp.layers().filter(|l| wanted(l)).flat_map(|l| l.shown_markers());
        let mut all: Vec<_> = comp.markers.iter().chain(on_clips).cloned().collect();
        all.sort_by_key(|m| (m.frame, m.id.number()));
        all
    }

    /// The picked keyframes on layers of the open comp that are not on a locked track.
    pub fn picked_keys(&self) -> Vec<PickedKey> {
        let (Some(comp), false) = (self.comp(), self.session.keys.is_empty()) else { return Vec::new() };
        let mut found = Vec::new();
        for layer in comp.layers().filter(|l| !comp.is_locked(l)) {
            let project = self.store.project();
            let shared = layer.items.all().flat_map(|(_, item)| shared_values(project, item));
            let shared = shared.filter_map(|at| project.prop(&at).map(|prop| (at, prop)));
            for (at, prop) in layer_props(layer).chain(shared) {
                let picked = prop.keys.iter().filter(|k| self.session.keys.contains(&k.id));
                found.extend(picked.map(|k| PickedKey { at: at.clone(), key: k.id, frame: k.frame }));
            }
        }
        found
    }

    /// Picks tracks by their name, with all their clips that can be picked.
    pub fn pick_tracks(&mut self, tracks: &[TrackId], more: bool) {
        let Some(comp) = self.comp().cloned() else { return };
        let on = comp.draw_order().into_iter().filter(|l| tracks.contains(&l.track) && self.can_pick(&comp, l));
        let mut layers: Vec<_> = on.map(|l| l.id).collect();
        let under =
            comp.draw_order().into_iter().rfind(|l| layers.contains(&l.id) && l.span.contains(self.session.frame));
        let active = under.map(|l| l.id).or(layers.last().copied());
        let mut held = if more { self.session.timeline.tracks.clone() } else { BTreeSet::new() };
        if more {
            layers.extend(self.session.picked.iter().copied());
        }
        held.extend(tracks);
        self.pick(layers);
        self.session.active = active.or(self.session.active);
        self.session.timeline.tracks = held;
    }

    /// Picks a keyframe, with the layer it is on. The other layers stay picked when that is one of them.
    pub fn pick_key(&mut self, layer: LayerId, key: KeyId, more: bool) {
        let mut keys = if more { std::mem::take(&mut self.session.keys) } else { BTreeSet::new() };
        if !keys.remove(&key) {
            keys.insert(key);
        }
        let stay = more || self.session.picked.contains(&layer);
        let mut layers = if stay { self.session.picked.clone() } else { BTreeSet::new() };
        layers.insert(layer);
        self.pick(layers);
        self.session.active = Some(layer);
        self.session.keys = keys;
    }

    /// A click beside the keyframes of a layer: it is the active one, and the keyframes are let go of.
    pub fn pick_row(&mut self, layer: LayerId) {
        if self.session.picked.contains(&layer) {
            self.pick(self.session.picked.clone());
            self.session.active = Some(layer);
        } else {
            self.pick_one(Some(layer), false);
        }
    }

    pub fn all_picked(&self) -> Picked {
        let (session, timeline) = (&self.session, &self.session.timeline);
        Picked {
            layers: session.picked.clone(),
            active: session.active,
            keys: session.keys.clone(),
            markers: timeline.markers.clone(),
            tracks: timeline.tracks.clone(),
            gaps: timeline.gaps.clone(),
            times: timeline.times.clone(),
        }
    }

    pub fn pick_again(&mut self, was: &Picked) {
        self.pick(was.layers.iter().copied());
        self.session.active = was.active;
        self.session.keys.clone_from(&was.keys);
        self.session.timeline.markers.clone_from(&was.markers);
        self.session.timeline.tracks.clone_from(&was.tracks);
        self.session.timeline.gaps.clone_from(&was.gaps);
        self.session.timeline.times.clone_from(&was.times);
    }

    pub fn pick_marker(&mut self, marker: MarkerId, more: bool) {
        let markers = &mut self.session.timeline.markers;
        if more && markers.remove(&marker) {
            return;
        }
        if !more {
            markers.clear();
        }
        markers.insert(marker);
        self.session.keys.clear();
        self.session.timeline.gaps.clear();
        self.session.timeline.times.clear();
    }

    /// Lets go of what is gone after undo or another comp, so nothing works on things that are not there.
    pub fn tidy_timeline(&mut self) {
        let Some(comp) = self.comp().cloned() else {
            self.session.timeline.solo.layers.clear();
            return;
        };
        let timeline = &mut self.session.timeline;
        timeline.solo.layers.retain(|l| comp.layer(*l).is_some());
        timeline.group = timeline.group.filter(|g| comp.groups.iter().any(|c| c.id == *g));
        timeline.tracks.retain(|t| comp.track(*t).is_some());
        // While he drags, keyframes can lie on top of each other and come back.
        if !self.store.is_dragging() {
            let markers = self.picked_markers().iter().map(|m| m.id).collect();
            self.session.timeline.markers = markers;
            let seen = self.picked_keys().into_iter().filter(|k| self.shows_value(&k.at));
            self.session.keys = seen.map(|k| k.key).collect();
            let times = self.picked_times().into_iter();
            self.session.timeline.times = times.flat_map(|(l, ids)| ids.into_iter().map(move |id| (l, id))).collect();
        }
        self.follow_groups();
    }

    /// The ends and marks things snap to: clip ends, the playhead, Start and End, keyframes and markers, but not those
    /// that move themselves.
    pub fn snap_targets(&self, still: impl Fn(Snap) -> bool) -> Vec<Frame> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let mut out = vec![self.session.frame, comp.range.start, comp.range.end];
        let mut mark = |m: &Marker| {
            if still(Snap::Marker(m.id)) {
                out.extend([m.frame, m.end()]);
            }
        };
        comp.markers.iter().for_each(&mut mark);
        for layer in comp.layers().filter(|l| self.is_listed(l.id) && !comp.is_muted(l)) {
            if !still(Snap::Clip(layer.id)) {
                continue;
            }
            layer.shown_markers().for_each(&mut mark);
        }
        for layer in comp.layers().filter(|l| self.is_listed(l.id) && !comp.is_muted(l) && still(Snap::Clip(l.id))) {
            out.extend([layer.span.start, layer.span.end]);
            let keys = layer_props(layer).filter(|(at, _)| self.shows_value(at)).flat_map(|(_, p)| &p.keys);
            out.extend(keys.filter(|k| still(Snap::Key(k.id))).map(|k| k.frame));
        }
        out
    }

    /// `store.edit` for one value on everything in a list, as one step.
    pub(crate) fn edit_each<T: Copy>(
        &mut self,
        step: &'static str,
        all: &[T],
        change: impl Fn(&mut app_project::Edit<'_>, T) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let place = self.place();
        self.store.edit(step, place, |e| all.iter().try_for_each(|one| change(e, *one)))
    }
}

/// Something that others snap to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snap {
    Clip(LayerId),
    Key(KeyId),
    Marker(MarkerId),
}

/// The smallest move that puts one of `ends` on one of `targets`, within so many frames, and where they meet.
pub fn best_snap(ends: &[Frame], targets: &[Frame], within: f64) -> Option<(Frame, Frame)> {
    let pairs = targets.iter().flat_map(|t| ends.iter().map(|e| (*t - *e, *t)));
    pairs.filter(|(by, _)| (by.0.abs() as f64) < within).min_by_key(|(by, _)| by.0.abs())
}

/// Every value on a layer with where it is.
pub(crate) fn layer_props(layer: &Layer) -> impl Iterator<Item = (Address, &app_project::Prop)> {
    let own = layer.params.iter().map(|(k, p)| (Address { owner: Thing::Layer(layer.id), param: k.clone() }, p));
    let parts = layer.items.all().flat_map(|(_, item)| {
        item.params.iter().map(|(k, p)| (Address { owner: Thing::Item(item.id), param: k.clone() }, p))
    });
    own.chain(parts)
}

impl CopiedClips {
    pub(crate) fn is_of(&self, store: &Store) -> bool {
        self.store == store.id()
    }
}
