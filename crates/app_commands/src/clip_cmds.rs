//! Cutting, trimming, copying and stepping clips. Cuts work on the picked clips under the playhead, else on the clip
//! there on the track under the pointer; never on one on another track.

use crate::cuts::{Cut, End, apply, plan};
use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, Notice, room};
use app_project::{Comp, EditError, Layer, LayerId, Span, Thing, TrackId};
use app_time::Frame;
use std::collections::BTreeSet;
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
    let Some((comp, track)) = app.comp().zip(aimed_track(app)) else { return Vec::new() };
    // Of those that lie over each other: the one he points at when each has a row, else the one he sees.
    let here: Vec<_> = comp.stack(track).into_iter().filter(|l| all.iter().any(|a| a.id == l.id)).collect();
    let pointed = here.iter().find(|l| app.is_open(track) && app.session.pointed.layer == Some(l.id));
    let one = pointed.or_else(|| here.iter().rev().find(|l| !comp.is_muted(l))).or(here.last());
    one.map(|l| l.id).into_iter().collect()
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
    let by = |l: &LayerId| {
        let span = comp.layer(*l)?.span;
        let from = if matches!(cut, Cut::Trim(End::Start) | Cut::Ripple(End::Start)) { span.start } else { span.end };
        Some(frame - from)
    };
    // The playhead is inside each of them, so a trim meets nothing, and one that is hidden there is cut there too.
    let is_trim = matches!(cut, Cut::Trim(_));
    let open = app.opened();
    app.store.edit(step, app.place(), |e| {
        layers.iter().filter_map(|l| Some((*l, by(l)?))).try_for_each(|(layer, by)| {
            let now = e.project().clone();
            let Some(comp) = now.comp(comp.id) else { return Ok(()) };
            let changes = plan(&now, comp, &[layer], (cut, by), &|t| is_trim || open.contains(&t));
            apply(e, &changes, &open)
        })
    })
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
    if !app.targets().is_empty() {
        return Ok(());
    }
    let gaps = app.gaps_to_close();
    when(!gaps.is_empty(), "no_clip_and_no_gap")?;
    app.has_room_to_close(&gaps)
}

/// How far each clip that stays goes to the left on its own track. What lay over one that goes, and began before its end,
/// stays; nothing comes to lie under that on a closed track.
fn closed_up(comp: &Comp, gone: &[LayerId], open: &BTreeSet<TrackId>) -> Vec<(LayerId, Frame)> {
    let mut out = Vec::new();
    for track in &comp.tracks {
        let (go, stay): (Vec<_>, Vec<_>) =
            comp.stack(track.id).into_iter().map(|l| (l.id, l.span)).partition(|(id, _)| gone.contains(id));
        let mut stay: Vec<_> = stay.into_iter().map(|(id, span)| (id, span, span)).collect();
        // From the right, so those on the left are where they were.
        for hole in whole(go.into_iter().map(|(_, span)| span).collect()).into_iter().rev() {
            let after = |s: &Span| s.start >= hole.end;
            let ends = stay.iter().filter(|(_, was, _)| !after(was)).map(|(_, _, now)| now.end).max();
            let first = stay.iter().filter(|(_, was, _)| after(was)).map(|(_, _, now)| now.start).min();
            let least = if open.contains(&track.id) { hole.start } else { hole.start.max(ends.unwrap_or(hole.start)) };
            let far = first.map_or(Frame(0), |first| (hole.end - hole.start).min(first - least)).max(Frame(0));
            for (_, _, now) in stay.iter_mut().filter(|(_, was, _)| after(was)) {
                *now = now.moved(Frame(0) - far);
            }
        }
        out.extend(stay.iter().map(|(id, was, now)| (*id, was.start - now.start)));
    }
    out.retain(|(_, by)| *by != Frame(0));
    out
}

/// The same times, with those that lie over each other made one.
fn whole(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|s| s.start);
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        match out.last_mut().filter(|last| last.overlaps(span)) {
            Some(last) => last.end = last.end.max(span.end),
            None => out.push(span),
        }
    }
    out
}

fn ripple_delete(app: &mut App) -> Result<(), EditError> {
    if let Some(guide) = app.guide_to_delete() {
        return app.delete_guide(guide.id);
    }
    let (gone, frame) = (app.targets(), app.session.frame);
    if gone.is_empty() {
        return app.close_gaps(&app.gaps_to_close());
    }
    let Some(comp) = app.comp().cloned() else { return Ok(()) };
    let open = app.opened();
    let moved = closed_up(&comp, &gone, &open);
    let bare = left_bare(app);
    let things: Vec<_> = gone.into_iter().map(Thing::Layer).collect();
    app.store.edit("layer.ripple_delete", app.place(), |e| {
        e.remove(&things, frame)?;
        e.keep_places(comp.id, &|t| open.contains(&t), |e| {
            moved.iter().try_for_each(|(l, by)| e.move_layer(*l, Frame(0) - *by))
        })
    })?;
    app.pick([]);
    app.notices.extend(bare);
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
    let (open, frame) = (app.opened(), app.session.frame);
    app.store.edit_joined(step, app.place(), app.held_key, |e| {
        room::put(e, comp.id, &clips, shift, &|t| room::stepped_on(&open, t), frame)
    })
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
        // Tracks are closed there.
        app.set_mode(crate::Mode::Edit);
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
    fn what_lies_over_a_clip_that_goes_stays_and_nothing_hides_under_it() {
        // The second reaches 10 frames past the end of the first.
        let spans = [(0, 50), (40, 60), (60, 90), (100, 120)];
        let (mut app, clips, registry) = row(&spans);
        app.pick([clips[0]]);
        registry.run("layer.ripple_delete", &mut app).unwrap();
        assert_eq!(all_spans(&app), [(40, 60), (60, 90), (100, 120)]);
        registry.run("edit.undo", &mut app).unwrap();
        app.pick([clips[0], clips[1]]);
        registry.run("layer.ripple_delete", &mut app).unwrap();
        assert_eq!(all_spans(&app), [(0, 30), (40, 60)], "the time of both goes once");
    }

    #[test]
    fn a_trim_to_the_playhead_also_works_under_another_clip() {
        let (mut app, clips, registry) = row(&[(0, 50), (30, 60)]);
        app.pick([clips[0]]);
        app.go_to(Frame(40));
        registry.run("layer.trim_end", &mut app).unwrap();
        assert_eq!(all_spans(&app), [(0, 40), (30, 60)]);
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
