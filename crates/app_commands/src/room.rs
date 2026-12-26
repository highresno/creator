//! Where clips can go. What he drags goes anywhere but onto a locked track: on an open track it lies over the others, on
//! a closed one it cuts what is under it. What a key steps, copies or pastes finds a place where nothing is in its way.

use crate::mode::OPEN_MOST;
use crate::{App, Mode, Notice};
use app_project::{Comp, CompId, CopyTo, Edit, EditError, Laid, Lands, LayerId, Project, Span, Thing, TrackId};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};

/// How far clips go: in time, and how many tracks up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shift {
    pub by: Frame,
    pub up: i64,
}

/// A clip and where it is now. The track is counted from below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    pub layer: LayerId,
    pub row: i64,
    pub span: Span,
}

/// Where these clips are, those that are there.
pub fn clips_of(comp: &Comp, layers: &[LayerId]) -> Vec<Clip> {
    let row = |track: TrackId| comp.tracks.iter().position(|t| t.id == track).and_then(|i| i64::try_from(i).ok());
    let clip = |l: &LayerId| {
        let layer = comp.layer(*l)?;
        Some(Clip { layer: layer.id, row: row(layer.track)?, span: layer.span })
    };
    layers.iter().filter_map(clip).collect()
}

/// Is the track open? See [`App::is_open`].
pub type IsOpen<'a> = &'a dyn Fn(TrackId) -> bool;

/// Can they lie there without covering another clip that he does not see? `moving` leave their own place, so those are
/// not in the way. Above the top track there is always room: new tracks are made.
pub fn fits(comp: &Comp, clips: &[Clip], shift: Shift, moving: &[LayerId], open: IsOpen<'_>) -> bool {
    can_go(comp, clips, shift) && !clips.iter().any(|clip| is_shut(comp, clip, shift, moving, open))
}

/// No track under the lowest, and not onto a locked one.
fn can_go(comp: &Comp, clips: &[Clip], shift: Shift) -> bool {
    clips.iter().all(|clip| clip.row + shift.up >= 0 && track_on(comp, clip, shift).is_none_or(|t| !t.locked))
}

fn track_on<'a>(comp: &'a Comp, clip: &Clip, shift: Shift) -> Option<&'a app_project::Track> {
    usize::try_from(clip.row + shift.up).ok().and_then(|row| comp.tracks.get(row))
}

/// Is another clip in the way there? Those it lies over already are not, as long as it stays on its track.
fn is_shut(comp: &Comp, clip: &Clip, shift: Shift, moving: &[LayerId], open: IsOpen<'_>) -> bool {
    let Some(track) = track_on(comp, clip, shift).filter(|t| !open(t.id)) else { return false };
    let span = clip.span.moved(shift.by);
    let stays = shift.up == 0 && moving.contains(&clip.layer);
    let is_met = |span: Span| stays && span.overlaps(clip.span);
    let mut others = comp.layers().filter(|l| l.track == track.id && !moving.contains(&l.id));
    others.any(|l| l.span.overlaps(span) && !is_met(l.span))
}

/// The first place at or after `from` tracks up where all of them fit together.
fn first_room(comp: &Comp, clips: &[Clip], by: Frame, from: i64) -> Shift {
    let ups = from..from + i64::try_from(comp.tracks.len()).unwrap_or(0) + 1;
    let place = |up| Shift { by, up };
    ups.map(place)
        .find(|s| fits(comp, clips, *s, &[], &|_| false))
        .unwrap_or(place(i64::try_from(comp.tracks.len()).unwrap_or(0)))
}

/// The track on a row; those that are missing up to there are made.
pub(crate) fn track_at(e: &mut Edit<'_>, comp: app_project::CompId, row: i64) -> Result<TrackId, EditError> {
    let row = usize::try_from(row).map_err(|_| EditError::Missing("a track there"))?;
    loop {
        if let Some(track) = e.comp(comp)?.tracks.get(row) {
            return Ok(track.id);
        }
        e.add_track(comp, None)?;
    }
}

/// How far the picked clips can be stepped: in time as far as they fit, to another track the nearest with room.
pub fn step(app: &App, by: i64, up: i64) -> Option<Shift> {
    let (comp, targets) = (app.comp()?, app.targets());
    let clips = clips_of(comp, &targets);
    if clips.is_empty() {
        return None;
    }
    let ways: Vec<Shift> = if up == 0 {
        (1..=by.abs()).rev().map(|n| Shift { by: Frame(n * by.signum()), up: 0 }).collect()
    } else {
        let most = i64::try_from(comp.tracks.len()).unwrap_or(0) + 1;
        (1..=most).map(|n| Shift { by: Frame(0), up: n * up.signum() }).collect()
    };
    ways.into_iter().find(|s| fits(comp, &clips, *s, &targets, &|t| app.is_open(t)))
}

/// Moves clips. `lands` = what they do with the others there. What hung on
/// one that goes away stays as it is at `frame`.
pub fn put(
    e: &mut Edit<'_>,
    comp: CompId,
    clips: &[Clip],
    shift: Shift,
    lands: &dyn Fn(TrackId) -> Lands,
    frame: Frame,
) -> Result<(), EditError> {
    let before = e.project().comp(comp).cloned().ok_or(EditError::Missing("the comp"))?;
    for clip in clips {
        e.move_layer(clip.layer, shift.by)?;
        if shift.up != 0 {
            let track = track_at(e, comp, clip.row + shift.up)?;
            e.layer(clip.layer)?.track = track;
        }
    }
    let is_moved = |l: &LayerId| clips.iter().any(|c| c.layer == *l);
    let laid: Vec<Laid> = before.draw_order().iter().map(|l| l.id).filter(is_moved).map(|l| (l, None)).collect();
    e.lay(&before, &laid, lands, frame)
}

/// The copies of `clips`, laid as `lands` says. The first of them at the back.
fn lay_copies(
    e: &mut Edit<'_>,
    before: &Comp,
    clips: &[Clip],
    made: &[LayerId],
    lands: &dyn Fn(TrackId) -> Lands,
    frame: Frame,
) -> Result<(), EditError> {
    let of = |l: LayerId| clips.iter().zip(made).find(|(c, _)| c.layer == l).map(|(_, new)| (*new, Some(l)));
    let laid: Vec<Laid> = before.draw_order().iter().filter_map(|l| of(l.id)).collect();
    e.lay(before, &laid, lands, frame)
}

/// Copies of clips from this or an earlier state of the project. A copy that has a number gets a number of its own.
fn copy(
    e: &mut Edit<'_>,
    from: &Project,
    comp: CompId,
    clips: &[Clip],
    shift: Shift,
) -> Result<Vec<LayerId>, EditError> {
    let copies = places(e, comp, clips, shift)?;
    let made = e.paste_layers(from, comp, &copies)?;
    give_numbers(e, comp, &made)?;
    Ok(made)
}

fn places(e: &mut Edit<'_>, comp: CompId, clips: &[Clip], shift: Shift) -> Result<Vec<CopyTo>, EditError> {
    let mut to = |c: &Clip| Ok(CopyTo { layer: c.layer, track: track_at(e, comp, c.row + shift.up)?, by: shift.by });
    clips.iter().map(&mut to).collect()
}

/// The clips he cut, put in for the first time: they are themselves again, with all that hung on them.
fn bring_back(
    e: &mut Edit<'_>,
    [before, after]: [&Project; 2],
    comp: CompId,
    clips: &[Clip],
    shift: Shift,
) -> Result<Vec<LayerId>, EditError> {
    let to = places(e, comp, clips, shift)?;
    let made = e.bring_back_layers(before, after, comp, &to)?;
    let is_taken = |id: &LayerId| {
        let name = e.project().layer(*id).map(|l| &l.name);
        let mut others = e.project().comp(comp).into_iter().flat_map(|c| c.layers()).filter(|l| l.id != *id);
        others.any(|l| Some(&l.name) == name)
    };
    let taken: Vec<_> = made.iter().copied().filter(is_taken).collect();
    give_numbers(e, comp, &taken)?;
    Ok(made)
}

/// No two are called the same, unless they follow the same file.
fn give_numbers(e: &mut Edit<'_>, comp: CompId, made: &[LayerId]) -> Result<(), EditError> {
    for layer in made {
        let home = e.project().comp(comp).cloned().ok_or(EditError::Missing("the comp"))?;
        let others = home.layers().filter(|l| l.id != *layer).map(|l| &l.name);
        if let Some(name) = home.layer(*layer).map(|l| l.name.of_copy(others)) {
            e.layer(*layer)?.name = name;
        }
    }
    Ok(())
}

impl App {
    /// He sees a row for each layer on this track, and there they may lie over each other.
    pub fn is_open(&self, track: TrackId) -> bool {
        let few = || {
            let on = self.comp().map_or(0, |c| c.layers().filter(|l| l.track == track).count());
            self.mode() == Mode::Composite && !self.session.timeline.stay_closed && on <= OPEN_MOST
        };
        self.session.timeline.open.get(&track).copied().unwrap_or_else(few)
    }

    /// Shows a row for each layer on these tracks, or all of them on one. It changes nothing in the project.
    pub fn open_tracks(&mut self, tracks: &[TrackId], open: bool) {
        self.session.timeline.open.extend(tracks.iter().map(|t| (*t, open)));
    }

    /// The same for the track of an arrow he clicks: all picked ones when it is one of them.
    pub fn toggle_open(&mut self, track: TrackId) {
        self.open_tracks(&self.tracks_with(track), !self.is_open(track));
    }

    /// Which tracks are open from the start is decided once, when he first sees them: none folds up or opens under his
    /// hands because of what he puts on it or takes away.
    pub fn settle_tracks(&mut self) {
        if self.mode() != Mode::Composite || self.store.is_dragging() {
            return;
        }
        let known = &self.session.timeline.open;
        let tracks = self.comp().into_iter().flat_map(|c| &c.tracks).map(|t| t.id);
        let new: Vec<_> = tracks.filter(|t| !known.contains_key(t)).map(|t| (t, self.is_open(t))).collect();
        self.session.timeline.open.extend(new);
    }

    /// The open tracks now, for a change that must not ask again on the way.
    pub(crate) fn opened(&self) -> BTreeSet<TrackId> {
        let tracks = self.comp().into_iter().flat_map(|c| &c.tracks).map(|t| t.id);
        tracks.filter(|t| self.is_open(*t)).collect()
    }

    /// The clips follow the pointer: `to` is counted from where they were when the drag began, `last` is where they
    /// are now. They stop only at a locked track: then they go on in time on the track they are on.
    /// Gives back where they are after it.
    pub fn move_clips(&mut self, layers: &[LayerId], to: Shift, last: Shift) -> Result<Shift, EditError> {
        if !self.store.is_dragging() {
            if to == Shift::default() {
                return Ok(to);
            }
            self.settle_tracks();
            self.store.begin_drag("step.move_layers", self.place())?;
        }
        let (comp, open, frame) = (self.session.comp, self.opened(), self.session.frame);
        self.store.drag(|e| {
            let id = comp.ok_or(EditError::Missing("the comp"))?;
            let home = e.project().comp(id).cloned().ok_or(EditError::Missing("the comp"))?;
            let clips = clips_of(&home, layers);
            let shift = nearest(&home, &clips, to, last);
            if shift != Shift::default() {
                put(e, id, &clips, shift, &|t| dropped_on(&open, t), frame)?;
            }
            Ok(shift)
        })
    }

    /// Where copies of these would land: the same rule as moving.
    pub fn room_for_copies(&self, layers: &[LayerId], to: Shift, last: Shift) -> Shift {
        self.comp().map_or(last, |comp| nearest(comp, &clips_of(comp, layers), to, last))
    }

    /// The locked tracks that keep these from going where he wants them.
    pub fn stops(&self, clips: &[Clip], to: Shift) -> BTreeSet<Thing> {
        let Some(comp) = self.comp() else { return BTreeSet::new() };
        let on = clips.iter().filter_map(|c| track_on(comp, c, to));
        on.filter(|t| t.locked).map(|t| Thing::Track(t.id)).collect()
    }

    /// Copies clips to where he let go of them and picks the copies.
    pub fn copy_clips(&mut self, layers: &[LayerId], to: Shift) -> Result<(), EditError> {
        let Some(comp) = self.comp().cloned() else { return Ok(()) };
        let clips = clips_of(&comp, layers);
        if !can_go(&comp, &clips, to) {
            return Ok(());
        }
        let (from, open, frame) = (std::sync::Arc::clone(self.store.project()), self.opened(), self.session.frame);
        let made = self.store.edit("step.copy_layers", self.place(), |e| {
            let made = copy(e, &from, comp.id, &clips, to)?;
            lay_copies(e, &comp, &clips, &made, &|t| dropped_on(&open, t), frame)?;
            Ok(made)
        })?;
        self.pick_new(made);
        Ok(())
    }

    /// Copies on the first tracks above with room.
    pub fn duplicate_clips(&mut self) -> Result<(), EditError> {
        let targets = self.targets();
        let Some(to) = self.comp().map(|c| first_room(c, &clips_of(c, &targets), Frame(0), 1)) else { return Ok(()) };
        self.copy_clips(&targets, to)
    }

    /// One on each line.
    pub(crate) fn names_of(&self, things: impl IntoIterator<Item = Thing>) -> String {
        let one = |t| app_labels::thing(self.store.project(), t).replace(['\n', '\r'], " ");
        things.into_iter().map(one).collect::<Vec<_>>().join("\n")
    }

    /// Nothing on the screen changes when he copies, so he is told.
    pub(crate) fn say_copied(&mut self) {
        let names: Vec<_> = self.copied_names.iter().flat_map(|n| n.lines()).map(str::to_owned).collect();
        self.notices.push(Notice::of_all("message.copied", "message.items_copied", &names));
    }

    pub(crate) fn copy_picked(&mut self) {
        let project = std::sync::Arc::clone(self.store.project());
        self.copied_clips =
            Some(crate::timeline::CopiedClips { store: self.store.id(), project, layers: self.targets(), cut: None });
        self.copied_keys = None;
        self.copied_names = Some(self.names_of(self.targets().into_iter().map(Thing::Layer)));
    }

    /// The copied clips that can be put in the open comp.
    pub(crate) fn can_paste(&self) -> Vec<Clip> {
        let (Some(comp), Some(copied)) = (self.session.comp, self.copied_clips.as_ref()) else { return Vec::new() };
        if !copied.is_of(&self.store) {
            return Vec::new();
        }
        self.clips_in(&copied.project, comp, &copied.layers)
    }

    /// Those of the copied layers that `comp` can show, where they lie in the project they are copied from.
    fn clips_in(&self, from: &Project, comp: CompId, layers: &[LayerId]) -> Vec<Clip> {
        let now = self.store.project();
        let mut out = Vec::new();
        let mut by_home: BTreeMap<_, Vec<LayerId>> = BTreeMap::new();
        for layer in layers {
            let Some(home) = from.comp_of(app_project::Thing::Layer(*layer)) else { continue };
            if from.layer(*layer).is_some_and(|l| now.can_show(comp, &l.kind)) {
                by_home.entry(home.id).or_default().push(*layer);
            }
        }
        for (home, layers) in by_home {
            out.extend(from.comp(home).map(|c| clips_of(c, &layers)).into_iter().flatten());
        }
        out
    }

    /// The first one lands at the playhead, all on the tracks they came from or together on the first ones with room.
    pub(crate) fn paste_clips(&mut self) -> Result<(), EditError> {
        let (Some(comp), Some(copied)) = (self.comp().cloned(), self.copied_clips.clone()) else { return Ok(()) };
        // From a comp with another rate they come as long as they are there, in seconds.
        let mut from = copied.project;
        let homes: BTreeSet<_> =
            copied.layers.iter().filter_map(|l| from.comp_of(Thing::Layer(*l))).map(|c| c.id).collect();
        for home in homes {
            if from.comp(home).is_some_and(|c| c.fps != comp.fps) {
                from = std::sync::Arc::new(from.with_rate(home, comp.fps)?);
            }
        }
        let clips = self.clips_in(&from, comp.id, &copied.layers);
        let first = clips.iter().map(|c| c.span.start).min().unwrap_or_default();
        let shift = first_room(&comp, &clips, self.session.frame - first, 0);
        let made = self.store.edit("layer.paste", self.place(), |e| match &copied.cut {
            Some(cut) if e.can_come_back(&from, comp.id, &copied.layers) => {
                bring_back(e, [&from, cut], comp.id, &clips, shift)
            }
            _ => copy(e, &from, comp.id, &clips, shift),
        })?;
        self.pick_new(made);
        Ok(())
    }
}

/// On an open track he sees that they lie over each other. On a closed one nothing may be hidden without him knowing.
fn dropped_on(open: &BTreeSet<TrackId>, track: TrackId) -> Lands {
    if open.contains(&track) { Lands::Over } else { Lands::Cuts }
}

/// Where there was room for them.
pub(crate) fn stepped_on(open: &BTreeSet<TrackId>, track: TrackId) -> Lands {
    if open.contains(&track) { Lands::Over } else { Lands::Beside }
}

/// Where a locked track is in the way they stay on the tracks they are on.
fn nearest(comp: &Comp, clips: &[Clip], to: Shift, last: Shift) -> Shift {
    let beside = Shift { up: last.up, ..to };
    [to, beside].into_iter().find(|s| can_go(comp, clips, *s)).unwrap_or(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use app_project::Name;

    /// Solids from and to these frames, each on the track with this number.
    pub(crate) fn clips(spans: &[(usize, i64, i64)]) -> (App, Vec<LayerId>) {
        let (mut app, registry) = (App::default(), Registry::default());
        // Tracks are closed there.
        app.set_mode(Mode::Edit);
        registry.run("comp.new", &mut app).unwrap();
        let comp = app.session.comp.unwrap();
        let made = app.store.edit("setup", app.place(), |e| {
            let add = |(row, start, end): &(usize, i64, i64)| {
                let track = track_at(e, comp, i64::try_from(*row).unwrap())?;
                let span = Span { start: Frame(*start), end: Frame(*end) };
                e.add_layer(comp, track, span, app_project::LayerKind::Solid, Name::next("solid", std::iter::empty()))
            };
            spans.iter().map(add).collect::<Result<Vec<_>, _>>()
        });
        (app, made.unwrap())
    }

    fn places(app: &App) -> Vec<(i64, i64)> {
        let comp = app.comp().unwrap();
        let all: Vec<_> = comp.layers().map(|l| l.id).collect();
        clips_of(comp, &all).iter().map(|c| (c.row, c.span.start.0)).collect()
    }

    /// Each track from the lowest, and the clips on it from the back.
    fn read(app: &App) -> Vec<Vec<(i64, i64)>> {
        let comp = app.comp().unwrap();
        let on = |t: TrackId| comp.stack(t).iter().map(|l| (l.span.start.0, l.span.end.0)).collect();
        comp.tracks.iter().map(|t| on(t.id)).collect()
    }

    #[test]
    fn a_dragged_clip_cuts_what_is_under_it_and_one_undo_brings_it_back() {
        let (mut app, all) = clips(&[(0, 0, 50), (0, 60, 80), (1, 0, 80)]);
        let (picked, mut last, before) = ([all[0]], Shift::default(), app.store.project().clone());
        let mut go = |app: &mut App, by, up| {
            last = app.move_clips(&picked, Shift { by: Frame(by), up }, last).unwrap();
            read(app)
        };
        assert_eq!(go(&mut app, 4, 0)[0], [(4, 54), (60, 80)]);
        assert_eq!(go(&mut app, 20, 0)[0], [(20, 70), (70, 80)]);
        assert_eq!(go(&mut app, 40, 0)[0], [(40, 90)], "all of it is under");
        assert_eq!(go(&mut app, 4, 0)[0], [(4, 54), (60, 80)], "back on the way: nothing was lost");
        assert_eq!(go(&mut app, 10, 1), [vec![(60, 80)], vec![(0, 10), (10, 60), (60, 80)]]);
        assert_eq!(go(&mut app, 0, 2)[2], [(0, 50)], "a new track");
        assert_eq!(go(&mut app, 0, -1)[2], [(0, 50)], "there is nothing under the lowest");
        app.store.end_drag().unwrap();
        app.store.undo();
        assert!(app.store.project().same_content(&before));
    }

    #[test]
    fn a_track_does_not_open_or_close_under_his_hands() {
        let many: Vec<_> = (0..13).map(|n| (0, 20 * n, 20 * n + 10)).collect();
        let (mut app, all) = clips(&many);
        app.set_mode(Mode::Composite);
        let track = app.comp().unwrap().tracks[0].id;
        // Right over the next one: twelve are left, and it still cuts.
        let to = Shift { by: Frame(20), up: 0 };
        let last = app.move_clips(&all[..1], to, Shift::default()).unwrap();
        app.move_clips(&all[..1], to, last).unwrap();
        assert_eq!(read(&app)[0].len(), 12);
        app.store.end_drag().unwrap();
        app.settle_tracks();
        assert!(!app.is_open(track));
        // Twelve that are open from the start stay so when one more comes.
        let (mut app, all) = clips(&many[1..]);
        app.set_mode(Mode::Composite);
        app.settle_tracks();
        app.split_clips(&all[..1], Frame(25)).unwrap();
        app.settle_tracks();
        let track = app.comp().unwrap().tracks[0].id;
        assert!(read(&app)[0].len() == 13 && app.is_open(track));
    }

    #[test]
    fn what_hung_on_a_clip_that_is_cut_away_stays_where_it_is_now() {
        let (mut app, all) = clips(&[(0, 0, 50), (0, 100, 120), (1, 0, 150)]);
        let (parent, child) = (all[1], all[2]);
        let place = |layer| app_project::Address::layer(layer, "position");
        let at = |x: f64| app_project::Value::Pair([x, 0.0]);
        let made = app.store.edit("setup", app_project::Place::default(), |e| {
            e.add_key(&place(parent), Frame(0))?;
            e.set_key(&place(parent), Frame(0), &at(0.0))?;
            e.set_key(&place(parent), Frame(110), &at(300.0))?;
            e.set_parent(child, Some(parent), Frame(110))
        });
        made.unwrap();
        app.go_to(Frame(110));
        let seen = |app: &App| {
            let moment = app_project::Moment::new(app.session.comp.unwrap(), Frame(110));
            app_project::Eval::new(app.store.project()).layer_matrix(child, moment)
        };
        let before = seen(&app);
        app.move_clips(&all[..1], Shift { by: Frame(90), up: 0 }, Shift::default()).unwrap();
        app.store.end_drag().unwrap();
        assert!(app.store.project().layer(parent).is_none());
        assert_eq!(seen(&app), before);
    }

    #[test]
    fn on_an_open_track_clips_lie_over_each_other() {
        let (mut app, all) = clips(&[(0, 0, 50), (0, 60, 80), (1, 0, 80)]);
        let tracks: Vec<_> = app.comp().unwrap().tracks.iter().map(|t| t.id).collect();
        app.open_tracks(&tracks[..1], true);
        let drop = |app: &mut App, layer: usize, by, up| {
            app.move_clips(&[all[layer]], Shift { by: Frame(by), up }, Shift::default()).unwrap();
            app.store.end_drag().unwrap();
            read(app)
        };
        assert_eq!(drop(&mut app, 1, -65, 0)[0], [(0, 50), (-5, 15)], "it stays in front");
        assert_eq!(drop(&mut app, 2, 0, -1)[0], [(0, 50), (-5, 15), (0, 80)], "what comes lies over them all");
        assert_eq!(drop(&mut app, 0, 0, 1), [vec![(-5, 15), (0, 80)], vec![(0, 50)]]);
        app.open_tracks(&tracks[..1], false);
        assert_eq!(read(&app)[0], [(-5, 15), (0, 80)], "closing cuts nothing");
    }

    #[test]
    fn a_copy_cuts_what_it_is_let_go_on_and_lies_right_over_its_own_on_an_open_track() {
        let (mut app, all) = clips(&[(0, 0, 50), (0, 60, 80)]);
        app.copy_clips(&all[..1], Shift { by: Frame(40), up: 0 }).unwrap();
        assert_eq!(read(&app)[0], [(0, 40), (40, 90)]);
        app.store.undo();
        let track = app.comp().unwrap().tracks[0].id;
        app.open_tracks(&[track], true);
        app.copy_clips(&all[..1], Shift { by: Frame(40), up: 0 }).unwrap();
        assert_eq!(read(&app)[0], [(0, 50), (40, 90), (60, 80)]);
    }

    #[test]
    fn a_locked_track_is_in_the_way() {
        let (mut app, all) = clips(&[(0, 0, 50), (1, 0, 80)]);
        let high = app.comp().unwrap().tracks[1].id;
        app.toggle_track(high, crate::Switch::Locked).unwrap();
        let to = Shift { by: Frame(5), up: 1 };
        let went = app.move_clips(&all[..1], to, Shift::default()).unwrap();
        assert_eq!((went, read(&app)), (Shift { by: Frame(5), up: 0 }, vec![vec![(5, 55)], vec![(0, 80)]]));
        let clip = clips_of(app.comp().unwrap(), &all[..1])[0];
        assert_eq!(app.stops(&[clip], to).into_iter().collect::<Vec<_>>(), [Thing::Track(high)]);
    }

    #[test]
    fn a_key_steps_a_clip_only_where_there_is_room() {
        let (mut app, all) = clips(&[(0, 0, 50), (0, 52, 80), (1, 0, 80)]);
        app.pick([all[0]]);
        assert_eq!(step(&app, 5, 0), Some(Shift { by: Frame(2), up: 0 }));
        assert_eq!(step(&app, 0, 1), Some(Shift { by: Frame(0), up: 2 }));
        let tracks: Vec<_> = app.comp().unwrap().tracks.iter().map(|t| t.id).collect();
        app.open_tracks(&tracks, true);
        assert_eq!(step(&app, 5, 0), Some(Shift { by: Frame(5), up: 0 }));
        assert_eq!(step(&app, 0, 1), Some(Shift { by: Frame(0), up: 1 }));
        app.move_clips(&all[..1], Shift { by: Frame(10), up: 0 }, Shift::default()).unwrap();
        app.store.end_drag().unwrap();
        app.open_tracks(&tracks, false);
        assert_eq!(step(&app, 5, 0), Some(Shift { by: Frame(5), up: 0 }), "it lies over that one already");
    }

    #[test]
    fn copies_land_above_and_a_cut_clip_comes_back_with_what_was_on_it() {
        let registry = Registry::default();
        let (mut app, all) = clips(&[(0, 10, 50), (1, 20, 50)]);
        app.pick(all.clone());
        registry.run("layer.duplicate", &mut app).unwrap();
        assert_eq!(places(&app), [(0, 10), (1, 20), (2, 10), (3, 20)]);
        let names: std::collections::BTreeSet<_> =
            app.comp().unwrap().layers().map(|l| format!("{:?}", l.name)).collect();
        assert_eq!(names.len(), 3, "each copy has a number of its own");
        app.pick([all[0]]);
        registry.run("effect.gaussian_blur", &mut app).unwrap();
        registry.run("layer.cut", &mut app).unwrap();
        app.go_to(Frame(15));
        registry.run("layer.paste", &mut app).unwrap();
        let back = app.selected()[0].clone();
        assert_eq!((back.span.start, back.items.all().count()), (Frame(15), 1));
        assert_eq!(clips_of(app.comp().unwrap(), &[back.id])[0].row, 0);
        app.store = app_project::Store::default();
        assert!(registry.why_not("layer.paste", &app).is_some(), "ids of another project mean nothing here");
    }

    #[test]
    fn a_comp_is_never_pasted_into_itself() {
        let registry = Registry::default();
        let (mut app, _) = clips(&[(0, 0, 50)]);
        let inner = app.session.comp.unwrap();
        registry.run("comp.new", &mut app).unwrap();
        let outer = app.session.comp.unwrap();
        let track = app.comp().unwrap().tracks[0].id;
        let span = Span { start: Frame(0), end: Frame(50) };
        let kind = app_project::LayerKind::Comp { comp: inner };
        let made = app.store.edit("t", app.place(), |e| e.add_layer(outer, track, span, kind, Name::Source)).unwrap();
        app.pick([made]);
        registry.run("layer.copy", &mut app).unwrap();
        assert!(registry.why_not("layer.paste", &app).is_none());
        app.open_comp(inner);
        assert!(registry.why_not("layer.paste", &app).is_some());
    }

    #[test]
    fn a_clip_is_as_long_in_a_comp_with_another_rate_and_so_is_the_playhead_in_its_own() {
        let registry = Registry::default();
        let (mut app, all) = clips(&[(0, 10, 60), (1, 35, 60)]);
        let (home, at) = (app.session.comp.unwrap(), app_project::Address::layer(all[0], "opacity"));
        app.store.edit("t", app.place(), |e| e.set_key(&at, Frame(35), &app_project::Value::Number(5.0))).unwrap();
        app.pick(all);
        registry.run("layer.copy", &mut app).unwrap();
        registry.run("comp.new", &mut app).unwrap();
        let fast = app_time::Fps::new(50, 1).unwrap();
        app.set_frame_rate(app.session.comp.unwrap(), fast).unwrap();
        app.go_to(Frame(7));
        registry.run("layer.paste", &mut app).unwrap();
        let mut made: Vec<_> = app.selected().iter().map(|l| (l.span.start.0, l.span.end.0)).collect();
        made.sort_unstable();
        assert_eq!(made, [(7, 107), (57, 107)]);
        let first = app.selected().iter().find(|l| l.span.start == Frame(7)).map(|l| l.params.clone()).unwrap();
        assert_eq!(first.get("opacity").unwrap().keys[0].frame, Frame(57));
        app.open_comp(home);
        app.go_to(Frame(30));
        app.set_frame_rate(home, fast).unwrap();
        assert_eq!(app.session.frame, Frame(60));
        registry.run("edit.undo", &mut app).unwrap();
        assert_eq!(app.session.frame, Frame(30));
    }
}
