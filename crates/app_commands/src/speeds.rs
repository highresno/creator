//! What he does with the time of clips: in its row in the timeline and from commands. How the points lie is for
//! `ClipTime`, what it does to a clip for `Edit::set_clip_time`. Here is which clips and points follow, and what happens to
//! those after them on the track.

use crate::{App, TimelineTool};
use app_project::{ClipTime, Edit, EditError, FilmPlace, Layer, LayerId, Project, Thing, TrackId};
use app_time::Frame;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// A point in the time of a clip.
pub type TimePick = (LayerId, u32);

/// What of the time of a clip the pointer is on. Times are those of the clip: see `Layer::clip_time`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OnTime {
    Point(u32),
    /// On the line or beside it, in this stretch at this time.
    Line {
        stretch: usize,
        at: f64,
    },
    /// The number with the speed of a stretch.
    Speed(usize),
    /// Past its last point, and what makes it go on there.
    End,
    /// The number at the playhead.
    Field,
}

/// How long the source of a clip is in seconds. When nobody knows, as far as it is used.
fn film_of(project: &Project, layer: &Layer, now: &ClipTime) -> f64 {
    let used = || now.points().iter().map(|p| p.film).fold(0.0, f64::max);
    project.source_seconds(layer).filter(|s| *s > 0.0).unwrap_or_else(used)
}

/// A clip that is given another time: which, its time now, and how long its film is.
struct Timed<'a> {
    layer: &'a Layer,
    now: ClipTime,
    film: f64,
}

/// Where clips that get longer have room.
struct Room {
    /// What comes after is moved. Else it stops there, on an open track too: a track is always open while its rows are.
    ripple: bool,
    open: BTreeSet<TrackId>,
}

/// Gives these clips another time, from the first on. `None` = that one stays as it is.
fn change_times(
    e: &mut Edit<'_>,
    clips: &[LayerId],
    room: &Room,
    change: &dyn Fn(&Timed<'_>) -> Option<ClipTime>,
) -> Result<(), EditError> {
    let Some(comp) = clips.first().and_then(|l| e.project().comp_of(Thing::Layer(*l))).map(|c| c.id) else {
        return Ok(());
    };
    let begins = |l: &LayerId| e.project().layer(*l).map(|l| l.span.start);
    let mut clips = clips.to_vec();
    clips.sort_by_key(begins);
    e.keep_places(comp, &|t| room.open.contains(&t), |e| {
        clips.iter().try_for_each(|id| {
            let project = e.project();
            let comp = project.comp(comp).ok_or(EditError::Missing("the comp"))?;
            let layer = comp.layer(*id).ok_or(EditError::Missing("the layer"))?;
            let (now, before, is_open) = (layer.time_now(comp.fps), layer.span, room.open.contains(&layer.track));
            let film = film_of(project, layer, &now);
            let new = change(&Timed { layer, now: now.clone(), film });
            let Some(new) = new.filter(|new| *new != now) else { return Ok(()) };
            let others = || comp.layers().filter(|l| l.track == layer.track && l.id != *id);
            let after: Vec<_> = others().filter(|l| l.span.start >= before.end).map(|l| (l.id, l.span.start)).collect();
            let first = after.iter().map(|(_, start)| *start).min();
            let last = others().filter(|l| l.span.start < before.end).map(|l| l.span.end).max();
            e.set_clip_time(*id, &new, first.filter(|_| !room.ripple))?;
            let end = e.project().layer(*id).map_or(before.end, |l| l.span.end);
            let mut far = end - before.end;
            if !room.ripple || far == Frame(0) {
                return Ok(());
            }
            // On a closed track nothing comes to lie under what stays.
            if let Some((last, first)) = last.zip(first).filter(|_| !is_open) {
                far = far.max((last - first).min(Frame(0)));
            }
            after.iter().try_for_each(|(l, _)| e.move_layer(*l, far))
        })
    })
}

impl App {
    /// The picked clips that have a time of their own: films, sounds and comps.
    pub fn timed(&self) -> Vec<LayerId> {
        let has = |l: &LayerId| self.store.project().layer(*l).is_some_and(|l| l.kind.has_time());
        self.targets().into_iter().filter(has).collect()
    }

    /// The clips that follow when the time of this one is changed.
    fn timed_with(&self, layer: LayerId) -> Vec<LayerId> {
        let all = self.timed();
        match () {
            () if all.contains(&layer) => all,
            () if self.is_locked(Thing::Layer(layer)) => Vec::new(),
            () => vec![layer],
        }
    }

    /// The time of a clip with a point where he sees it begin and one where it ends, and how long its film is.
    pub fn time_of(&self, layer: LayerId) -> Option<(ClipTime, f64)> {
        let project = self.store.project();
        let layer = project.layer(layer).filter(|l| l.kind.has_time())?;
        let now = layer.time_now(project.fps_of(Thing::Layer(layer.id))?);
        let film = film_of(project, layer, &now);
        Some((now, film))
    }

    /// Those of the clips that are there on this frame, each with what its own time is then. Asked before anything is
    /// changed: with Ripple a clip may come to lie there because of another.
    fn times_at(&self, clips: &[LayerId], frame: f64) -> BTreeMap<LayerId, f64> {
        let project = self.store.project();
        let time = |id: &LayerId| {
            let (clip, fps) = (project.layer(*id)?, project.fps_of(Thing::Layer(*id))?);
            let is_there = frame >= clip.span.start.0 as f64 && frame < clip.span.end.0 as f64;
            is_there.then(|| (*id, clip.clip_time(frame, fps)))
        };
        clips.iter().filter_map(time).collect()
    }

    fn room_for_times(&self) -> Room {
        Room { ripple: self.session.timeline.tool == TimelineTool::Ripple, open: self.opened() }
    }

    fn give_times(
        &mut self,
        clips: &[LayerId],
        change: impl Fn(&Timed<'_>) -> Option<ClipTime>,
    ) -> Result<(), EditError> {
        let room = self.room_for_times();
        self.store.edit("step.clip_time", self.place(), |e| change_times(e, clips, &room, &change))
    }

    /// While he pulls: every change is counted from where it began.
    fn pull_times(
        &mut self,
        clips: &[LayerId],
        change: impl Fn(&Timed<'_>) -> Option<ClipTime>,
    ) -> Result<(), EditError> {
        let room = self.room_for_times();
        self.drag_as("step.clip_time", |e| change_times(e, clips, &room, &change))
    }

    // ---------- the points he has picked ----------

    /// The picked points of clips that can be changed, of those that are there.
    pub fn picked_times(&self) -> BTreeMap<LayerId, Vec<u32>> {
        let mut out: BTreeMap<LayerId, Vec<u32>> = BTreeMap::new();
        for (layer, id) in &self.session.timeline.times {
            let is_there = || self.time_of(*layer).is_some_and(|(now, _)| now.number(*id).is_some());
            let on = self.comp().is_some_and(|c| c.layer(*layer).is_some());
            if on && !self.is_locked(Thing::Layer(*layer)) && is_there() {
                out.entry(*layer).or_default().push(*id);
            }
        }
        out
    }

    /// Picks a point, with the clip it is on. The other clips stay picked when that is one of them.
    pub fn pick_time(&mut self, layer: LayerId, id: u32, more: bool) {
        let mut all = if more { std::mem::take(&mut self.session.timeline.times) } else { BTreeSet::new() };
        if !all.remove(&(layer, id)) {
            all.insert((layer, id));
        }
        let stay = more || self.session.picked.contains(&layer);
        let mut layers = if stay { self.session.picked.clone() } else { BTreeSet::new() };
        layers.insert(layer);
        self.pick(layers);
        self.session.active = Some(layer);
        self.session.timeline.times = all;
    }

    /// The stretches that follow when he changes the speed of this one: all picked ones when it is one of them, else the one
    /// with the same number on every picked clip. A stretch is picked when both its ends are.
    pub fn stretches_with(&self, layer: LayerId, stretch: usize) -> BTreeMap<LayerId, Vec<usize>> {
        let picked = &self.session.timeline.times;
        let of = |l: LayerId, is_wanted: &dyn Fn(usize, bool) -> bool| {
            let time = self.time_of(l).map(|(now, _)| now).unwrap_or_default();
            let is_picked = |i: usize| time.points().get(i).is_some_and(|p| picked.contains(&(l, p.id)));
            let own = time.stretches().enumerate().filter(|(_, s)| !s.is_jump()).map(|(i, _)| i);
            own.filter(|i| is_wanted(*i, is_picked(*i) && is_picked(i + 1))).collect::<Vec<_>>()
        };
        let is_picked = of(layer, &|i, both| i == stretch && both) == [stretch];
        let clips = if is_picked { self.picked_times().into_keys().collect() } else { self.timed_with(layer) };
        let all = clips.into_iter().map(|l| (l, of(l, &|i, both| if is_picked { both } else { i == stretch })));
        all.filter(|(_, found)| !found.is_empty()).collect()
    }

    // ---------- what he does in the row ----------

    /// He drags the number of a stretch, or types it when `drags` is false.
    pub fn set_speed(&mut self, layer: LayerId, stretch: usize, speed: f64, drags: bool) -> Result<(), EditError> {
        self.change_speeds(layer, stretch, drags, &|_| speed)
    }

    /// From the speed each of them has.
    fn change_speeds(
        &mut self,
        layer: LayerId,
        stretch: usize,
        drags: bool,
        speed: &dyn Fn(f64) -> f64,
    ) -> Result<(), EditError> {
        let all = self.stretches_with(layer, stretch);
        let clips: Vec<_> = all.keys().copied().collect();
        let project = std::sync::Arc::clone(self.store.project());
        let change = move |clip: &Timed<'_>| {
            let own = all.get(&clip.layer.id)?;
            let mut time = clip.now.clone();
            let wanted = |i: usize| speed(clip.now.stretch(i).map_or(1.0, |s| s.speed()));
            let turns = |i: &usize| time.stretch(*i).is_some_and(|s| s.film() * wanted(*i) < 0.0);
            if own.iter().any(turns)
                && let Some(fps) = project.fps_of(Thing::Layer(clip.layer.id))
            {
                // What is hidden behind the end would come out first.
                time = time.until(clip.layer.clip_time(clip.layer.span.end.0 as f64, fps));
            }
            Some(own.iter().fold(time, |time, i| time.with_speed(*i, wanted(*i), clip.film)))
        };
        if drags { self.pull_times(&clips, change) } else { self.give_times(&clips, change) }
    }

    /// He pulls a point, and with it all others that are picked: so far in time and in the film, in seconds.
    pub fn move_times(&mut self, layer: LayerId, id: u32, by: f64, film_by: f64) -> Result<(), EditError> {
        let mut picked = self.picked_times();
        if !picked.get(&layer).is_some_and(|own| own.contains(&id)) {
            picked = [(layer, vec![id])].into();
        }
        let is_one = picked.values().map(Vec::len).sum::<usize>() == 1;
        let clips: Vec<_> = picked.keys().copied().collect();
        self.pull_times(&clips, |clip| {
            let ids = picked.get(&clip.layer.id)?;
            let one = ids.first().filter(|_| is_one).and_then(|id| clip.now.number(*id));
            Some(match one.and_then(|i| Some((i, clip.now.points().get(i)?))) {
                Some((i, p)) => clip.now.pulled(i, p.at + by, p.film + film_by, clip.film),
                None => clip.now.moved(ids, by, film_by, clip.film),
            })
        })
    }

    /// A new point on the line at this time, on every picked clip that is there then. They are what is picked. When he
    /// pulls it, `far` = how far in time and in the film.
    pub fn add_times(&mut self, layer: LayerId, at: f64, far: Option<[f64; 2]>) -> Result<(), EditError> {
        let project = std::sync::Arc::clone(self.store.project());
        let fps = project.fps_of(Thing::Layer(layer)).ok_or(EditError::Missing("the layer"))?;
        let held = project.layer(layer).ok_or(EditError::Missing("the layer"))?;
        // Where the clip began stays, so this is the same while he pulls.
        let frame = held.frame_of(at, fps);
        let mut there = self.times_at(&self.timed_with(layer), frame);
        there.entry(layer).or_insert(at);
        let clips: Vec<_> = there.keys().copied().collect();
        let made = RefCell::new(BTreeSet::new());
        let change = |clip: &Timed<'_>| {
            let (new, i) = clip.now.with_point(*there.get(&clip.layer.id)?);
            let point = *new.points().get(i)?;
            made.borrow_mut().insert((clip.layer.id, point.id));
            Some(match far {
                Some([by, film_by]) => new.pulled(i, point.at + by, point.film + film_by, clip.film),
                None => new,
            })
        };
        if far.is_some() {
            self.pull_times(&clips, change)?
        } else {
            self.give_times(&clips, change)?
        }
        let made = made.into_inner();
        self.pick_row(layer);
        self.session.timeline.times = made;
        Ok(())
    }

    /// He pulls a new end out of the clip.
    pub fn pull_time_end(&mut self, layer: LayerId, by: f64, film_by: f64) -> Result<(), EditError> {
        let clips = self.timed_with(layer);
        self.pull_times(&clips, |clip| {
            let last = clip.now.points().last()?;
            Some(clip.now.and_to(last.at + by, last.film + film_by, clip.film))
        })
    }

    /// How soft the speed goes over at a point, and at all picked ones when it is one of them.
    pub fn soften(&mut self, layer: LayerId, id: u32, soft: f64) -> Result<(), EditError> {
        let mut picked = self.picked_times();
        if !picked.get(&layer).is_some_and(|own| own.contains(&id)) {
            picked = [(layer, vec![id])].into();
        }
        let clips: Vec<_> = picked.keys().copied().collect();
        self.pull_times(&clips, |clip| Some(clip.now.softer(picked.get(&clip.layer.id)?, soft)))
    }

    /// He typed where in the film the clip is at a point, or where it goes on to from its end: `-20 +5 -50`. What comes
    /// after the first number is where it goes on to, but between two points only the first counts.
    pub fn type_places(&mut self, layer: LayerId, on: OnTime, places: &[FilmPlace]) -> Result<(), EditError> {
        let Some((first, rest)) = places.split_first() else { return Ok(()) };
        let number = match on {
            OnTime::Point(id) => self.time_of(layer).and_then(|(now, _)| now.number(id)),
            _ => None,
        };
        let and_on = |time: ClipTime, more: &[FilmPlace], film| {
            more.iter().fold(time, |time, place| time.and_then(*place, film))
        };
        if on == OnTime::Field {
            return self.type_place_here(layer, *first);
        }
        let clips = self.timed_with(layer);
        self.give_times(&clips, |clip| {
            let Some(i) = number else { return Some(and_on(clip.now.clone(), places, clip.film)) };
            let is_last = i + 1 == clip.now.points().len();
            let new = (i < clip.now.points().len()).then(|| clip.now.with_place(i, *first, clip.film))?;
            Some(if is_last { and_on(new, rest, clip.film) } else { new })
        })
    }

    /// He typed the moment of the film at the playhead: there is a point there then.
    fn type_place_here(&mut self, layer: LayerId, place: FilmPlace) -> Result<(), EditError> {
        let there = self.times_at(&self.timed_with(layer), self.session.frame.0 as f64);
        let clips: Vec<_> = there.keys().copied().collect();
        self.give_times(&clips, |clip| {
            let (new, i) = clip.now.with_point(*there.get(&clip.layer.id)?);
            let to = match place {
                FilmPlace::By(by) => FilmPlace::To(new.points().get(i)?.film + by),
                to @ FilmPlace::To(_) => to,
            };
            Some(new.with_place(i, to, clip.film))
        })
    }

    // ---------- what commands do ----------

    /// What a command about the time works on: where the pointer is in the row, else the playhead on the active clip.
    pub fn held_time(&self) -> Option<(LayerId, OnTime)> {
        if let Some((layer, on)) = self.session.pointed.time {
            let is_there = self.comp().is_some_and(|c| c.layer(layer).is_some());
            return (is_there && !self.is_locked(Thing::Layer(layer))).then_some((layer, on));
        }
        let all = self.timed();
        let layer = self.session.active.filter(|a| all.contains(a)).or(all.first().copied())?;
        let project = self.store.project();
        let (clip, fps) = (project.layer(layer)?, project.fps_of(Thing::Layer(layer))?);
        let frame = self.session.frame;
        let frame = if clip.span.contains(frame) { frame } else { clip.span.start };
        let at = clip.clip_time(frame.0 as f64, fps);
        Some((layer, OnTime::Line { stretch: clip.time_now(fps).stretch_at(at), at }))
    }

    /// The stretch a command works on.
    pub fn held_stretch(&self) -> Option<(LayerId, usize)> {
        let (layer, on) = self.held_time()?;
        let (now, _) = self.time_of(layer)?;
        let last = now.points().len().checked_sub(2)?;
        let stretch = match on {
            OnTime::Line { stretch, .. } | OnTime::Speed(stretch) => stretch,
            OnTime::Point(id) => now.number(id)?,
            OnTime::End | OnTime::Field => last,
        };
        Some((layer, stretch.min(last)))
    }

    /// The other way through the film, each as fast as before.
    pub(crate) fn turn_time(&mut self) -> Result<(), EditError> {
        let Some((layer, stretch)) = self.held_stretch() else { return Ok(()) };
        self.change_speeds(layer, stretch, false, &|speed| if speed == 0.0 { -1.0 } else { -speed })
    }

    /// Whether the stretch a command works on is skipped, and whether it can be.
    pub(crate) fn held_jump(&self) -> Option<[bool; 2]> {
        let (layer, i) = self.held_stretch()?;
        let (now, _) = self.time_of(layer)?;
        Some([now.stretch(i)?.is_jump(), now.can_jump(i)])
    }

    /// The film goes there at once, or it is played on the way.
    pub(crate) fn turn_jump(&mut self, jumps: bool) -> Result<(), EditError> {
        let Some((layer, i)) = self.held_stretch() else { return Ok(()) };
        let clips = self.timed_with(layer);
        self.give_times(&clips, |clip| Some(if jumps { clip.now.jumping(i) } else { clip.now.playing(i) }))
    }

    /// The clips that are there where a command freezes, each with its time then.
    fn freezes_at(&self) -> Option<BTreeMap<LayerId, f64>> {
        let (layer, on) = self.held_time()?;
        let project = self.store.project();
        let (clip, fps) = (project.layer(layer)?, project.fps_of(Thing::Layer(layer))?);
        let at = match on {
            _ if self.session.pointed.time.is_none() => None,
            OnTime::Line { at, .. } => Some(at),
            OnTime::Point(id) => clip.time_now(fps).points().iter().find(|p| p.id == id).map(|p| p.at),
            _ => None,
        };
        let frame = at.map_or(self.session.frame.0 as f64, |at| clip.frame_of(at, fps));
        Some(self.times_at(&self.timed_with(layer), frame)).filter(|there| !there.is_empty())
    }

    pub(crate) fn can_freeze(&self) -> bool {
        self.freezes_at().is_some()
    }

    /// The picture stands still there for two seconds, and then the film goes on.
    pub(crate) fn freeze_time(&mut self) -> Result<(), EditError> {
        const LONG: f64 = 2.0;
        let Some(there) = self.freezes_at() else { return Ok(()) };
        let clips: Vec<_> = there.keys().copied().collect();
        self.give_times(&clips, |clip| Some(clip.now.frozen(*there.get(&clip.layer.id)?, LONG)))
    }

    /// The clips that commands about a whole clip work on.
    fn held_clips(&self) -> Vec<LayerId> {
        match self.session.pointed.time {
            Some((layer, _)) => self.timed_with(layer),
            None => self.timed(),
        }
    }

    pub(crate) fn has_other_time(&self) -> bool {
        let is_other = |l: &LayerId| self.store.project().layer(*l).is_some_and(|l| !l.time.is_plain());
        self.held_clips().iter().any(is_other)
    }

    /// As it was filmed, from the first moment that is in the clip to the last.
    pub(crate) fn reset_time(&mut self) -> Result<(), EditError> {
        let clips = self.held_clips();
        self.give_times(&clips, |clip| {
            let films = || clip.now.points().iter().map(|p| p.film);
            let (first, last) = (films().fold(f64::INFINITY, f64::min), films().fold(f64::NEG_INFINITY, f64::max));
            let [begins, ends] = clip.now.ends();
            let long = if last - first > 1e-6 { last - first } else { ends - begins };
            Some(clip.now.as_filmed([begins, begins + long], [first, first + long]))
        })
    }

    /// Backspace: a speed is as it was filmed again, and beside the numbers the whole clip is.
    pub(crate) fn reset_pointed_time(&mut self, layer: LayerId, on: OnTime) -> Result<(), EditError> {
        match on {
            OnTime::Speed(stretch) => self.set_speed(layer, stretch, 1.0, false),
            _ => self.reset_time(),
        }
    }

    /// Picked points that can go: the first of a clip can not.
    pub(crate) fn times_to_delete(&self) -> BTreeMap<LayerId, Vec<u32>> {
        let mut all = self.picked_times();
        for (layer, ids) in &mut all {
            let first = self.time_of(*layer).and_then(|(now, _)| Some(now.points().first()?.id));
            ids.retain(|id| Some(*id) != first);
        }
        all.retain(|_, ids| !ids.is_empty());
        all
    }

    pub(crate) fn delete_times(&mut self) -> Result<(), EditError> {
        let gone = self.times_to_delete();
        let clips: Vec<_> = gone.keys().copied().collect();
        self.give_times(&clips, |clip| Some(clip.now.without(gone.get(&clip.layer.id)?)))?;
        self.session.timeline.times.clear();
        Ok(())
    }
}
