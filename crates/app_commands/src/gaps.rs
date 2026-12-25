//! The empty space before a clip: marking it, and closing it so the clips after it lie right against what is before.

use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need};
use app_project::{Comp, EditError, LayerId, Span, TrackId};
use app_time::Frame;
use std::collections::BTreeSet;

/// Empty space on a track with a clip after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub track: TrackId,
    pub span: Span,
}

/// Which clips go to the left and how far, or those that are in the way.
type Closing = Result<Vec<(LayerId, Frame)>, BTreeSet<LayerId>>;

pub fn commands() -> Vec<Command> {
    vec![Command::new("layer.close_gap", Need::Check(can_close), ActsOn::Picked("every marked gap"), |app| {
        let gaps = app.gaps_to_close();
        app.close_gaps(&gaps)
    })]
}

fn can_close(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    let gaps = app.gaps_to_close();
    when(!gaps.is_empty(), "no_gap")?;
    app.has_room_to_close(&gaps)
}

/// The gap at a frame, `None` on a clip, after the last one and on a locked track.
fn gap_in(comp: &Comp, track: TrackId, frame: Frame) -> Option<Gap> {
    let track = comp.track(track).filter(|t| !t.locked)?.id;
    let on = || comp.layers().filter(|l| l.track == track).map(|l| l.span);
    if on().any(|s| s.contains(frame)) {
        return None;
    }
    let start = on().filter(|s| s.end <= frame).map(|s| s.end).max().unwrap_or_default().max(Frame(0));
    let end = on().filter(|s| s.start > frame).map(|s| s.start).min()?;
    let span = Span { start, end };
    span.contains(frame).then_some(Gap { track, span })
}

/// Every one of these times goes away on each of these tracks. What begins after it moves, what began before it stays, and
/// what begins in it is in the way: it would no longer fit with the others.
fn close(comp: &Comp, tracks: &[TrackId], mut times: Vec<Span>) -> Closing {
    times.sort_by_key(|t| t.start);
    let mut apart: Vec<Span> = Vec::new();
    for time in times {
        match apart.last_mut().filter(|last| last.overlaps(time)) {
            Some(last) => last.end = last.end.max(time.end),
            None => apart.push(time),
        }
    }
    let far = |start: Frame| Frame(apart.iter().filter(|t| t.end <= start).map(|t| (t.end - t.start).0).sum());
    let (mut moves, mut stops) = (Vec::new(), BTreeSet::new());
    for track in tracks {
        let mut on: Vec<_> = comp.layers().filter(|l| l.track == *track).collect();
        on.sort_by_key(|l| l.span.start);
        let to = |span: Span| span.moved(Frame(0) - far(span.start));
        // The one that reaches farthest of those that go so far. Two that go equally far are to each other as they were.
        let mut reach: Vec<(Frame, Frame, LayerId)> = Vec::new();
        for clip in &on {
            let (by, now) = (far(clip.span.start), to(clip.span));
            stops.extend(reach.iter().filter(|(b, end, _)| *b != by && *end > now.start).map(|(.., id)| *id));
            match reach.last_mut().filter(|(b, ..)| *b == by) {
                Some(last) if last.1 < now.end => *last = (by, now.end, clip.id),
                Some(_) => {}
                None => reach.push((by, now.end, clip.id)),
            }
        }
        let begins_in_it = |l: &&&std::sync::Arc<app_project::Layer>| apart.iter().any(|t| t.contains(l.span.start));
        stops.extend(on.iter().filter(begins_in_it).map(|l| l.id));
        moves.extend(on.iter().map(|l| (l.id, far(l.span.start))).filter(|(_, by)| *by != Frame(0)));
    }
    if stops.is_empty() { Ok(moves) } else { Err(stops) }
}

impl App {
    pub fn gap_at(&self, track: TrackId, frame: Frame) -> Option<Gap> {
        gap_in(self.comp()?, track, frame)
    }

    /// The marked gaps that are still there.
    pub fn picked_gaps(&self) -> Vec<Gap> {
        let (Some(comp), true) = (self.comp(), self.session.picked.is_empty()) else { return Vec::new() };
        let is_there = |g: &&Gap| gap_in(comp, g.track, g.span.start) == Some(**g);
        self.session.timeline.gaps.iter().filter(is_there).copied().collect()
    }

    /// Marks a gap and lets go of the clips. Picked tracks stay picked when it is on one of them, so they follow when it
    /// is closed. With `more` the others stay marked, and one that was marked no longer is.
    pub fn pick_gap(&mut self, gap: Gap, more: bool) {
        let mut gaps = if more { self.picked_gaps() } else { Vec::new() };
        let tracks = &self.session.timeline.tracks;
        let tracks = if more || tracks.contains(&gap.track) { tracks.clone() } else { BTreeSet::new() };
        if gaps.contains(&gap) {
            gaps.retain(|g| *g != gap);
        } else {
            gaps.push(gap);
        }
        self.pick([]);
        self.session.timeline.tracks = tracks;
        self.session.timeline.gaps = gaps;
    }

    /// The marked ones, else the one under the pointer.
    pub fn gaps_to_close(&self) -> Vec<Gap> {
        let marked = self.picked_gaps();
        if !marked.is_empty() {
            return marked;
        }
        let aimed = self.session.timeline.aim.and_then(|aim| self.gap_at(aim.track?, aim.frame));
        aimed.into_iter().collect()
    }

    /// The clips that keep these from closing.
    pub fn stops_closing(&self, gaps: &[Gap]) -> BTreeSet<LayerId> {
        self.closing(gaps).err().unwrap_or_default()
    }

    pub(crate) fn has_room_to_close(&self, gaps: &[Gap]) -> Result<(), Reason> {
        when(self.closing(gaps).is_ok(), "clip_in_the_way")
    }

    /// A gap on a picked track closes on all picked tracks, so what belongs together stays together. Else only on its own.
    fn closing(&self, gaps: &[Gap]) -> Closing {
        let Some(comp) = self.comp() else { return Ok(Vec::new()) };
        let picked = &self.session.timeline.tracks;
        let open = comp.tracks.iter().filter(|t| !t.locked).map(|t| t.id);
        let (together, alone): (Vec<_>, Vec<_>) = open.partition(|t| picked.contains(t));
        let times = |on: &[TrackId]| gaps.iter().filter(|g| on.contains(&g.track)).map(|g| g.span).collect();
        let (mut moves, mut stops) = (Vec::new(), BTreeSet::new());
        for tracks in std::iter::once(together.as_slice()).chain(alone.chunks(1)) {
            match close(comp, tracks, times(tracks)) {
                Ok(more) => moves.extend(more),
                Err(more) => stops.extend(more),
            }
        }
        if stops.is_empty() { Ok(moves) } else { Err(stops) }
    }

    pub(crate) fn close_gaps(&mut self, gaps: &[Gap]) -> Result<(), EditError> {
        let Ok(moves) = self.closing(gaps) else { return Ok(()) };
        let (Some(comp), open) = (self.session.comp, self.opened()) else { return Ok(()) };
        self.store.edit("layer.close_gap", self.place(), |e| {
            e.keep_places(comp, &|t| open.contains(&t), |e| {
                moves.iter().try_for_each(|(layer, by)| e.move_layer(*layer, Frame(0) - *by))
            })
        })?;
        self.session.timeline.gaps.clear();
        Ok(())
    }
}
