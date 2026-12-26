//! Files and comps let go over clips: where each of them lands, and what it takes the place of. What is drawn while he
//! still holds them and what is done when he lets go is the same plan.

use crate::assets::{AssetKind, Kept};
use crate::room::track_at;
use crate::{App, add_media_layer, best_snap, media_length};
use app_project::graph::AssetLink;
use app_project::{EditError, LayerId, LayerKind, Project, Span, Thing};
use app_time::Frame;
use std::sync::Arc;

/// What he lets go of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dropped {
    Thing(Thing),
    /// A comp in his library, by its number there. It comes into the project when it lands.
    Asset(Arc<str>),
}

/// Where one of them will be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    pub what: Dropped,
    /// Counted from the lowest track. It may be above the top one.
    pub row: usize,
    pub span: Span,
}

/// What a layer that shows this would be.
pub(crate) fn kind_of(project: &Project, thing: Thing) -> Option<LayerKind> {
    match thing {
        Thing::Media(id) => Some(LayerKind::of_media(project.media_item(id)?.facts.kind, id)),
        Thing::Comp(comp) => project.comp(comp).map(|_| LayerKind::Comp { comp }),
        _ => None,
    }
}

impl App {
    /// Files and comps, each with how long it is here. What can not lie in this comp is left out.
    fn lengths(&self, things: &[Thing]) -> Vec<(Dropped, Frame)> {
        let (Some(comp), project) = (self.comp(), self.store.project()) else { return Vec::new() };
        let of = |thing| (Dropped::Thing(thing), media_length(project, thing, comp.fps));
        self.for_this_comp(things).into_iter().map(of).collect()
    }

    /// The same for what is in his library. Only comps become layers.
    fn asset_lengths(&self, numbers: &[Arc<str>]) -> Vec<(Dropped, Frame)> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let of = |number: &Arc<str>| {
            let kept = self.library.get(number).filter(|k| k.kind() == AssetKind::Comp)?;
            Some((Dropped::Asset(Arc::clone(number)), media_length(&kept.project, kept.thing, comp.fps)))
        };
        numbers.iter().filter_map(of).collect()
    }

    /// One after the other from this frame, each on the first track with room from `row` and up.
    fn landings(&self, all: Vec<(Dropped, Frame)>, row: usize, from: Frame) -> Vec<Landing> {
        let Some(comp) = self.comp().filter(|c| !self.is_locked_comp(c.id)) else { return Vec::new() };
        let mut start = from.max(Frame(0));
        let land = |(what, length): (Dropped, Frame)| {
            let span = Span { start, end: start + length };
            start = span.end;
            let has_room = |n: &usize| comp.tracks.get(*n).is_none_or(|t| !t.locked && comp.is_free(t.id, span, None));
            let row = (row..).find(has_room).unwrap_or(comp.tracks.len());
            Landing { what, row, span }
        };
        all.into_iter().map(land).collect()
    }

    /// The same, but caught by the ends of clips and the marks that are this near. Where he points, the start of the
    /// first one, comes before all the other ends.
    fn snapped(&self, all: Vec<(Dropped, Frame)>, row: usize, from: Frame, within: f64) -> Vec<Landing> {
        let landings = self.landings(all.clone(), row, from);
        let ends: Vec<_> = landings.iter().flat_map(|l| [l.span.start, l.span.end]).collect();
        let targets = self.snap_targets(|_| true);
        match best_snap(&[from], &targets, within).or_else(|| best_snap(&ends, &targets, within)) {
            Some((more, _)) => self.landings(all, row, from + more),
            None => landings,
        }
    }

    /// Let go in the picture: from the playhead, on the first track above everything.
    fn on_top(&self, all: Vec<(Dropped, Frame)>) -> Vec<Landing> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let used = |track| comp.layers().any(|l| l.track == track);
        let above = comp.tracks.iter().rposition(|t| used(t.id)).map_or(0, |n| n + 1);
        self.landings(all, above, self.session.frame)
    }

    pub fn media_landings(&self, things: &[Thing], row: usize, from: Frame) -> Vec<Landing> {
        self.landings(self.lengths(things), row, from)
    }

    pub fn media_landings_snapped(&self, things: &[Thing], row: usize, from: Frame, within: f64) -> Vec<Landing> {
        self.snapped(self.lengths(things), row, from, within)
    }

    pub fn media_on_top(&self, things: &[Thing]) -> Vec<Landing> {
        self.on_top(self.lengths(things))
    }

    pub fn asset_landings(&self, numbers: &[Arc<str>], row: usize, from: Frame) -> Vec<Landing> {
        self.landings(self.asset_lengths(numbers), row, from)
    }

    pub fn asset_landings_snapped(&self, numbers: &[Arc<str>], row: usize, from: Frame, within: f64) -> Vec<Landing> {
        self.snapped(self.asset_lengths(numbers), row, from, within)
    }

    pub fn assets_on_top(&self, numbers: &[Arc<str>]) -> Vec<Landing> {
        self.on_top(self.asset_lengths(numbers))
    }

    /// Its name, before it has landed.
    pub fn name_of_landing(&self, landing: &Landing) -> String {
        match &landing.what {
            Dropped::Thing(thing) => app_labels::thing(self.store.project(), *thing),
            Dropped::Asset(number) => self.library.get(number).map(|k| k.name()).unwrap_or_default(),
        }
    }

    /// Puts them where they were shown and picks them. All in one step, with the tracks that were missing.
    pub fn land_media(&mut self, landings: &[Landing]) -> Result<(), EditError> {
        let Some(comp) = self.session.comp.filter(|_| !landings.is_empty()) else { return Ok(()) };
        let numbers = |l: &Landing| match &l.what {
            Dropped::Asset(number) => Some(Arc::clone(number)),
            Dropped::Thing(_) => None,
        };
        let numbers: Vec<_> = landings.iter().filter_map(numbers).collect();
        let taken = |l: &Landing| match &l.what {
            Dropped::Asset(number) => self.taken_out(number),
            Dropped::Thing(_) => None,
        };
        let taken: Vec<_> = landings.iter().map(|l| (l, taken(l))).collect();
        let made = self.store.edit("step.add_media", self.place(), |e| {
            let put = |(landing, taken): (&Landing, Option<(Kept, AssetLink)>)| {
                let track = track_at(e, comp, i64::try_from(landing.row).unwrap_or(i64::MAX))?;
                let thing = match (&landing.what, taken) {
                    (_, Some((kept, link))) => e.bring_asset(&kept.project, kept.thing, link)?,
                    (Dropped::Thing(thing), None) => *thing,
                    (Dropped::Asset(_), None) => return Err(EditError::Missing("the asset")),
                };
                add_media_layer(e, comp, track, landing.span.start, thing)
            };
            taken.into_iter().map(put).collect::<Result<Vec<_>, _>>()
        })?;
        self.pick_new(made);
        self.used_assets(&numbers);
        Ok(())
    }

    /// The layers that would show it instead when it is let go on this one: all that are picked when this one is.
    /// Those that show no file or comp, and those that show it already, are left alone.
    pub fn takes_source(&self, layer: LayerId, things: &[Thing]) -> Vec<LayerId> {
        let project = self.store.project();
        let kind = self.for_this_comp(things).first().and_then(|t| kind_of(project, *t));
        let Some((comp, kind)) = self.comp().zip(kind) else { return Vec::new() };
        let picked = self.session.picked.contains(&layer);
        let mut layers = if picked { self.targets() } else { vec![layer] };
        layers.retain(|l| {
            let layer = comp.layer(*l).filter(|l| !comp.is_locked(l));
            layer.is_some_and(|l| l.kind.shows().is_some() && l.kind != kind)
        });
        layers
    }

    /// They show the first of these from now on; time, values, keyframes and effects stay.
    pub fn replace_source(&mut self, layers: &[LayerId], things: &[Thing]) -> Result<(), EditError> {
        let kind = self.for_this_comp(things).first().and_then(|t| kind_of(self.store.project(), *t));
        let Some(kind) = kind.filter(|_| !layers.is_empty()) else { return Ok(()) };
        self.store.edit("layer.replace_source", self.place(), |e| {
            layers.iter().try_for_each(|l| e.change_source(*l, kind.clone()))
        })
    }
}
