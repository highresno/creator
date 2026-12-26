//! Trimming and sliding clips. What each clip becomes is worked out first, so the panel can show it while he drags; it
//! is done when he lets go. Every picked clip goes as far as it can; one that is stopped does not hold the others.

use crate::room::IsOpen;
use app_project::{Comp, Edit, EditError, Layer, LayerId, Project, Span, Thing, TrackId};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;
use std::sync::Arc;

pub use app_project::End;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// Only this end.
    Trim(End),
    /// What comes after on the track closes up or makes room.
    Ripple(End),
    /// The cut between two clips: one gets as much longer as the other gets shorter.
    Roll(End),
    /// Another part of the source, in the same place.
    Slip,
    /// The clip between its neighbours: they make room.
    Slide,
}

impl Cut {
    /// What undo calls it.
    pub(crate) fn step(self) -> &'static str {
        match self {
            Self::Trim(_) => "step.trim",
            Self::Ripple(_) => "step.ripple",
            Self::Roll(_) => "step.roll",
            Self::Slip => "step.slip",
            Self::Slide => "step.slide",
        }
    }

    /// The letter that stands beside how far it goes: the one of the tool.
    pub fn sign(self) -> &'static str {
        match self {
            Self::Trim(_) => "timeline.trimming",
            Self::Ripple(_) => "timeline.rippling",
            Self::Roll(_) => "timeline.rolling",
            Self::Slip => "timeline.slipping",
            Self::Slide => "timeline.sliding",
        }
    }
}

/// What a clip becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Becomes {
    pub layer: LayerId,
    pub track: TrackId,
    pub was: Span,
    /// The clip as a whole, with its keys and markers.
    pub moved: Frame,
    pub span: Span,
    pub slipped: Frame,
}

impl Becomes {
    fn new(layer: &Layer) -> Self {
        let (moved, slipped) = (Frame(0), Frame(0));
        Self { layer: layer.id, track: layer.track, was: layer.span, moved, span: layer.span, slipped }
    }

    pub fn is_change(&self) -> bool {
        self.span != self.was || self.moved != Frame(0) || self.slipped != Frame(0)
    }

    /// An end of it is cut or let out, or its source moves: more than a move.
    pub fn is_cut(&self) -> bool {
        self.span != self.was.moved(self.moved) || self.slipped != Frame(0)
    }

    /// How far what he took hold of really goes.
    pub fn far(&self, cut: Cut) -> Frame {
        let length = |s: Span| s.end - s.start;
        match cut {
            // In a ripple at the start the clip stays where it is, and what is after closes up.
            Cut::Ripple(End::Start) => length(self.was) - length(self.span),
            Cut::Trim(End::Start) | Cut::Roll(End::Start) => self.span.start - self.was.start,
            Cut::Ripple(End::Finish) => length(self.span) - length(self.was),
            Cut::Trim(End::Finish) | Cut::Roll(End::Finish) => self.span.end - self.was.end,
            Cut::Slip => self.slipped,
            Cut::Slide => self.moved,
        }
    }

    /// The clip as a whole is shown somewhere else while he drags, not only its end.
    fn carried(&self, cut: Cut) -> Frame {
        let goes_along = matches!(cut, Cut::Ripple(_)) || (cut == Cut::Slide && !self.is_cut());
        if goes_along { self.span.start - self.was.start } else { Frame(0) }
    }

    /// What it had and keeps: the rest is a part that goes away or comes.
    fn kept(&self, cut: Cut) -> Span {
        let there = self.was.moved(self.carried(cut));
        let start = there.start.max(self.span.start);
        Span { start, end: there.end.min(self.span.end).max(start) }
    }

    /// The clip for the panel to show while he drags.
    pub fn preview(&self, now: &Layer, fps: Fps, cut: Cut) -> Layer {
        let mut layer = now.clone();
        let kept = self.kept(cut);
        layer.span = now.span.moved(self.moved);
        let start = layer.clip_time(kept.start.0 as f64, fps);
        layer.source_start = start - fps.seconds(self.slipped);
        layer.span = kept;
        layer.markers.iter_mut().for_each(|m| m.frame = m.frame + self.moved + self.slipped);
        let keys = layer.param_sets_mut().flat_map(|set| set.iter_mut()).flat_map(|(_, prop)| &mut prop.keys);
        keys.for_each(|key| key.frame = key.frame + self.moved);
        layer
    }

    pub fn apply(&self, e: &mut Edit<'_>) -> Result<(), EditError> {
        if self.moved != Frame(0) {
            e.move_layer(self.layer, self.moved)?;
        }
        let now = self.was.moved(self.moved);
        if self.span.start != now.start {
            e.trim_start(self.layer, self.span.start)?;
        }
        if self.span.end != now.end {
            e.trim_end(self.layer, self.span.end)?;
        }
        if self.slipped != Frame(0) {
            e.slip(self.layer, self.slipped)?;
        }
        Ok(())
    }
}

/// What is drawn over the clips while an end of one is dragged.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Traces {
    /// The parts that go away or come.
    pub lost: Vec<(TrackId, Span)>,
    /// Where clips ended or started before.
    pub was: Vec<(TrackId, Frame)>,
}

pub fn traces(plan: &[Becomes], cut: Cut) -> Traces {
    let mut out = Traces::default();
    let mut carried = Vec::new();
    for b in plan {
        let (by, kept) = (b.carried(cut), b.kept(cut));
        let there = b.was.moved(by);
        if by != Frame(0) {
            carried.push((b.track, kept));
        }
        out.lost.push((b.track, Span { start: there.start.min(b.span.start), end: kept.start }));
        out.lost.push((b.track, Span { start: kept.end, end: there.end.max(b.span.end) }));
        let ends = match b.is_cut() {
            true => [by == Frame(0) && b.span.start != b.was.start, b.span.end != b.was.end],
            false => [cut == Cut::Slide; 2],
        };
        let was = [b.was.start, b.was.end].into_iter().zip(ends).filter(|(_, on)| *on);
        out.was.extend(was.map(|(frame, _)| (b.track, frame)));
    }
    out.was.sort_unstable();
    out.was.dedup();
    out.lost = beside(out.lost, &carried);
    out
}

/// What is left of some pieces where none of the `others` lies, with those that touch made one.
fn beside(pieces: Vec<(TrackId, Span)>, others: &[(TrackId, Span)]) -> Vec<(TrackId, Span)> {
    let mut left = pieces;
    for (track, other) in others {
        let cut = |(t, s): (TrackId, Span)| {
            let before = Span { start: s.start, end: s.end.min(other.start) };
            let after = Span { start: s.start.max(other.end), end: s.end };
            if t == *track { vec![(t, before), (t, after)] } else { vec![(t, s)] }
        };
        left = left.into_iter().flat_map(cut).collect();
    }
    left.retain(|(_, s)| s.end > s.start);
    left.sort_unstable_by_key(|(t, s)| (*t, s.start));
    let mut out: Vec<(TrackId, Span)> = Vec::new();
    for (track, span) in left {
        match out.last_mut() {
            Some((t, last)) if *t == track && span.start <= last.end => last.end = last.end.max(span.end),
            _ => out.push((track, span)),
        }
    }
    out
}

const FAR: i64 = i64::MAX / 4;
const ANYWHERE: Span = Span { start: Frame(-FAR), end: Frame(FAR) };

/// Makes these changes. Clips that lie over each other still do so in the same order, and on an open track they all keep
/// their rows.
pub fn apply(e: &mut Edit<'_>, changes: &[Becomes], open: &BTreeSet<TrackId>) -> Result<(), EditError> {
    let Some(comp) = changes.first().and_then(|c| e.project().comp_of(Thing::Layer(c.layer))).map(|c| c.id) else {
        return Ok(());
    };
    e.keep_places(comp, &|t| open.contains(&t), |e| changes.iter().try_for_each(|c| c.apply(e)))
}

/// How far the ends of a clip may go.
type Reach<'a> = &'a dyn Fn(&Layer) -> Span;

/// What the clips become when `layers` are cut by so many frames. Only those that change. On an open track an end goes
/// over the other clips; on a closed one it stops at them. No end goes farther than its source.
pub fn plan(project: &Project, comp: &Comp, layers: &[LayerId], cut: (Cut, Frame), open: IsOpen<'_>) -> Vec<Becomes> {
    let mut done =
        worked_out(project, comp, layers, cut, (open, &|l| project.longest(l, comp.fps).unwrap_or(ANYWHERE)));
    done.retain(Becomes::is_change);
    done
}

/// The ends that would have gone farther if their source did, and where they stand now.
pub fn at_source_end(
    project: &Project,
    comp: &Comp,
    layers: &[LayerId],
    cut: (Cut, Frame),
    open: IsOpen<'_>,
) -> Vec<(LayerId, End, Frame)> {
    let done = plan(project, comp, layers, cut, open);
    let mut out = Vec::new();
    for free in worked_out(project, comp, layers, cut, (open, &|_| ANYWHERE)) {
        let Some(layer) = comp.layer(free.layer) else { continue };
        let Some(longest) = project.longest(layer, comp.fps) else { continue };
        let now = done.iter().find(|b| b.layer == free.layer).copied().unwrap_or_else(|| Becomes::new(layer));
        // Counted in the clip, wherever that is moved to.
        let [free, own] = [free, now].map(|b| b.span.moved(Frame(0) - b.moved));
        if own.start == longest.start && free.start < own.start {
            out.push((layer.id, End::Start, now.span.start));
        }
        if own.end == longest.end && free.end > own.end {
            out.push((layer.id, End::Finish, now.span.end));
        }
    }
    out
}

fn worked_out(
    project: &Project,
    comp: &Comp,
    layers: &[LayerId],
    (cut, by): (Cut, Frame),
    (open, reach): (IsOpen<'_>, Reach<'_>),
) -> Vec<Becomes> {
    // Clips that go over into each other are taken as if there was a plain cut between them, and lie over each other for
    // as long again afterwards.
    let crosses = if matches!(cut, Cut::Trim(_) | Cut::Slip) { Vec::new() } else { comp.crosses() };
    if !crosses.is_empty() {
        let over = |id: LayerId| crosses.iter().find(|c| c.from == id).map_or(Frame(0), |c| c.span.end - c.span.start);
        let plain = comp.with_plain_cuts(&crosses);
        let whole = |l: &Layer| comp.layer(l.id).map_or(ANYWHERE, |l| reach(l));
        let reach = |l: &Layer| Span { end: whole(l).end - over(l.id), ..whole(l) };
        let mut done = worked_out(project, &plain, layers, (cut, by), (open, &reach));
        for b in &mut done {
            (b.was.end, b.span.end) = (b.was.end + over(b.layer), b.span.end + over(b.layer));
        }
        return done;
    }
    match cut {
        Cut::Trim(end) => ends(comp, trimmed(comp, layers, end), by.0, (open, reach)),
        Cut::Roll(end) => ends(comp, rolled(comp, layers, end), by.0, (open, reach)),
        Cut::Ripple(end) => {
            let on = tracks(comp, layers).into_iter();
            on.flat_map(|row| ripple(&row, layers, (end, by.0), (open, reach))).collect()
        }
        Cut::Slide => tracks(comp, layers).into_iter().flat_map(|row| slide(&row, layers, by.0, reach)).collect(),
        Cut::Slip => slip(project, comp, layers, by.0),
    }
}

/// Where an end of a clip is seen on a closed track: what lies `over` it may hide the real one.
pub fn seen_end(clip: Span, over: &[Span], end: End) -> Frame {
    let mut at = if end == End::Start { clip.start } else { clip.end };
    let covers = |s: &&Span, at: Frame| match end {
        End::Start => s.start <= at && at < s.end,
        End::Finish => s.start < at && at <= s.end,
    };
    while let Some(span) = over.iter().find(|s| covers(s, at)) {
        at = if end == End::Start { span.end } else { span.start };
    }
    at
}

/// The clips on each track that has some of `layers`, in time.
fn tracks(comp: &Comp, layers: &[LayerId]) -> Vec<Vec<Arc<Layer>>> {
    let own: BTreeSet<TrackId> = layers.iter().filter_map(|l| comp.layer(*l)).map(|l| l.track).collect();
    let row = |track: TrackId| {
        let mut row: Vec<_> = comp.layers().filter(|l| l.track == track).cloned().collect();
        row.sort_by_key(|l| (l.span.start, l.id));
        row
    };
    own.into_iter().map(row).collect()
}

/// A place where one clip ends and another begins, or only one of the two.
type Seam = (Option<Arc<Layer>>, Option<Arc<Layer>>);

fn trimmed(comp: &Comp, layers: &[LayerId], end: End) -> Vec<Seam> {
    let all = layers.iter().filter_map(|l| comp.layer(*l)).cloned();
    all.map(|l| if end == End::Start { (None, Some(l)) } else { (Some(l), None) }).collect()
}

fn rolled(comp: &Comp, layers: &[LayerId], end: End) -> Vec<Seam> {
    let mut out: Vec<Seam> = Vec::new();
    for layer in layers.iter().filter_map(|l| comp.layer(*l)) {
        let mut beside = comp.layers().filter(|o| o.id != layer.id && o.track == layer.track);
        let seam = match end {
            End::Finish => (Some(layer.clone()), beside.find(|o| o.span.start == layer.span.end).cloned()),
            End::Start => (beside.find(|o| o.span.end == layer.span.start).cloned(), Some(layer.clone())),
        };
        if !out.contains(&seam) {
            out.push(seam);
        }
    }
    out
}

/// Moves seams. Each stops where a clip would be shorter than a frame, where a source has no more, or at the next clip on
/// the side that is free, when the track is closed. An end that is hidden there is taken from where the clip is last seen.
fn ends(comp: &Comp, seams: Vec<Seam>, by: i64, (open, reach): (IsOpen<'_>, Reach<'_>)) -> Vec<Becomes> {
    let mut out: Vec<Becomes> = Vec::new();
    for (before, after) in seams {
        let Some(at) = before.as_ref().map(|l| l.span.end).or(after.as_ref().map(|l| l.span.start)) else { continue };
        let crossing =
            [before.as_ref().and_then(|l| comp.cross_out_of(l)), after.as_ref().and_then(|l| comp.cross_into(l))];
        let of_seam = |id| [&before, &after].into_iter().flatten().any(|l| l.id == id);
        let track = before.as_ref().or(after.as_ref()).map(|l| l.track);
        let is_open = track.is_some_and(open);
        let near = || comp.layers().filter(|l| !is_open && Some(l.track) == track && !of_seam(l.id));
        let seen = |layer: &Arc<Layer>, end| {
            let stack = comp.stack(layer.track);
            let comes = crossing.into_iter().flatten().map(|c| c.to).find(|to| *to != layer.id);
            let over = stack.iter().rev().take_while(|l| l.id != layer.id).filter(|l| !l.muted && Some(l.id) != comes);
            seen_end(layer.span, &over.map(|l| l.span).collect::<Vec<_>>(), end)
        };
        let seen = match (&before, &after) {
            (Some(l), None) if !is_open => seen(l, End::Finish),
            (None, Some(l)) if !is_open => seen(l, End::Start),
            _ => at,
        };
        // Farther out it would only go on under what hides it, and one that is hidden all of the way has no end to see.
        let is_seen = |l: &Arc<Layer>| l.span.start < seen && seen < l.span.end;
        let is_out = by == 0 || (seen < at) == (by > 0);
        if seen != at && (is_out || !before.iter().chain(&after).all(is_seen)) {
            continue;
        }
        let low = match &before {
            Some(l) => l.span.start.0 + 1,
            None => near().filter(|l| l.span.end <= at).map(|l| l.span.end.0).max().unwrap_or(-FAR),
        };
        let high = match &after {
            Some(l) => l.span.end.0 - 1,
            None => near().filter(|l| l.span.start >= at).map(|l| l.span.start.0).min().unwrap_or(FAR),
        };
        let low = after.as_ref().map_or(low, |l| low.max(reach(l).start.0));
        // Of two that go over into each other neither goes on past the other.
        let [goes, comes] = crossing.map(|c| c.filter(|_| !is_open));
        let far = |id: LayerId| comp.layer(id).map(|l| l.span);
        let high = goes.filter(|_| after.is_none()).and_then(|c| far(c.to)).map_or(high, |s| high.min(s.end.0));
        let low = comes.filter(|_| before.is_none()).and_then(|c| far(c.from)).map_or(low, |s| low.max(s.start.0 + 1));
        let high = before.as_ref().map_or(high, |l| high.min(reach(l).end.0));
        let to = Frame((seen.0 + by).clamp(low.min(high), high));
        for (layer, end) in [(before, End::Finish), (after, End::Start)] {
            let Some(layer) = layer else { continue };
            // A clip may have a seam at both ends.
            let place = out.iter().position(|b| b.layer == layer.id).unwrap_or_else(|| {
                out.push(Becomes::new(&layer));
                out.len() - 1
            });
            if let Some(b) = out.get_mut(place) {
                if end == End::Start { b.span.start = to } else { b.span.end = to }
            }
        }
    }
    out
}

/// What begins where a cut clip ends or later goes along. What lies over it and began before that stays.
fn ripple(
    row: &[Arc<Layer>],
    layers: &[LayerId],
    (end, by): (End, i64),
    (open, reach): (IsOpen<'_>, Reach<'_>),
) -> Vec<Becomes> {
    let mut out: Vec<Becomes> = row.iter().map(|l| Becomes::new(l)).collect();
    for (i, layer) in row.iter().enumerate().filter(|(_, l)| layers.contains(&l.id)) {
        let length = (layer.span.end - layer.span.start).0;
        let comes_after = |l: &Arc<Layer>| l.span.start >= layer.span.end;
        let Some(own) = out.get_mut(i) else { continue };
        // It never moves the others together again after a gap was there: a gap stays as wide as it was.
        let mut far = match end {
            End::Finish => {
                let n = by.max(1 - length).min((reach(layer).end - layer.span.end).0);
                own.span.end = own.span.end + Frame(n);
                n
            }
            End::Start => {
                // The front goes, and what is left closes up to where the front was.
                let n = by.min(length - 1).max((reach(layer).start - layer.span.start).0);
                own.moved = own.moved - Frame(n);
                own.span.end = own.span.end - Frame(n);
                -n
            }
        };
        let ends =
            |after: bool| row.iter().zip(&out).filter(move |(l, _)| comes_after(l) == after).map(|(_, b)| b.span);
        let last = ends(false).map(|s| s.end).max();
        let first = ends(true).map(|s| s.start).min();
        // On a closed track nothing comes to lie under what stays.
        if let Some((last, first)) = last.zip(first).filter(|_| far < 0 && !open(layer.track)) {
            far = far.max((last - first).0.min(0));
        }
        for (_, b) in row.iter().zip(&mut out).filter(|(l, _)| comes_after(l)) {
            (b.moved, b.span) = (b.moved + Frame(far), b.span.moved(Frame(far)));
        }
    }
    out
}

fn slide(row: &[Arc<Layer>], layers: &[LayerId], by: i64, reach: Reach<'_>) -> Vec<Becomes> {
    let mut out: Vec<Becomes> = row.iter().map(|l| Becomes::new(l)).collect();
    // Picked clips that touch move as one piece.
    let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, layer) in row.iter().enumerate().filter(|(_, l)| layers.contains(&l.id)) {
        let touches = i.checked_sub(1).and_then(|b| row.get(b)).is_some_and(|b| b.span.end == layer.span.start);
        match runs.last_mut().filter(|r| r.end == i && touches) {
            Some(run) => run.end = i + 1,
            None => runs.push(i..i + 1),
        }
    }
    // The one in front first, so it makes room.
    if by > 0 {
        runs.reverse();
    }
    for run in runs {
        let now = |out: &[Becomes], i: usize| out.get(i).map(|b| b.span);
        let (Some(first), Some(last)) = (now(&out, run.start), now(&out, run.end - 1)) else { continue };
        let was = |i: usize| row.get(i).map(|l| l.span);
        let (Some(begins), Some(ends)) = (was(run.start).map(|s| s.start), was(run.end - 1).map(|s| s.end)) else {
            continue;
        };
        // The nearest on each side. What lies over it or under it is neither.
        let spans = || row.iter().map(|l| l.span).enumerate().filter(|(i, _)| !run.contains(i));
        let before = spans().filter(|(_, s)| s.end <= begins).max_by_key(|(i, s)| (s.end, *i)).map(|(i, _)| i);
        let after = spans().filter(|(_, s)| s.start >= ends).min_by_key(|(i, s)| (s.start, *i)).map(|(i, _)| i);
        let left = before.and_then(|i| Some((i, now(&out, i)?)));
        let right = after.and_then(|i| Some((i, now(&out, i)?)));
        // Neighbours that touched it when the drag began give and take; others stop it.
        let joined_left = before.and_then(was).is_some_and(|s| s.end == begins);
        let joined_right = after.and_then(was).is_some_and(|s| s.start == ends);
        let low = match left {
            Some((_, s)) if joined_left => s.start.0 + 1 - first.start.0,
            Some((_, s)) => s.end.0 - first.start.0,
            None => -FAR,
        };
        let high = match right {
            Some((_, s)) if joined_right => s.end.0 - 1 - last.end.0,
            Some((_, s)) => s.start.0 - last.end.0,
            None => FAR,
        };
        // Nor does a neighbour get longer than its source.
        let source = |i: Option<usize>| i.and_then(|i| row.get(i)).map(|l| reach(l));
        let low = source(after.filter(|_| joined_right)).map_or(low, |s| low.max((s.start - last.end).0));
        let high = source(before.filter(|_| joined_left)).map_or(high, |s| high.min((s.end - first.start).0));
        let n = Frame(by.clamp(low.min(0), high.max(0)));
        for b in out.get_mut(run).into_iter().flatten() {
            b.moved = b.moved + n;
            b.span = b.span.moved(n);
        }
        if let Some(b) = left.filter(|_| joined_left).and_then(|(i, _)| out.get_mut(i)) {
            b.span.end = first.start + n;
        }
        if let Some(b) = right.filter(|_| joined_right).and_then(|(i, _)| out.get_mut(i)) {
            b.span.start = last.end + n;
        }
    }
    out
}

/// As far as the source goes. A still, a solid or a text has no other part to show.
fn slip(project: &Project, comp: &Comp, layers: &[LayerId], by: i64) -> Vec<Becomes> {
    let one = |layer: &Arc<Layer>| {
        let source = project.source_span(layer, comp.fps)?;
        // To the right shows what came earlier. A clip that already reaches past its source may stay where it is.
        let low = (layer.span.end - source.end).0.min(0);
        let high = (layer.span.start - source.start).0.max(0);
        let slipped = Frame(by.clamp(low, high));
        Some(Becomes { slipped, ..Becomes::new(layer) })
    };
    layers.iter().filter_map(|l| comp.layer(*l)).filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::{LayerKind, MediaFacts, MediaKind, Name, Place, Store};
    use app_time::Fps;

    struct Scene {
        store: Store,
        comp: app_project::CompId,
        layers: Vec<LayerId>,
        is_open: bool,
    }

    /// Clips on one track, from and to these frames.
    fn scene(spans: &[(i64, i64)]) -> Scene {
        let mut store = Store::default();
        let (comp, layers) = store
            .edit("setup", Place::default(), |e| {
                let comp = e.add_comp(Name::Word("a".into()), [100, 100], Fps::FPS_25, Frame(1000));
                let track = e.comp(comp)?.tracks[0].id;
                let add = |(a, b): &(i64, i64)| {
                    let span = Span { start: Frame(*a), end: Frame(*b) };
                    e.add_layer(comp, track, span, LayerKind::Solid, Name::Source)
                };
                Ok((comp, spans.iter().map(add).collect::<Result<Vec<_>, _>>()?))
            })
            .unwrap();
        Scene { store, comp, layers, is_open: false }
    }

    impl Scene {
        /// Where the clips are after a cut of the ones with these numbers, and where each begins in its source.
        fn after(&mut self, picked: &[usize], cut: Cut, by: i64) -> Vec<(i64, i64, i64)> {
            let layers: Vec<_> = picked.iter().map(|i| self.layers[*i]).collect();
            let project = Arc::clone(self.store.project());
            let plan = plan(&project, project.comp(self.comp).unwrap(), &layers, (cut, Frame(by)), &|_| self.is_open);
            let open = project.comp(self.comp).unwrap().tracks.iter().filter(|_| self.is_open).map(|t| t.id).collect();
            self.store.edit("cut", Place::default(), |e| apply(e, &plan, &open)).unwrap();
            for b in &plan {
                assert_eq!(self.store.project().layer(b.layer).unwrap().span, b.span, "as it was shown");
            }
            let clip = |id: &LayerId| {
                let l = self.store.project().layer(*id).unwrap();
                (l.span.start.0, l.span.end.0, (l.source_start * 25.0).round() as i64)
            };
            let out = self.layers.iter().map(clip).collect();
            if !plan.is_empty() {
                self.store.undo();
            }
            out
        }
    }

    #[test]
    fn a_trim_stops_at_the_neighbour_and_at_one_frame() {
        let mut s = scene(&[(0, 50), (60, 100), (100, 150)]);
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), -20)[1], (50, 100, -10));
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), 500)[1], (99, 100, 39));
        assert_eq!(s.after(&[1], Cut::Trim(End::Finish), 5)[1], (60, 100, 0));
        assert_eq!(s.after(&[0, 2], Cut::Trim(End::Finish), 30), [(0, 60, 0), (60, 100, 0), (100, 180, 0)]);
    }

    /// The first lies from 0 to 100 with the second over it from 40 to 60, then come two more.
    fn overlapping() -> Scene {
        scene(&[(0, 100), (40, 60), (100, 150), (170, 200)])
    }

    #[test]
    fn on_an_open_track_an_end_goes_over_the_others_and_its_layer_stays_where_it_was() {
        let mut s = overlapping();
        s.is_open = true;
        assert_eq!(s.after(&[0], Cut::Trim(End::Finish), 30)[0], (0, 130, 0));
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), -50)[1], (-10, 60, -50));
        let (project, comp) = (Arc::clone(s.store.project()), s.comp);
        let changes =
            plan(&project, project.comp(comp).unwrap(), &s.layers[1..2], (Cut::Trim(End::Start), Frame(-50)), &|_| {
                true
            });
        s.store.edit("t", Place::default(), |e| apply(e, &changes, &BTreeSet::new())).unwrap();
        let comp = s.store.project().comp(comp).unwrap();
        let order: Vec<_> = comp.draw_order().iter().map(|l| l.id).collect();
        assert_eq!(order, s.layers, "the second is still in front of the first");
    }

    #[test]
    fn on_a_closed_track_a_hidden_end_is_taken_from_where_the_clip_is_seen() {
        let mut s = scene(&[(0, 50), (40, 90), (120, 130)]);
        assert_eq!(s.after(&[0], Cut::Trim(End::Finish), -10)[0], (0, 30, 0), "it is seen up to 40");
        assert_eq!(s.after(&[0], Cut::Trim(End::Finish), 10)[0], (0, 50, 0), "longer it would only be hidden");
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), -10)[1], (30, 90, -10), "that lies over the first already");
        assert_eq!(s.after(&[1], Cut::Trim(End::Finish), 90)[1], (40, 120, 0));
    }

    #[test]
    fn what_is_not_seen_at_all_on_a_closed_track_is_left_alone_and_so_is_an_end_that_came_back() {
        let mut s = scene(&[(10, 20), (10, 40)]);
        for (end, by) in [(End::Finish, -2), (End::Start, 2), (End::Finish, 2)] {
            assert_eq!(s.after(&[0, 1], Cut::Trim(end), by)[0], (10, 20, 0));
        }
        let mut s = scene(&[(0, 50), (40, 90)]);
        assert_eq!(s.after(&[0], Cut::Trim(End::Finish), 0)[0], (0, 50, 0));
    }

    #[test]
    fn a_ripple_leaves_what_lies_over_it_and_hides_nothing() {
        let mut s = overlapping();
        let after = s.after(&[0], Cut::Ripple(End::Finish), -10);
        assert_eq!(after, [(0, 90, 0), (40, 60, 0), (90, 140, 0), (160, 190, 0)]);
        let after = s.after(&[1], Cut::Ripple(End::Finish), -10);
        assert_eq!(after, [(0, 100, 0), (40, 50, 0), (100, 150, 0), (170, 200, 0)], "the first still ends at 100");
        s.is_open = true;
        assert_eq!(s.after(&[1], Cut::Ripple(End::Finish), -10)[2], (90, 140, 0));
    }

    #[test]
    fn a_slide_between_clips_does_not_touch_what_lies_over_it() {
        let mut s = scene(&[(0, 50), (50, 100), (60, 70), (100, 150)]);
        assert_eq!(s.after(&[1], Cut::Slide, 10), [(0, 60, 0), (60, 110, 0), (60, 70, 0), (110, 150, 10)]);
    }

    #[test]
    fn what_goes_away_or_comes_is_marked() {
        let s = scene(&[(0, 50), (60, 100), (100, 150)]);
        let project = s.store.project();
        let comp = project.comp(s.comp).unwrap();
        let marks = |i: usize, cut: Cut, by: i64| {
            let plan = plan(project, comp, &[s.layers[i]], (cut, Frame(by)), &|_| false);
            let traces = traces(&plan, cut);
            let shown = plan.iter().map(|b| b.preview(project.layer(b.layer).unwrap(), Fps::FPS_25, cut).span);
            let shown: Vec<_> = shown.map(|s| (s.start.0, s.end.0)).collect();
            let lost: Vec<_> = traces.lost.iter().map(|(_, s)| (s.start.0, s.end.0)).collect();
            (shown, lost, traces.was.iter().map(|(_, f)| f.0).collect::<Vec<_>>())
        };
        assert_eq!(marks(0, Cut::Trim(End::Finish), -10), (vec![(0, 40)], vec![(40, 50)], vec![50]));
        assert_eq!(marks(0, Cut::Trim(End::Finish), 5), (vec![(0, 50)], vec![(50, 55)], vec![50]));
        let rippled = marks(1, Cut::Ripple(End::Start), 15);
        assert_eq!(rippled, (vec![(60, 85), (85, 135)], vec![], vec![100]), "what comes after is shown where it goes");
        let slid = marks(1, Cut::Slide, -5);
        assert_eq!(slid, (vec![(55, 95), (100, 150)], vec![(95, 100)], vec![60, 100]));
    }

    #[test]
    fn a_ripple_takes_what_comes_after_with_it() {
        let mut s = scene(&[(0, 50), (60, 100), (100, 150)]);
        assert_eq!(s.after(&[0], Cut::Ripple(End::Finish), -10), [(0, 40, 0), (50, 90, 0), (90, 140, 0)]);
        assert_eq!(s.after(&[1], Cut::Ripple(End::Start), 15), [(0, 50, 0), (60, 85, 15), (85, 135, 0)]);
        assert_eq!(s.after(&[0, 1], Cut::Ripple(End::Finish), 10), [(0, 60, 0), (70, 120, 0), (120, 170, 0)]);
    }

    #[test]
    fn a_roll_moves_the_cut_between_two() {
        let mut s = scene(&[(0, 50), (60, 100), (100, 150)]);
        assert_eq!(s.after(&[1], Cut::Roll(End::Finish), 20), [(0, 50, 0), (60, 120, 0), (120, 150, 20)]);
        assert_eq!(s.after(&[1, 2], Cut::Roll(End::Finish), 500)[1..], [(60, 149, 0), (149, 650, 49)]);
        assert_eq!(s.after(&[0], Cut::Roll(End::Finish), 20)[0], (0, 60, 0), "nobody beside it: a plain trim");
    }

    #[test]
    fn a_slide_lets_the_neighbours_make_room() {
        let mut s = scene(&[(0, 50), (50, 100), (100, 150)]);
        assert_eq!(s.after(&[1], Cut::Slide, 10), [(0, 60, 0), (60, 110, 0), (110, 150, 10)]);
        assert_eq!(s.after(&[1], Cut::Slide, -500), [(0, 1, 0), (1, 51, 0), (51, 150, -49)]);
        let mut apart = scene(&[(0, 50), (60, 100), (110, 150)]);
        assert_eq!(apart.after(&[1], Cut::Slide, 500), [(0, 50, 0), (70, 110, 0), (110, 150, 0)]);
        assert_eq!(s.after(&[0, 1], Cut::Slide, 10), [(10, 60, 0), (60, 110, 0), (110, 150, 10)]);
    }

    #[test]
    fn a_slip_goes_as_far_as_the_source() {
        let mut s = scene(&[(0, 50)]);
        assert!(
            plan(
                s.store.project(),
                &s.store.project().comps().next().unwrap().clone(),
                &s.layers,
                (Cut::Slip, Frame(9)),
                &|_| false
            )
            .is_empty()
        );
        let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 4.0, has_sound: true };
        let comp = s.comp;
        s.layers = s
            .store
            .edit("film", Place::default(), |e| {
                let track = e.add_track(comp, None)?;
                let kind = LayerKind::Audio { media: e.add_media("a", "a", facts) };
                let layer = e.add_layer(comp, track, Span { start: Frame(0), end: Frame(50) }, kind, Name::Source)?;
                e.layer(layer)?.source_start = 1.0;
                Ok(vec![layer])
            })
            .unwrap();
        assert_eq!(s.after(&[0], Cut::Slip, 10), [(0, 50, 15)]);
        assert_eq!(s.after(&[0], Cut::Slip, 500), [(0, 50, 0)]);
        assert_eq!(s.after(&[0], Cut::Slip, -500), [(0, 50, 50)]);
    }

    /// Two seconds of film each, shown from frame 10 to 40 of their 50, one after the other. Then a solid.
    fn films() -> Scene {
        let mut s = scene(&[(0, 30), (30, 60), (60, 90)]);
        let facts = MediaFacts { kind: MediaKind::Video, size: [9, 9], fps: None, seconds: 2.0, has_sound: true };
        let done = s.store.edit("film", Place::default(), |e| {
            let media = e.add_media("a", "a", facts);
            for id in &s.layers[..2] {
                e.change_source(*id, LayerKind::Video { media })?;
                e.layer(*id)?.source_start = 0.4;
            }
            Ok(())
        });
        done.unwrap();
        s
    }

    #[test]
    fn a_clip_gets_no_longer_than_its_film() {
        let mut s = films();
        s.is_open = true;
        assert_eq!(s.after(&[1], Cut::Trim(End::Finish), 500)[1], (30, 70, 10));
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), -500)[1], (20, 60, 0));
        assert_eq!(s.after(&[1, 2], Cut::Trim(End::Finish), 500)[2], (60, 590, 0), "a solid goes on by itself");
        s.is_open = false;
        assert_eq!(s.after(&[0], Cut::Ripple(End::Finish), 500), [(0, 40, 10), (40, 70, 10), (70, 100, 0)]);
        assert_eq!(s.after(&[1], Cut::Ripple(End::Start), -500), [(0, 30, 10), (30, 70, 0), (70, 100, 0)]);
        assert_eq!(s.after(&[0], Cut::Roll(End::Finish), 25), [(0, 40, 10), (40, 60, 20), (60, 90, 0)]);
        assert_eq!(s.after(&[0], Cut::Roll(End::Finish), -25), [(0, 20, 10), (20, 60, 0), (60, 90, 0)]);
        assert_eq!(s.after(&[1], Cut::Slide, 25), [(0, 40, 10), (40, 70, 10), (70, 90, 10)]);
        assert_eq!(s.after(&[2], Cut::Slide, 25)[1], (30, 70, 10));
    }

    #[test]
    fn a_clip_that_is_too_long_already_can_only_get_shorter() {
        let mut s = films();
        let long = s.layers[1];
        s.store.edit("t", Place::default(), |e| e.layer(long).map(|l| l.span.end = Frame(85))).unwrap();
        s.is_open = true;
        assert_eq!(s.after(&[1], Cut::Trim(End::Finish), 20)[1], (30, 85, 10));
        assert_eq!(s.after(&[1], Cut::Trim(End::Finish), -5)[1], (30, 80, 10));
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), -20)[1], (20, 85, 0));
    }

    #[test]
    fn a_comp_in_a_comp_ends_too_and_half_a_frame_is_a_frame() {
        let mut s = films();
        let long = s.layers[1];
        let done = s.store.edit("t", Place::default(), |e| {
            let inner = e.add_comp(Name::Word("b".into()), [9, 9], Fps::new(24, 1).unwrap(), Frame(47));
            e.change_source(long, LayerKind::Comp { comp: inner })?;
            e.layer(long)?.source_start = 0.0;
            Ok(())
        });
        done.unwrap();
        s.is_open = true;
        // 47 of 24 a second are 48.96 of 25.
        assert_eq!(s.after(&[1], Cut::Trim(End::Finish), 500)[1], (30, 79, 0));
        assert_eq!(s.after(&[1], Cut::Trim(End::Start), -5)[1], (30, 60, 0));
    }

    #[test]
    fn only_the_ends_that_their_film_stops_are_told() {
        let s = films();
        let (project, comp) = (s.store.project(), s.store.project().comp(s.comp).unwrap());
        let told = |picked: &[usize], cut: Cut, by: i64| {
            let layers: Vec<_> = picked.iter().map(|i| s.layers[*i]).collect();
            let told = at_source_end(project, comp, &layers, (cut, Frame(by)), &|_| true);
            let number = |id: LayerId| s.layers.iter().position(|l| *l == id).unwrap();
            told.into_iter().map(|(l, end, at)| (number(l), end, at.0)).collect::<Vec<_>>()
        };
        assert_eq!(told(&[0, 1, 2], Cut::Trim(End::Finish), 10), [], "it just reaches it");
        assert_eq!(told(&[0, 1, 2], Cut::Trim(End::Finish), 11), [(0, End::Finish, 40), (1, End::Finish, 70)]);
        assert_eq!(told(&[0], Cut::Roll(End::Finish), 25), [(0, End::Finish, 40)]);
        assert_eq!(told(&[0], Cut::Roll(End::Finish), -25), [(1, End::Start, 20)]);
        assert_eq!(told(&[1], Cut::Ripple(End::Start), -25), [(1, End::Start, 30)], "the clip stays where it is");
        assert_eq!(told(&[1], Cut::Slide, 25), [(0, End::Finish, 40)]);
        assert_eq!(told(&[1], Cut::Trim(End::Finish), -5), []);
    }

    #[test]
    fn clips_never_end_up_over_each_other() {
        let spans = [(0, 7), (7, 9), (12, 20), (20, 21), (21, 40), (55, 60)];
        let mut s = scene(&spans);
        let cuts = [
            Cut::Trim(End::Start),
            Cut::Trim(End::Finish),
            Cut::Ripple(End::Start),
            Cut::Ripple(End::Finish),
            Cut::Roll(End::Start),
            Cut::Roll(End::Finish),
            Cut::Slide,
        ];
        for picked in 1..64_usize {
            let picked: Vec<_> = (0..6).filter(|i| picked & (1 << i) != 0).collect();
            for (cut, by) in cuts.iter().flat_map(|c| [-100, -3, 2, 4, 100].map(|by| (*c, by))) {
                let after = s.after(&picked, cut, by);
                let apart = after.windows(2).all(|w| w[0].1 <= w[1].0) && after.iter().all(|c| c.0 < c.1);
                assert!(apart, "{cut:?} {by} of {picked:?} gave {after:?}");
            }
        }
    }
}
