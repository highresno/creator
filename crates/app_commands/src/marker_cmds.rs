//! Markers on the comp and on clips. What is done to one picked marker is done to all of them.

use crate::needs::{Reason, when};
use crate::timeline::Over;
use crate::{ActsOn, App, Command, Need, ViewRequest};
use app_project::{Edit, EditError, Marker, MarkerId, Thing};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    let picked =
        |id, need, run: fn(&mut App) -> Result<(), EditError>| Command::new(id, need, ActsOn::Picked("markers"), run);
    let view = |id, need, run: fn(&mut App) -> Result<(), EditError>| Command::new(id, need, ActsOn::NotLayers, run);
    vec![
        Command::new(
            "km.marker",
            Need::Check(can_mark),
            ActsOn::Picked("clips under the playhead, else the comp"),
            mark,
        ),
        picked("marker.colour", Need::Check(some_picked), |app| {
            app.requests.push(ViewRequest::MarkerColors);
            Ok(())
        }),
        picked("marker.rename", Need::Check(some_picked), |app| {
            let first = app.picked_markers().first().map(|m| ViewRequest::Rename(Thing::Marker(m.id)));
            app.requests.extend(first);
            Ok(())
        }),
        picked("marker.delete", Need::Check(some_picked), |app| {
            let gone = app.picked_markers();
            remove(app, "marker.delete", &gone)
        }),
        picked("marker.delete_clips", Need::Check(marked_clips), |app| {
            let gone = on_targets(app);
            remove(app, "marker.delete_clips", &gone)
        }),
        view("marker.delete_comp", Need::Check(marked_comp), |app| {
            let gone = app.comp().map_or_else(Vec::new, |c| c.markers.clone());
            remove(app, "marker.delete_comp", &gone)
        }),
        view("marker.goto", Need::Check(some_marker), |app| {
            app.requests.push(ViewRequest::GoToMarker);
            Ok(())
        }),
        view("marker.next", Need::Check(|a| when(beside(a, 1).is_some(), "no_marker_after")), |app| go(app, 1)),
        view("marker.prev", Need::Check(|a| when(beside(a, -1).is_some(), "no_marker_before")), |app| go(app, -1)),
        view("marker.range", Need::Check(can_set_range), |app| {
            let Some((comp, marker)) = app.comp().map(|c| c.id).zip(with_length(app)) else { return Ok(()) };
            app.store.edit("marker.range", app.place(), |e| {
                let range = &mut e.comp(comp)?.range;
                (range.start, range.end) = (marker.frame.max(Frame(0)), marker.end());
                Ok(())
            })
        }),
        view("marker.select_all", Need::Check(some_unpicked), |app| {
            let all = open_markers(app);
            app.pick([]);
            app.session.timeline.markers = all;
            Ok(())
        }),
    ]
}

fn some_picked(app: &App) -> Result<(), Reason> {
    if !app.picked_markers().is_empty() {
        return Ok(());
    }
    some_marker(app)?;
    Err(Reason("no_marker_selected"))
}

fn some_marker(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(!app.shown_markers().is_empty(), "no_markers")
}

/// Those that can be picked: what he sees, but not on locked tracks.
fn open_markers(app: &App) -> BTreeSet<MarkerId> {
    let Some(comp) = app.comp() else { return BTreeSet::new() };
    let open = |m: &Marker| match app.store.project().marker(m.id) {
        Some((_, Some(layer))) => !comp.is_locked(layer),
        found => found.is_some(),
    };
    app.shown_markers().iter().filter(|m| open(m)).map(|m| m.id).collect()
}

fn some_unpicked(app: &App) -> Result<(), Reason> {
    some_marker(app)?;
    let open = open_markers(app);
    when(!open.is_empty(), "locked")?;
    when(open != app.session.timeline.markers, "already_selected")
}

/// What a new marker goes on: over the ruler the comp, else the picked clips under the playhead, else the comp.
fn owners(app: &App) -> Vec<Thing> {
    let Some(comp) = app.comp() else { return Vec::new() };
    let on_ruler = app.session.timeline.aim.is_some_and(|a| a.over == Over::Ruler);
    let under = |l: &Thing| match l {
        Thing::Layer(id) => comp.layer(*id).is_some_and(|l| l.span.contains(app.session.frame)),
        _ => false,
    };
    let clips: Vec<_> = app.targets().into_iter().map(Thing::Layer).filter(under).collect();
    if on_ruler || clips.is_empty() { vec![Thing::Comp(comp.id)] } else { clips }
}

/// The marker of each owner at the playhead, when it has one.
fn here(app: &App) -> Vec<(Thing, Option<MarkerId>)> {
    let at = |owner: &Thing| {
        let project = app.store.project();
        let markers = match owner {
            Thing::Comp(id) => project.comp(*id).map(|c| &c.markers),
            Thing::Layer(id) => project.layer(*id).map(|l| &l.markers),
            _ => None,
        };
        markers?.iter().find(|m| m.frame == app.session.frame).map(|m| m.id)
    };
    owners(app).into_iter().map(|o| (o, at(&o))).collect()
}

fn can_mark(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    let there: Option<BTreeSet<_>> = here(app).into_iter().map(|(_, m)| m).collect();
    when(there.is_none_or(|t| t != app.session.timeline.markers), "already_selected")
}

/// A marker at the playhead, picked. One that is there already is only picked.
fn mark(app: &mut App) -> Result<(), EditError> {
    let (all, frame) = (here(app), app.session.frame);
    let made = app.store.edit("km.marker", app.place(), |e| {
        all.iter().map(|(owner, there)| there.map_or_else(|| e.add_marker(*owner, frame), Ok)).collect()
    })?;
    app.session.keys.clear();
    app.session.timeline.markers = made;
    Ok(())
}

fn remove(app: &mut App, step: &'static str, gone: &[Marker]) -> Result<(), EditError> {
    let (gone, frame): (Vec<_>, _) = (gone.iter().map(|m| Thing::Marker(m.id)).collect(), app.session.frame);
    app.store.edit(step, app.place(), |e| e.remove(&gone, frame))?;
    app.session.timeline.markers.clear();
    Ok(())
}

fn on_targets(app: &App) -> Vec<Marker> {
    let project = app.store.project();
    app.targets().iter().filter_map(|l| project.layer(*l)).flat_map(|l| l.markers.clone()).collect()
}

fn marked_clips(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!on_targets(app).is_empty(), "no_markers")
}

fn marked_comp(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(app.comp().is_some_and(|c| !c.markers.is_empty()), "no_comp_markers")
}

fn beside(app: &App, way: i64) -> Option<Marker> {
    let now = app.session.frame;
    let all = app.shown_markers().into_iter().filter(|m| m.frame >= Frame(0) && (m.frame - now).0 * way > 0);
    all.min_by_key(|m| (m.frame - now).0.abs())
}

fn go(app: &mut App, way: i64) -> Result<(), EditError> {
    app.session.playing = false;
    if let Some(marker) = beside(app, way) {
        app.go_to(marker.frame);
        app.pick_marker(marker.id, false);
    }
    Ok(())
}

fn with_length(app: &App) -> Option<Marker> {
    app.picked_markers().into_iter().find(|m| m.length > Frame(0) && m.end() > Frame(0))
}

fn can_set_range(app: &App) -> Result<(), Reason> {
    some_picked(app)?;
    let marker = with_length(app).ok_or(Reason("no_marker_with_length"))?;
    let same = app.comp().is_some_and(|c| (c.range.start, c.range.end) == (marker.frame.max(Frame(0)), marker.end()));
    when(!same, "already_there")
}

impl App {
    /// A marker of the comp where he points in the ruler. One that is there already is only picked.
    pub fn mark_comp(&mut self, at: Frame) -> Result<(), EditError> {
        let Some(comp) = self.comp().cloned() else { return Ok(()) };
        let there = comp.markers.iter().find(|m| m.frame == at).map(|m| m.id);
        let marker = match there {
            Some(marker) => marker,
            None => self.store.edit("km.marker", self.place(), |e| e.add_marker(Thing::Comp(comp.id), at))?,
        };
        self.pick_marker(marker, false);
        Ok(())
    }

    /// The same as an action on `marker` works on: all picked ones when it is one of them, else only itself.
    pub fn markers_with(&self, marker: MarkerId) -> Vec<MarkerId> {
        let picked: Vec<_> = self.picked_markers().iter().map(|m| m.id).collect();
        if picked.contains(&marker) { picked } else { vec![marker] }
    }

    /// Markers follow the pointer, counted from where they were when the drag began. One on a clip stays on it,
    /// one on the comp never goes before 0.
    pub fn move_markers(&mut self, markers: &[MarkerId], by: Frame) -> Result<(), EditError> {
        self.drag_markers("step.move_markers", markers, |marker, last| {
            let to = marker.frame + by;
            marker.frame = last.map_or(to.max(Frame(0)), |(first, end)| to.clamp(first, end - Frame(1)));
        })
    }

    /// All get this much longer. None gets shorter than a point.
    pub fn stretch_markers(&mut self, markers: &[MarkerId], by: Frame) -> Result<(), EditError> {
        self.drag_markers("step.marker_length", markers, |marker, last| {
            let most = last.map_or(marker.length + by, |(_, end)| end - marker.frame);
            marker.length = (marker.length + by).min(most).max(Frame(0));
        })
    }

    /// `change` gets the marker as it was and the clip it is on, from and to.
    fn drag_markers(
        &mut self,
        step: &'static str,
        markers: &[MarkerId],
        change: impl Fn(&mut Marker, Option<(Frame, Frame)>),
    ) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag(step, self.place())?;
        }
        self.store.drag(|e: &mut Edit<'_>| {
            markers.iter().try_for_each(|id| {
                let clip = e.project().marker(*id).and_then(|(_, layer)| layer.map(|l| (l.span.start, l.span.end)));
                change(e.marker(*id)?, clip);
                Ok(())
            })
        })
    }

    /// Makes points in time of them.
    pub fn clear_marker_length(&mut self, markers: &[MarkerId]) -> Result<(), EditError> {
        self.edit_each("step.marker_length", markers, |e, id| {
            e.marker(id)?.length = Frame(0);
            Ok(())
        })
    }

    pub fn color_markers(&mut self, markers: &[MarkerId], color: Option<&str>) -> Result<(), EditError> {
        let color: Option<Arc<str>> = color.map(Into::into);
        self.edit_each("marker.colour", markers, |e, id| {
            e.marker(id)?.color.clone_from(&color);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use crate::timeline::Aim;

    fn two_solids() -> (App, Registry) {
        let (mut app, registry) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_solid", "layer.select_all"] {
            registry.run(id, &mut app).unwrap();
        }
        app.go_to(Frame(10));
        (app, registry)
    }

    fn frames(app: &App) -> Vec<(i64, i64)> {
        app.shown_markers().iter().map(|m| (m.frame.0, m.length.0)).collect()
    }

    #[test]
    fn a_new_marker_goes_on_every_picked_clip_or_on_the_comp() {
        let (mut app, registry) = two_solids();
        registry.run("km.marker", &mut app).unwrap();
        assert_eq!((frames(&app).len(), app.comp().unwrap().markers.len()), (2, 0));
        assert_eq!(app.session.picked.len(), 2, "the clips are still picked");
        app.session.timeline.aim = Some(Aim { over: Over::Ruler, track: None, frame: Frame(0) });
        registry.run("km.marker", &mut app).unwrap();
        assert_eq!((frames(&app).len(), app.comp().unwrap().markers.len()), (3, 1));
        assert!(registry.why_not("km.marker", &app).is_some(), "it is there and picked");
    }

    #[test]
    fn picked_markers_move_grow_get_a_colour_and_go_together() {
        let (mut app, registry) = two_solids();
        registry.run("km.marker", &mut app).unwrap();
        let all: Vec<_> = app.picked_markers().iter().map(|m| m.id).collect();
        app.move_markers(&app.markers_with(all[0]), Frame(-500)).unwrap();
        app.move_markers(&app.markers_with(all[0]), Frame(5)).unwrap();
        app.store.end_drag().unwrap();
        app.stretch_markers(&all, Frame(20)).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(frames(&app), [(15, 20), (15, 20)]);
        app.color_markers(&all, Some("red")).unwrap();
        assert!(app.shown_markers().iter().all(|m| m.color.as_deref() == Some("red")));
        registry.run("marker.range", &mut app).unwrap();
        assert_eq!(app.comp().unwrap().range, app_project::Span { start: Frame(15), end: Frame(35) });
        registry.run("marker.delete", &mut app).unwrap();
        assert!(frames(&app).is_empty());
        registry.run("edit.undo", &mut app).unwrap();
        assert_eq!(frames(&app).len(), 2, "one step for both");
    }

    #[test]
    fn a_marker_never_leaves_its_clip() {
        let (mut app, registry) = two_solids();
        registry.run("km.marker", &mut app).unwrap();
        let all: Vec<_> = app.picked_markers().iter().map(|m| m.id).collect();
        app.move_markers(&all, Frame(9999)).unwrap();
        app.store.end_drag().unwrap();
        app.stretch_markers(&all, Frame(50)).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(frames(&app), [(249, 1), (249, 1)]);
    }

    #[test]
    fn next_and_previous_go_past_one_marker_at_a_time() {
        let (mut app, registry) = two_solids();
        for frame in [10, 30, 60] {
            app.go_to(Frame(frame));
            registry.run("km.marker", &mut app).unwrap();
        }
        registry.run("marker.prev", &mut app).unwrap();
        assert_eq!(app.session.frame, Frame(30));
        registry.run("marker.next", &mut app).unwrap();
        assert_eq!(app.session.frame, Frame(60));
        assert_eq!(registry.why_not("marker.next", &app), Some(Reason("no_marker_after")));
        assert_eq!(app.picked_markers().iter().map(|m| m.frame).collect::<Vec<_>>(), [Frame(60)], "it is picked too");
    }

    #[test]
    fn markers_of_a_clip_that_is_off_still_work_and_those_of_the_comp_stop_at_zero() {
        let (mut app, registry) = two_solids();
        for id in ["km.marker", "km.mute"] {
            registry.run(id, &mut app).unwrap();
        }
        let first = app.shown_markers().first().unwrap().id;
        app.pick_marker(first, false);
        registry.run("marker.delete", &mut app).unwrap();
        assert_eq!(frames(&app).len(), 1);
        app.mark_comp(Frame(5)).unwrap();
        let own = app.comp().unwrap().markers[0].id;
        app.move_markers(&[own], Frame(-50)).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(app.comp().unwrap().markers[0].frame, Frame(0));
    }
}
