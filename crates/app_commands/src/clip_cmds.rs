//! Cutting, trimming, copying and stepping clips. Cuts work on the picked clips under the playhead, else on the clip
//! there on the track under the pointer; never on one on another track.

use crate::cuts::{Cut, End, plan};
use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, Notice, room};
use app_project::{Comp, EditError, Layer, LayerId, Span, Thing, TrackId};
use app_time::Frame;
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    let all = |id, need, run: fn(&mut App) -> Result<(), EditError>| Command::new(id, need, ActsOn::AllSelected, run);
    let new = |id, need, run: fn(&mut App) -> Result<(), EditError>| Command::new(id, need, ActsOn::NotLayers, run);
    vec![
        all("layer.split", Need::Check(can_cut), |app| {
            let (cut, picked) = (under_playhead(app), app.targets());
            let made = split(app, &cut)?;
            if cut.iter().any(|l| picked.contains(l)) {
                app.pick_new(made);
            } else {
                app.solo_with(made);
            }
            Ok(())
        }),
        Command::new(
            "layer.split_all",
            Need::Check(can_cut_any),
            ActsOn::Picked("every clip under the playhead"),
            |app| {
                let all: Vec<_> = cut_through(app).iter().map(|l| l.id).collect();
                let made = split(app, &all)?;
                app.solo_with(made);
                Ok(())
            },
        ),
        all("layer.trim_start", Need::Check(can_cut), |app| trim(app, "layer.trim_start", Cut::Trim(End::Start))),
        all("layer.trim_end", Need::Check(can_cut), |app| trim(app, "layer.trim_end", Cut::Trim(End::Finish))),
        all("layer.ripple_start", Need::Check(can_cut), |app| {
            let starts = spans(app, &under_playhead(app)).into_iter().map(|s| s.start).min();
            trim(app, "layer.ripple_start", Cut::Ripple(End::Start))?;
            // The playhead stays on the same picture.
            app.session.playing = false;
            starts.into_iter().for_each(|f| app.go_to(f));
            Ok(())
        }),
        all("layer.ripple_end", Need::Check(can_cut), |app| trim(app, "layer.ripple_end", Cut::Ripple(End::Finish))),
        all("layer.ripple_delete", Need::Check(can_close), ripple_delete),
        new("layer.copy", Need::Targets, |app| {
            app.copy_picked();
            app.say_copied();
            Ok(())
        }),
        all("layer.cut", Need::Check(can_take), |app| {
            app.copy_picked();
            delete(app, "layer.cut")?;
            let after = Arc::clone(app.store.project());
            app.copied_clips.iter_mut().for_each(|c| c.cut = Some(Arc::clone(&after)));
            Ok(())
        }),
        new("layer.paste", Need::Check(can_paste), App::paste_clips),
        new("layer.duplicate", Need::Targets, App::duplicate_clips),
        all("layer.delete", Need::Check(can_delete), |app| match app.guide_to_delete() {
            Some(guide) => app.delete_guide(guide.id),
            None if app.delete_drawn()? => Ok(()),
            None => delete(app, "layer.delete"),
        }),
        all("layer.track_up", Need::Check(|a| has_track(a, 1)), |app| to_track(app, "layer.track_up", 1)),
        all("layer.track_down", Need::Check(|a| has_track(a, -1)), |app| to_track(app, "layer.track_down", -1)),
        new("layer.select_at_playhead", Need::Check(can_pick_at_playhead), |app| {
            let clip = at_playhead(app);
            app.pick(clip);
            Ok(())
        }),
    ]
}

/// Shown, not locked, and with a frame on both sides of the playhead.
fn cut_through(app: &App) -> Vec<&Arc<Layer>> {
    let Some(comp) = app.comp() else { return Vec::new() };
    let frame = app.session.frame;
    comp.layers().filter(|l| l.span.has_inside(frame) && app.can_pick(comp, l)).collect()
}

fn aimed_track(app: &App) -> Option<TrackId> {
    app.session.timeline.aim.and_then(|a| a.track)
}

fn under_playhead(app: &App) -> Vec<LayerId> {
    let (all, targets) = (cut_through(app), app.targets());
    let picked: Vec<_> = all.iter().map(|l| l.id).filter(|l| targets.contains(l)).collect();
    if !picked.is_empty() {
        return picked;
    }
    let track = aimed_track(app);
    all.iter().filter(|l| Some(l.track) == track).map(|l| l.id).collect()
}

fn spans(app: &App, layers: &[LayerId]) -> Vec<Span> {
    layers.iter().filter_map(|l| app.store.project().layer(*l)).map(|l| l.span).collect()
}

fn can_cut(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    if !under_playhead(app).is_empty() {
        return Ok(());
    }
    Err(Reason(if app.targets().is_empty() { "no_clip_there" } else { "playhead_outside" }))
}

fn can_cut_any(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(!cut_through(app).is_empty(), "no_clip_at_playhead")
}

fn split(app: &mut App, layers: &[LayerId]) -> Result<Vec<LayerId>, EditError> {
    app.split_clips(layers, app.session.frame)
}

impl App {
    /// Cuts them in two and gives the second halves. He is told when somebody can only show the first half of one.
    pub(crate) fn split_clips(&mut self, layers: &[LayerId], frame: Frame) -> Result<Vec<LayerId>, EditError> {
        let made: Vec<_> = self
            .store
            .edit("layer.split", self.place(), |e| layers.iter().map(|l| e.split_layer(*l, frame)).collect())?;
        let project = self.store.project();
        let missed = layers.iter().zip(&made).filter(|(half, after)| project.misses_half(**half, **after));
        let names = self.names_of(missed.map(|(half, _)| Thing::Layer(*half)));
        if !names.is_empty() {
            self.notices.push(Notice::new("message.half_missed", names));
        }
        Ok(made)
    }
}

/// Brings an end of the clips under the playhead to it.
fn trim(app: &mut App, step: &'static str, cut: Cut) -> Result<(), EditError> {
    let (layers, frame) = (under_playhead(app), app.session.frame);
    let Some(comp) = app.comp().cloned() else { return Ok(()) };
    let project = Arc::clone(app.store.project());
    let by = |l: &LayerId| {
        let span = comp.layer(*l)?.span;
        let from = if matches!(cut, Cut::Trim(End::Start) | Cut::Ripple(End::Start)) { span.start } else { span.end };
        Some(frame - from)
    };
    // Only one clip on a track can be under the playhead, so none is in the way of another.
    let changes: Vec<_> =
        layers.iter().filter_map(|l| Some(plan(&project, &comp, &[*l], cut, by(l)?))).flatten().collect();
    app.store.edit(step, app.place(), |e| changes.iter().try_for_each(|c| c.apply(e)))
}

fn can_delete(app: &App) -> Result<(), Reason> {
    if app.guide_to_delete().is_some() { Ok(()) } else { Need::Targets.check(app) }
}

fn delete(app: &mut App, step: &'static str) -> Result<(), EditError> {
    let (all, frame): (Vec<_>, _) = (app.targets().into_iter().map(Thing::Layer).collect(), app.session.frame);
    let bare = left_bare(app);
    app.store.edit(step, app.place(), |e| e.remove(&all, frame))?;
    app.pick([]);
    app.notices.extend(bare);
    Ok(())
}

/// Deleting the targets changes how others look, perhaps on another frame than this: he is to know at once.
fn left_bare(app: &App) -> Option<Notice> {
    let count = app.store.project().need_these(&app.targets()).len();
    let said = Notice::of_so_many("message.layer_needed_it", "message.layers_needed_it", count)?;
    Some(said.with_undo("edit.undo"))
}

/// The empty space under the pointer, when a clip comes after it.
fn gap(app: &App) -> Option<(TrackId, Span)> {
    let (comp, aim) = (app.comp()?, app.session.timeline.aim?);
    let track = comp.track(aim.track?).filter(|t| !t.locked)?;
    let on = || comp.layers().filter(|l| l.track == track.id);
    if on().any(|l| l.span.contains(aim.frame)) {
        return None;
    }
    let start = on().filter(|l| l.span.end <= aim.frame).map(|l| l.span.end).max().unwrap_or_default().max(Frame(0));
    let end = on().filter(|l| l.span.start > aim.frame).map(|l| l.span.start).min()?;
    (start < end).then_some((track.id, Span { start, end }))
}

/// With keyframes or markers picked he is not thinking of the clips they are on.
fn nothing_on_clips(app: &App) -> Result<(), Reason> {
    when(app.picked_keys().is_empty(), "keyframes_selected")?;
    when(app.picked_markers().is_empty(), "markers_selected")
}

fn can_take(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    nothing_on_clips(app)
}

fn can_close(app: &App) -> Result<(), Reason> {
    if app.guide_to_delete().is_some() {
        return Ok(());
    }
    Need::Layers.check(app)?;
    nothing_on_clips(app)?;
    when(!app.targets().is_empty() || gap(app).is_some(), "no_clip_and_no_gap")
}

/// How much was taken away before each clip that stays, on its own track.
fn closed_up(comp: &Comp, gone: &[LayerId]) -> Vec<(LayerId, Frame)> {
    let gone: Vec<_> = gone.iter().filter_map(|l| comp.layer(*l)).collect();
    let before = |l: &Layer| {
        let on = gone.iter().filter(|g| g.track == l.track && g.span.end <= l.span.start);
        Frame(on.map(|g| (g.span.end - g.span.start).0).sum())
    };
    let stays = comp.layers().filter(|l| !gone.iter().any(|g| g.id == l.id));
    stays.map(|l| (l.id, before(l))).filter(|(_, by)| *by != Frame(0)).collect()
}

fn ripple_delete(app: &mut App) -> Result<(), EditError> {
    if let Some(guide) = app.guide_to_delete() {
        return app.delete_guide(guide.id);
    }
    let (gone, frame) = (app.targets(), app.session.frame);
    let Some(comp) = app.comp().cloned() else { return Ok(()) };
    let moved = if gone.is_empty() {
        let Some((track, hole)) = gap(app) else { return Ok(()) };
        let after = comp.layers().filter(|l| l.track == track && l.span.start >= hole.end);
        after.map(|l| (l.id, hole.end - hole.start)).collect()
    } else {
        closed_up(&comp, &gone)
    };
    let bare = left_bare(app);
    let things: Vec<_> = gone.into_iter().map(Thing::Layer).collect();
    app.store.edit("layer.ripple_delete", app.place(), |e| {
        e.remove(&things, frame)?;
        moved.iter().try_for_each(|(l, by)| e.move_layer(*l, Frame(0) - *by))
    })?;
    if !things.is_empty() {
        app.pick([]);
        app.notices.extend(bare);
    }
    Ok(())
}

fn can_paste(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    let copied = app.copied_clips.as_ref().filter(|c| !c.layers.is_empty()).ok_or(Reason("nothing_copied"))?;
    when(copied.is_of(&app.store), "copied_elsewhere")?;
    when(!app.can_paste().is_empty(), "comp_in_itself")
}

fn has_track(app: &App, up: i64) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(room::step(app, 0, up).is_some(), "no_room")
}

fn to_track(app: &mut App, step: &'static str, up: i64) -> Result<(), EditError> {
    let (Some(shift), Some(comp)) = (room::step(app, 0, up), app.comp().cloned()) else { return Ok(()) };
    let clips = room::clips_of(&comp, &app.targets());
    app.store.edit_joined(step, app.place(), app.held_key, |e| room::put(e, comp.id, &clips, shift))
}

/// On the track under the pointer, else the topmost one.
fn at_playhead(app: &App) -> Option<LayerId> {
    let (comp, track) = (app.comp()?, aimed_track(app));
    let at = |l: &&Arc<Layer>| l.span.contains(app.session.frame) && app.can_pick(comp, l);
    let all: Vec<_> = comp.draw_order().into_iter().filter(at).collect();
    all.iter().rfind(|l| Some(l.track) == track).or(all.last()).map(|l| l.id)
}

fn can_pick_at_playhead(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    let clip = at_playhead(app).ok_or(Reason("no_clip_at_playhead"))?;
    let only = app.session.picked.len() == 1 && app.session.picked.contains(&clip);
    when(!only, "already_selected")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::{Aim, Over};
    use crate::{Registry, Shift};
    use app_project::{LayerKind, Name};

    /// Solids from and to these frames on one track, and one below the next.
    fn row(spans: &[(i64, i64)]) -> (App, Vec<LayerId>, Registry) {
        let (mut app, registry) = (App::default(), Registry::default());
        registry.run("comp.new", &mut app).unwrap();
        let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
        let made = app.store.edit("setup", app.place(), |e| {
            let add = |(a, b): &(i64, i64)| {
                e.add_layer(comp, track, Span { start: Frame(*a), end: Frame(*b) }, LayerKind::Solid, Name::Source)
            };
            spans.iter().map(add).collect::<Result<Vec<_>, _>>()
        });
        (app, made.unwrap(), registry)
    }

    fn all_spans(app: &App) -> Vec<(i64, i64)> {
        let mut all: Vec<_> = app.comp().unwrap().layers().map(|l| (l.span.start.0, l.span.end.0)).collect();
        all.sort_unstable();
        all
    }

    fn aim(app: &mut App, frame: i64) {
        let track = app.comp().map(|c| c.tracks[0].id);
        app.session.timeline.aim = Some(Aim { over: Over::Rows, track, frame: Frame(frame) });
    }

    #[test]
    fn clips_from_another_project_say_why_they_can_not_be_pasted() {
        let (mut app, registry) = (App::default(), Registry::default());
        registry.run("comp.new", &mut app).unwrap();
        let why = |app: &App| registry.why_not("layer.paste", app).map(|r| r.0);
        assert_eq!(why(&app), Some("nothing_copied"));
        registry.run("layer.new_solid", &mut app).unwrap();
        registry.run("layer.copy", &mut app).unwrap();
        assert_eq!(why(&app), None);
        app.take_project(app_project::Store::default());
        registry.run("comp.new", &mut app).unwrap();
        assert_eq!(why(&app), Some("copied_elsewhere"));
    }

    #[test]
    fn a_cut_takes_the_clip_under_the_pointer_when_no_picked_one_is_there() {
        let (mut app, clips, registry) = row(&[(0, 50), (60, 100)]);
        app.go_to(Frame(20));
        assert_eq!(registry.why_not("layer.split", &app), Some(Reason("no_clip_there")));
        app.pick([clips[1]]);
        assert_eq!(registry.why_not("layer.split", &app), Some(Reason("playhead_outside")));
        aim(&mut app, 80);
        registry.run("layer.split", &mut app).unwrap();
        assert_eq!(all_spans(&app), [(0, 20), (20, 50), (60, 100)]);
        assert_eq!(app.targets(), [clips[1]], "what was picked still is");
    }

    #[test]
    fn a_ripple_trim_closes_the_gap() {
        let (mut app, clips, registry) = row(&[(10, 50), (60, 100)]);
        app.pick([clips[0]]);
        app.go_to(Frame(20));
        registry.run("layer.ripple_start", &mut app).unwrap();
        assert_eq!((all_spans(&app), app.session.frame), (vec![(10, 40), (50, 90)], Frame(10)));
        registry.run("edit.undo", &mut app).unwrap();
        app.go_to(Frame(20));
        registry.run("layer.ripple_end", &mut app).unwrap();
        assert_eq!((all_spans(&app), app.session.frame), (vec![(10, 20), (30, 70)], Frame(20)));
    }

    #[test]
    fn deleting_with_ripple_closes_up_and_so_does_a_gap() {
        let (mut app, clips, registry) = row(&[(0, 50), (60, 100), (110, 120)]);
        app.pick([clips[1]]);
        registry.run("layer.ripple_delete", &mut app).unwrap();
        assert_eq!(all_spans(&app), [(0, 50), (70, 80)]);
        assert!(registry.why_not("layer.ripple_delete", &app).is_some());
        aim(&mut app, 55);
        registry.run("layer.ripple_delete", &mut app).unwrap();
        assert_eq!(all_spans(&app), [(0, 50), (50, 60)]);
    }

    #[test]
    fn a_picked_guide_goes_before_the_layers_in_the_viewer() {
        let (mut app, clips, registry) = row(&[(0, 50)]);
        registry.run("rguide.add_vertical", &mut app).unwrap();
        app.panel = Some(crate::keys::Panel::Viewer);
        registry.run("layer.ripple_delete", &mut app).unwrap();
        assert!(app.comp().unwrap().ruler_guides.is_empty());
        assert_eq!(all_spans(&app), [(0, 50)]);
        app.pick([clips[0]]);
        registry.run("layer.ripple_delete", &mut app).unwrap();
        assert!(all_spans(&app).is_empty());
    }

    #[test]
    fn a_step_to_another_track_takes_the_nearest_with_room() {
        let (mut app, clips, registry) = row(&[(0, 50)]);
        app.pick([clips[0]]);
        assert_eq!(registry.why_not("layer.track_down", &app), Some(Reason("no_room")));
        app.copy_clips(&clips, Shift { by: Frame(0), up: 1 }).unwrap();
        app.pick([clips[0]]);
        registry.run("layer.track_up", &mut app).unwrap();
        let tracks: Vec<_> = app.comp().unwrap().tracks.iter().map(|t| t.id).collect();
        assert_eq!((tracks.len(), app.selected()[0].track), (3, tracks[2]));
    }
}
