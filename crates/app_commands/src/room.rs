//! Where clips can go: over other clips never, and not on a locked track. Moving, copying and pasting all ask here.

use crate::{App, Notice};
use app_project::{Comp, CompId, CopyTo, Edit, EditError, LayerId, Project, Span, Thing, TrackId};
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

/// Is there room for all of them there? `moving` leave their own place, so those are not in the way. Above the top
/// track there is always room: new tracks are made.
pub fn fits(comp: &Comp, clips: &[Clip], shift: Shift, moving: &[LayerId]) -> bool {
    clips.iter().all(|clip| clip.row + shift.up >= 0 && in_the_way(comp, clip, shift, moving).next().is_none())
}

/// What stops a clip there: the track itself when it is locked, else other clips.
fn in_the_way<'a>(
    comp: &'a Comp,
    clip: &Clip,
    shift: Shift,
    moving: &'a [LayerId],
) -> impl Iterator<Item = Thing> + 'a {
    let track = usize::try_from(clip.row + shift.up).ok().and_then(|row| comp.tracks.get(row));
    let locked = track.filter(|t| t.locked).map(|t| Thing::Track(t.id));
    let open = track.filter(|t| !t.locked).map(|t| t.id);
    let span = clip.span.moved(shift.by);
    let others = open.into_iter().flat_map(|_| comp.layers());
    let others = others.filter(move |l| Some(l.track) == open && l.span.overlaps(span) && !moving.contains(&l.id));
    locked.into_iter().chain(others.map(|l| Thing::Layer(l.id)))
}

/// The first place at or after `from` tracks up where all of them fit together.
fn first_room(comp: &Comp, clips: &[Clip], by: Frame, from: i64) -> Shift {
    let ups = from..from + i64::try_from(comp.tracks.len()).unwrap_or(0) + 1;
    let place = |up| Shift { by, up };
    ups.map(place).find(|s| fits(comp, clips, *s, &[])).unwrap_or(place(i64::try_from(comp.tracks.len()).unwrap_or(0)))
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
    ways.into_iter().find(|s| fits(comp, &clips, *s, &targets))
}

/// Moves clips to a place that was found free.
pub fn put(e: &mut Edit<'_>, comp: app_project::CompId, clips: &[Clip], shift: Shift) -> Result<(), EditError> {
    for clip in clips {
        e.move_layer(clip.layer, shift.by)?;
        if shift.up != 0 {
            let track = track_at(e, comp, clip.row + shift.up)?;
            e.layer(clip.layer)?.track = track;
        }
    }
    Ok(())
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
    /// The clips follow the pointer: `to` is counted from where they were when the drag began, `last` is where they
    /// are now. Without room they go as far as they can on the way: another time on the same track, or right against
    /// what is in the way.
    /// Gives back where they are after it.
    pub fn move_clips(&mut self, layers: &[LayerId], to: Shift, last: Shift) -> Result<Shift, EditError> {
        if !self.store.is_dragging() {
            if to == Shift::default() {
                return Ok(to);
            }
            self.store.begin_drag("step.move_layers", self.place())?;
        }
        let comp = self.session.comp;
        self.store.drag(|e| {
            let id = comp.ok_or(EditError::Missing("the comp"))?;
            let home = e.project().comp(id).cloned().ok_or(EditError::Missing("the comp"))?;
            let clips = clips_of(&home, layers);
            let shift = nearest(&home, &clips, to, last, layers);
            put(e, id, &clips, shift)?;
            Ok(shift)
        })
    }

    /// Where copies of these would land: the same rule as moving, but the originals are in the way.
    pub fn room_for_copies(&self, layers: &[LayerId], to: Shift, last: Shift) -> Shift {
        self.comp().map_or(last, |comp| nearest(comp, &clips_of(comp, layers), to, last, &[]))
    }

    /// The clips and the locked tracks that keep these from going where he wants them. `is_copy` = the originals stay, so
    /// they are in the way too.
    pub fn stops(&self, clips: &[Clip], to: Shift, is_copy: bool) -> BTreeSet<Thing> {
        let moving: Vec<_> = clips.iter().filter(|_| !is_copy).map(|c| c.layer).collect();
        let Some(comp) = self.comp() else { return BTreeSet::new() };
        clips.iter().flat_map(|c| in_the_way(comp, c, to, &moving)).collect()
    }

    /// Copies clips to a place with room and picks the copies.
    pub fn copy_clips(&mut self, layers: &[LayerId], to: Shift) -> Result<(), EditError> {
        let Some(comp) = self.comp().cloned() else { return Ok(()) };
        let clips = clips_of(&comp, layers);
        if !fits(&comp, &clips, to, &[]) {
            return Ok(());
        }
        let from = std::sync::Arc::clone(self.store.project());
        let made = self.store.edit("step.copy_layers", self.place(), |e| copy(e, &from, comp.id, &clips, to))?;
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

fn nearest(comp: &Comp, clips: &[Clip], to: Shift, last: Shift, moving: &[LayerId]) -> Shift {
    let beside = Shift { up: last.up, ..to };
    let found = [to, beside].into_iter().find(|s| fits(comp, clips, *s, moving));
    found.or_else(|| up_to(comp, clips, beside, last.by, moving)).unwrap_or(last)
}

/// From `to` back towards `from`: the first place where they fit, right against what is in the way.
fn up_to(comp: &Comp, clips: &[Clip], to: Shift, from: Frame, moving: &[LayerId]) -> Option<Shift> {
    // How far a clip can not go because of another one: more than this and less than that.
    let mut shut = Vec::new();
    for clip in clips {
        let track = comp.tracks.get(usize::try_from(clip.row + to.up).ok()?);
        let others = comp.layers().filter(|l| track.is_some_and(|t| t.id == l.track) && !moving.contains(&l.id));
        shut.extend(others.map(|l| (l.span.start - clip.span.end, l.span.end - clip.span.start)));
    }
    let mut by = to.by;
    if from < by {
        shut.sort_by_key(|(_, end)| std::cmp::Reverse(*end));
    } else {
        shut.sort_by_key(|(start, _)| *start);
    }
    for (start, end) in shut {
        if start < by && by < end {
            by = if from < to.by { start } else { end };
        }
    }
    let is_on_the_way = (from.min(to.by)..=from.max(to.by)).contains(&by);
    let place = Shift { by, ..to };
    (is_on_the_way && fits(comp, clips, place, moving)).then_some(place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use app_project::Name;

    /// Solids from and to these frames, each on the track with this number.
    pub(crate) fn clips(spans: &[(usize, i64, i64)]) -> (App, Vec<LayerId>) {
        let (mut app, registry) = (App::default(), Registry::default());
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

    #[test]
    fn dragged_clips_never_lie_over_others_and_go_back_when_it_is_undone() {
        let (mut app, all) = clips(&[(0, 0, 50), (0, 60, 80), (1, 0, 80)]);
        let (picked, mut last) = ([all[0]], Shift::default());
        let mut go = |app: &mut App, by, up| {
            last = app.move_clips(&picked, Shift { by: Frame(by), up }, last).unwrap();
            places(app)[0]
        };
        assert_eq!(go(&mut app, 4, 0), (0, 4));
        assert_eq!(go(&mut app, 20, 0), (0, 10), "in the way: it lies right against it");
        assert_eq!(go(&mut app, 45, 0), (0, 10), "also when the pointer is far into it");
        assert_eq!(go(&mut app, 80, 0), (0, 80), "past the other one there is room");
        assert_eq!(go(&mut app, 75, 0), (0, 80), "and back it stops on that side");
        assert_eq!(go(&mut app, 0, 1), (0, 0), "no room above: another time on its own track");
        assert_eq!(go(&mut app, 0, 2), (2, 0), "a new track");
        app.store.end_drag().unwrap();
        assert_eq!(app.comp().unwrap().tracks.len(), 3);
        app.store.undo();
        assert_eq!((places(&app)[0], app.comp().unwrap().tracks.len()), ((0, 0), 2));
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
