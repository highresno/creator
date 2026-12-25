//! Marking the empty space between clips and closing it.

#![cfg(test)]

use app_commands::keys::{Panel, command_for, key_of};
use app_commands::{App, Reason, Registry};
use app_project::{Address, LayerId, LayerKind, MarkerId, Name, Place, Span, Value};
use app_time::Frame;

type Spans = Vec<(i64, i64)>;

struct Bench {
    app: App,
    registry: Registry,
    clips: Vec<LayerId>,
}

/// Solids from and to these frames, one list for each track, from the lowest.
fn bench(tracks: &[&[(i64, i64)]]) -> Bench {
    let (mut app, registry) = (App::default(), Registry::default());
    registry.run("comp.new", &mut app).unwrap();
    let comp = app.session.comp.unwrap();
    let clips = app.store.edit("setup", Place::default(), |e| {
        let mut made = Vec::new();
        for (number, spans) in tracks.iter().enumerate() {
            while e.comp(comp)?.tracks.len() <= number {
                e.add_track(comp, None)?;
            }
            let track = e.comp(comp)?.tracks[number].id;
            for (start, end) in *spans {
                let span = Span { start: Frame(*start), end: Frame(*end) };
                made.push(e.add_layer(comp, track, span, LayerKind::Solid, Name::Source)?);
            }
        }
        Ok(made)
    });
    Bench { app, registry, clips: clips.unwrap() }
}

impl Bench {
    fn mark(&mut self, track: usize, frame: i64, more: bool) {
        let track = self.app.comp().unwrap().tracks[track].id;
        let gap = self.app.gap_at(track, Frame(frame)).unwrap();
        self.app.pick_gap(gap, more);
    }

    fn pick_tracks(&mut self, numbers: &[usize]) {
        let tracks: Vec<_> = numbers.iter().map(|n| self.app.comp().unwrap().tracks[*n].id).collect();
        self.app.pick_tracks(&tracks, false);
    }

    /// What X does over the timeline.
    fn x(&mut self) -> bool {
        let command = command_for("X", Panel::Timeline, &self.app).unwrap();
        self.registry.run(command, &mut self.app).is_ok()
    }

    fn spans(&self, track: usize) -> Spans {
        let comp = self.app.comp().unwrap();
        let on = comp.layers().filter(|l| l.track == comp.tracks[track].id);
        let mut all: Vec<_> = on.map(|l| (l.span.start.0, l.span.end.0)).collect();
        all.sort_unstable();
        all
    }
}

#[test]
fn a_marked_gap_is_closed_on_its_own_track_in_one_step() {
    let mut b = bench(&[&[(10, 50), (60, 100), (120, 130)], &[(60, 100)]]);
    b.mark(0, 55, false);
    assert!(b.x());
    assert_eq!((b.spans(0), b.spans(1)), (vec![(10, 50), (50, 90), (110, 120)], vec![(60, 100)]));
    assert!(b.app.picked_gaps().is_empty() && !b.x(), "a second press takes nothing more");
    b.app.store.undo();
    b.mark(0, 0, false);
    b.mark(0, 110, true);
    b.registry.run("layer.ripple_delete", &mut b.app).unwrap();
    assert_eq!(b.spans(0), [(0, 40), (50, 90), (90, 100)], "both, and the one between them stays as wide");
    b.app.store.undo();
    assert_eq!(b.spans(0), [(10, 50), (60, 100), (120, 130)]);
}

#[test]
fn only_empty_space_before_a_clip_on_an_open_track_is_a_gap() {
    let mut b = bench(&[&[(10, 50), (60, 100)]]);
    let track = b.app.comp().unwrap().tracks[0].id;
    let at = |b: &Bench, frame| b.app.gap_at(track, Frame(frame)).map(|g| (g.span.start.0, g.span.end.0));
    assert_eq!(
        [-5, 5, 20, 50, 59, 60, 100].map(|f| at(&b, f)),
        [None, Some((0, 10)), None, Some((50, 60)), Some((50, 60)), None, None]
    );
    b.mark(0, 55, false);
    b.app.store.edit("lock", Place::default(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert!(at(&b, 55).is_none() && b.app.picked_gaps().is_empty());
}

#[test]
fn picked_tracks_go_along_and_their_clips_are_never_deleted() {
    let mut b = bench(&[&[(0, 50), (60, 100)], &[(0, 40), (70, 90)], &[(60, 100)]]);
    b.pick_tracks(&[0, 1]);
    b.mark(0, 55, false);
    assert!(b.x());
    assert_eq!([0, 1, 2].map(|t| b.spans(t)), [vec![(0, 50), (50, 90)], vec![(0, 40), (60, 80)], vec![(60, 100)]]);
    assert_eq!(b.app.picked_tracks().len(), 2, "still picked for the next one");
    b.app.store.undo();
    b.mark(2, 10, false);
    assert!(b.x() && b.app.picked_tracks().is_empty(), "on another track they are let go of");
    assert_eq!([0, 1, 2].map(|t| b.spans(t)[0].0), [0, 0, 0]);
    assert_eq!(b.spans(0)[1], (60, 100));
}

#[test]
fn the_same_gap_marked_on_two_picked_tracks_is_closed_once() {
    let mut b = bench(&[&[(0, 50), (60, 100)], &[(0, 50), (60, 100)]]);
    b.pick_tracks(&[0, 1]);
    b.mark(0, 55, false);
    b.mark(1, 55, true);
    assert!(b.x());
    assert_eq!([b.spans(0), b.spans(1)], [vec![(0, 50), (50, 90)], vec![(0, 50), (50, 90)]]);
}

#[test]
fn nothing_moves_when_a_clip_is_in_the_way() {
    // One over the gap, and one that a short clip would jump past.
    for other in [[(0, 100), (100, 120)], [(55, 58), (60, 62)]] {
        let mut b = bench(&[&[(0, 50), (60, 100)], &other]);
        b.pick_tracks(&[0, 1]);
        b.mark(0, 55, false);
        assert_eq!(b.app.stops_closing(&b.app.picked_gaps()).into_iter().collect::<Vec<_>>(), [b.clips[2]]);
        assert_eq!(b.registry.why_not("layer.close_gap", &b.app), Some(Reason("clip_in_the_way")));
        assert!(!b.x());
        assert_eq!((b.spans(0), b.spans(1)), (vec![(0, 50), (60, 100)], other.to_vec()));
    }
}

#[test]
fn keyframes_and_markers_on_the_clips_go_along_and_those_of_the_comp_stay() {
    let mut b = bench(&[&[(0, 50), (60, 100)]]);
    let at = Address::layer(b.clips[1], "opacity");
    b.app.store.edit("k", Place::default(), |e| e.set_key(&at, Frame(70), &Value::Number(5.0))).unwrap();
    b.app.go_to(Frame(80));
    b.registry.run("km.marker", &mut b.app).unwrap();
    b.app.pick([b.clips[1]]);
    b.registry.run("km.marker", &mut b.app).unwrap();
    b.mark(0, 55, false);
    assert!(b.x());
    assert_eq!(b.app.store.project().prop(&at).unwrap().keys[0].frame, Frame(60));
    let on_clip: Vec<(MarkerId, Frame)> =
        b.app.store.project().layer(b.clips[1]).unwrap().markers.iter().map(|m| (m.id, m.frame)).collect();
    assert_eq!((on_clip.len(), on_clip[0].1), (1, Frame(70)));
    assert_eq!((b.app.comp().unwrap().markers[0].frame, b.app.session.frame), (Frame(80), Frame(80)));
}

#[test]
fn x_is_for_the_gap_only_while_it_is_marked() {
    let mut b = bench(&[&[(0, 50), (60, 100)]]);
    b.mark(0, 55, false);
    assert_eq!(command_for("Delete", Panel::Timeline, &b.app), Some("layer.close_gap"));
    assert_eq!((key_of("layer.close_gap"), key_of("layer.ripple_delete")), (Some("X"), Some("Shift+X")));
    b.mark(0, 55, true);
    assert!(b.app.picked_gaps().is_empty(), "with more it is let go of again");
    b.mark(0, 55, false);
    b.registry.run("edit.deselect", &mut b.app).unwrap();
    assert!(b.app.picked_gaps().is_empty());
    b.mark(0, 55, false);
    b.app.pick([b.clips[0]]);
    assert_eq!(command_for("X", Panel::Timeline, &b.app), Some("layer.delete"));
}

#[test]
fn a_clip_on_a_picked_track_that_begins_in_the_gap_is_in_the_way() {
    let mut b = bench(&[&[(0, 50), (60, 100)], &[(0, 40), (70, 90)]]);
    b.pick_tracks(&[0, 1]);
    b.mark(1, 55, false);
    assert_eq!(b.app.stops_closing(&b.app.picked_gaps()).into_iter().collect::<Vec<_>>(), [b.clips[1]]);
    b.mark(0, 55, true);
    assert!(!b.x(), "nor when both are marked: they would not fit together any more");
    b.app.pick([]);
    b.mark(0, 55, false);
    b.mark(1, 55, true);
    assert!(b.x(), "each by itself they close");
    assert_eq!([b.spans(0), b.spans(1)], [vec![(0, 50), (50, 90)], vec![(0, 40), (40, 60)]]);
}
