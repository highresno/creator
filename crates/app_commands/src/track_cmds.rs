//! Tracks: their switches, colour and order. What is done to one picked track is done to all of them.

use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, ViewRequest};
use app_project::{Between, Edit, EditError, Layer, LayerId, Thing, Track, TrackId};
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    let picked =
        |id, need, run: fn(&mut App) -> Result<(), EditError>| Command::new(id, need, ActsOn::Picked("tracks"), run);
    vec![
        picked("track.hidden", Need::Check(some_track), |app| toggle(app, Switch::Hidden)),
        picked("track.locked", Need::Check(some_track), |app| toggle(app, Switch::Locked)),
        Command::new("track.open", Need::Check(some_layers), ActsOn::NotLayers, |app| {
            let tracks = app.picked_tracks();
            let open = tracks.iter().any(|t| app.is_open(*t));
            app.open_tracks(&tracks, !open);
            Ok(())
        }),
        picked("track.colour", Need::Check(some_track), |app| {
            app.requests.push(ViewRequest::TrackColors);
            Ok(())
        }),
        picked("track.rename", Need::Check(some_track), |app| {
            // The one with the active clip, else the topmost.
            let project = app.store.project();
            let active = app.session.active.and_then(|l| project.layer(l)).map(|l| l.track);
            let all = app.picked_tracks();
            let track = active.filter(|t| all.contains(t)).or(all.last().copied());
            app.requests.extend(track.map(|t| ViewRequest::Rename(Thing::Track(t))));
            Ok(())
        }),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Hidden,
    Locked,
}

impl Switch {
    pub fn read(self, track: &Track) -> bool {
        match self {
            Self::Hidden => track.muted,
            Self::Locked => track.locked,
        }
    }
}

fn some_track(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(!app.picked_tracks().is_empty(), "no_track_selected")
}

/// A track with one layer looks the same open and closed.
fn some_layers(app: &App) -> Result<(), Reason> {
    some_track(app)?;
    let several = |t: &TrackId| app.comp().is_some_and(|c| c.stack(*t).len() > 1);
    when(app.picked_tracks().iter().any(several), "one_layer_on_track")
}

/// Any one on = turn all off, so they always end up the same.
fn toggle(app: &mut App, switch: Switch) -> Result<(), EditError> {
    let (tracks, comp) = (app.picked_tracks(), app.comp());
    let any = comp.is_some_and(|c| tracks.iter().filter_map(|t| c.track(*t)).any(|t| switch.read(t)));
    app.switch_tracks(&tracks, switch, !any)
}

impl App {
    /// The button on a track: it does what it says there, on all picked tracks when this is one of them.
    pub fn toggle_track(&mut self, track: TrackId, switch: Switch) -> Result<(), EditError> {
        let on = self.comp().and_then(|c| c.track(track)).is_some_and(|t| switch.read(t));
        self.switch_tracks(&self.tracks_with(track), switch, !on)
    }

    /// Clips on a track that is locked are let go of, but the track stays picked: the next press works on it again, and
    /// brings the clips back.
    fn switch_tracks(&mut self, tracks: &[TrackId], switch: Switch, on: bool) -> Result<(), EditError> {
        let step = if switch == Switch::Hidden { "step.hide_track" } else { "step.lock_track" };
        let held: Vec<_> = self.picked_tracks().into_iter().filter(|t| tracks.contains(t)).collect();
        self.edit_each(step, tracks, |e, id| {
            let track = e.track(id)?;
            match switch {
                Switch::Hidden => track.muted = on,
                Switch::Locked => track.locked = on,
            }
            Ok(())
        })?;
        if switch == Switch::Locked && !held.is_empty() {
            self.repick(&held);
        }
        Ok(())
    }

    /// After some picked tracks were locked or opened: they stay picked, with the clips that can be picked now.
    fn repick(&mut self, held: &[TrackId]) {
        let Some(comp) = self.comp().cloned() else { return };
        let mut tracks = self.session.timeline.tracks.clone();
        tracks.extend(held);
        let stays = |l: &&Arc<Layer>| tracks.contains(&l.track) || self.session.picked.contains(&l.id);
        let layers: Vec<_> = comp.layers().filter(|l| self.can_pick(&comp, l)).filter(stays).map(|l| l.id).collect();
        let active = self.session.active.filter(|a| layers.contains(a));
        self.pick(layers);
        self.session.active = active.or(self.session.active);
        self.session.timeline.tracks = tracks;
    }

    pub fn color_tracks(&mut self, tracks: &[TrackId], color: Option<&str>) -> Result<(), EditError> {
        let color: Option<Arc<str>> = color.map(Into::into);
        self.edit_each("track.colour", tracks, |e, id| {
            e.track(id)?.color.clone_from(&color);
            Ok(())
        })
    }

    /// Puts layers between two rows. The tracks that come of it are open as the one they were a part of.
    pub fn put_layers(&mut self, layers: &[LayerId], to: Between) -> Result<(), EditError> {
        let Some(comp) = self.comp().cloned() else { return Ok(()) };
        let is_open = matches!(to, Between::Layers(track, _) if self.is_open(track));
        self.store.edit("step.move_layers", self.place(), |e| e.put_between(comp.id, layers, to))?;
        let made = self.comp().into_iter().flat_map(|c| &c.tracks).map(|t| t.id);
        let made: Vec<_> = made.filter(|t| comp.track(*t).is_none()).collect();
        if let Between::Layers(..) = to {
            self.open_tracks(&made, is_open);
        }
        Ok(())
    }

    /// Puts tracks at another place in the pile, with their clips, name, colour and switches. `at` counts the tracks
    /// that stay, from below: 0 = at the bottom. Locked tracks do not move.
    pub fn reorder_tracks(&mut self, tracks: &[TrackId], at: usize) -> Result<(), EditError> {
        let Some(comp) = self.session.comp else { return Ok(()) };
        self.store.edit("step.move_tracks", self.place(), |e: &mut Edit<'_>| {
            let all = &mut e.comp(comp)?.tracks;
            let moves = |t: &Track| tracks.contains(&t.id) && !t.locked;
            let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(all).into_iter().partition(moves);
            let at = at.min(rest.len());
            rest.splice(at..at, moved);
            *all = rest;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    /// Three tracks with a clip each, the lowest and the topmost picked.
    fn three() -> (App, Registry, Vec<TrackId>) {
        let (mut app, registry) = (App::default(), Registry::default());
        for _ in 0..3 {
            registry.run("layer.new_solid", &mut app).unwrap();
        }
        let tracks: Vec<_> = app.comp().unwrap().tracks.iter().map(|t| t.id).collect();
        app.pick_tracks(&[tracks[0]], false);
        app.pick_tracks(&[tracks[2]], true);
        (app, registry, tracks)
    }

    fn read(app: &App, switch: Switch) -> Vec<bool> {
        app.comp().unwrap().tracks.iter().map(|t| switch.read(t)).collect()
    }

    #[test]
    fn a_switch_works_on_all_picked_tracks_and_back_again() {
        let (mut app, registry, tracks) = three();
        assert_eq!(app.targets().len(), 2);
        registry.run("track.locked", &mut app).unwrap();
        assert_eq!(read(&app, Switch::Locked), [true, false, true]);
        assert_eq!((app.targets().len(), app.picked_tracks()), (0, vec![tracks[0], tracks[2]]));
        registry.run("track.locked", &mut app).unwrap();
        assert_eq!((read(&app, Switch::Locked), app.targets().len()), (vec![false; 3], 2));
        app.switch_tracks(&[tracks[0]], Switch::Hidden, true).unwrap();
        registry.run("track.hidden", &mut app).unwrap();
        assert_eq!(read(&app, Switch::Hidden), [false; 3], "one was on: now all are off");
        app.switch_tracks(&[tracks[0]], Switch::Hidden, true).unwrap();
        app.toggle_track(tracks[2], Switch::Hidden).unwrap();
        assert_eq!(read(&app, Switch::Hidden), [true, false, true], "the button on the one that was off");
        app.toggle_track(tracks[1], Switch::Hidden).unwrap();
        assert_eq!(read(&app, Switch::Hidden), [true; 3], "not a picked one: only itself");
    }

    #[test]
    fn picked_tracks_move_together_and_locked_ones_stay() {
        let (mut app, _, t) = three();
        let order = |app: &App| app.comp().unwrap().tracks.iter().map(|t| t.id).collect::<Vec<_>>();
        app.reorder_tracks(&[t[0], t[1]], 1).unwrap();
        assert_eq!(order(&app), [t[2], t[0], t[1]]);
        app.switch_tracks(&[t[0]], Switch::Locked, true).unwrap();
        app.reorder_tracks(&[t[0], t[2]], 9).unwrap();
        assert_eq!(order(&app), [t[0], t[1], t[2]]);
    }

    #[test]
    fn colours_reach_every_track() {
        let (mut app, _, t) = three();
        app.color_tracks(&app.tracks_with(t[0]), Some("blue")).unwrap();
        let colours: Vec<_> = app.comp().unwrap().tracks.iter().map(|t| t.color.is_some()).collect();
        assert_eq!(colours, [true, false, true]);
    }
}
