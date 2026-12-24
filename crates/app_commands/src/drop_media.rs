//! Files and comps let go over clips: where each of them lands, and what it takes the place of. What is drawn while he
//! still holds them and what is done when he lets go is the same plan.

use crate::room::track_at;
use crate::{App, add_media_layer, best_snap, media_length};
use app_project::{EditError, LayerId, LayerKind, Project, Span, Thing};
use app_time::Frame;

/// Where one of them will be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    pub thing: Thing,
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
    /// One after the other from this frame, each on the first track with room from `row` and up.
    pub fn media_landings(&self, things: &[Thing], row: usize, from: Frame) -> Vec<Landing> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let mut start = from.max(Frame(0));
        let land = |thing: Thing| {
            let span = Span { start, end: start + media_length(self.store.project(), thing, comp.fps) };
            start = span.end;
            let has_room = |n: &usize| comp.tracks.get(*n).is_none_or(|t| !t.locked && comp.is_free(t.id, span, None));
            let row = (row..).find(has_room).unwrap_or(comp.tracks.len());
            Landing { thing, row, span }
        };
        self.for_this_comp(things).into_iter().map(land).collect()
    }

    /// The same, but caught by the ends of clips and the marks that are this near. Where he points, the start of the
    /// first one, comes before all the other ends.
    pub fn media_landings_snapped(&self, things: &[Thing], row: usize, from: Frame, within: f64) -> Vec<Landing> {
        let landings = self.media_landings(things, row, from);
        let ends: Vec<_> = landings.iter().flat_map(|l| [l.span.start, l.span.end]).collect();
        let targets = self.snap_targets(|_| true);
        match best_snap(&[from], &targets, within).or_else(|| best_snap(&ends, &targets, within)) {
            Some((more, _)) => self.media_landings(things, row, from + more),
            None => landings,
        }
    }

    /// Let go in the picture: from the playhead, on the first track above everything.
    pub fn media_on_top(&self, things: &[Thing]) -> Vec<Landing> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let used = |track| comp.layers().any(|l| l.track == track);
        let above = comp.tracks.iter().rposition(|t| used(t.id)).map_or(0, |n| n + 1);
        self.media_landings(things, above, self.session.frame)
    }

    /// Puts them where they were shown and picks them. All in one step, with the tracks that were missing.
    pub fn land_media(&mut self, landings: &[Landing]) -> Result<(), EditError> {
        let Some(comp) = self.session.comp.filter(|_| !landings.is_empty()) else { return Ok(()) };
        let made = self.store.edit("step.add_media", self.place(), |e| {
            let put = |l: &Landing| {
                let track = track_at(e, comp, i64::try_from(l.row).unwrap_or(i64::MAX))?;
                add_media_layer(e, comp, track, l.span.start, l.thing)
            };
            landings.iter().map(put).collect::<Result<Vec<_>, _>>()
        })?;
        self.pick_new(made);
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
