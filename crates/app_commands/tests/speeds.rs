//! The time of clips: what is done to one is done to all picked, and what happens to the clips after them.

#![cfg(test)]

use app_commands::{App, OnTime, Registry, TimelineTool};
use app_project::clip_time::read_places;
use app_project::{LayerId, LayerKind, MediaFacts, MediaKind, Name, Place, Span};
use app_time::{Fps, Frame};

struct Bench {
    app: App,
    commands: Registry,
    /// Two tracks, each with a clip from 0 to 100 and one right after it to 150.
    clips: [LayerId; 2],
    after: [LayerId; 2],
}

/// Each second of film is a second of the comp, and the films are 20 seconds.
const SECOND: i64 = 25;

impl Bench {
    fn new() -> Self {
        let (mut app, commands) = (App::default(), Registry::default());
        commands.run("comp.new", &mut app).unwrap();
        // Clips are after each other on closed tracks.
        commands.run("mode.edit", &mut app).unwrap();
        let comp = app.comp().unwrap().id;
        let made = app.store.edit("setup", Place::default(), |e| {
            e.comp(comp)?.fps = Fps::FPS_25;
            let facts = MediaFacts {
                kind: MediaKind::Video,
                size: [64, 64],
                fps: Some(Fps::FPS_25),
                seconds: 20.0,
                has_sound: true,
            };
            let media = e.add_media("a.mov", "a.mov", facts);
            let mut add = || {
                let track = e.add_track(comp, None)?;
                let mut clip = |start, end| {
                    let span = Span { start: Frame(start), end: Frame(end) };
                    e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)
                };
                Ok((clip(0, 100)?, clip(100, 150)?))
            };
            Ok([add()?, add()?])
        });
        let [(a, x), (b, y)] = made.unwrap();
        app.pick([a, b]);
        Self { app, commands, clips: [a, b], after: [x, y] }
    }

    fn with(tool: TimelineTool) -> Self {
        let mut bench = Self::new();
        bench.app.session.timeline.tool = tool;
        bench
    }

    fn run(&mut self, id: &str) {
        self.commands.run(id, &mut self.app).unwrap();
    }

    fn at(&mut self, frame: i64) {
        self.app.session.frame = Frame(frame);
    }

    fn span(&self, layer: LayerId) -> [i64; 2] {
        let span = self.app.store.project().layer(layer).unwrap().span;
        [span.start.0, span.end.0]
    }

    /// The moment of the film at a frame, in frames of it.
    fn shows(&self, layer: LayerId, frame: i64) -> i64 {
        let layer = self.app.store.project().layer(layer).unwrap();
        (layer.source_time(frame as f64, Fps::FPS_25) * SECOND as f64).round() as i64
    }

    /// The time of each point in frames, and its place in the film.
    fn points(&self, layer: LayerId) -> Vec<[i64; 2]> {
        let (now, _) = self.app.time_of(layer).unwrap();
        let whole = |seconds: f64| (seconds * SECOND as f64).round() as i64;
        now.points().iter().map(|p| [whole(p.at), whole(p.film)]).collect()
    }

    fn id(&self, layer: LayerId, point: usize) -> u32 {
        self.app.time_of(layer).unwrap().0.points()[point].id
    }
}

#[test]
fn half_speed_on_one_is_half_speed_on_all_picked_and_selection_stops_at_the_next_clip() {
    let mut b = Bench::new();
    let [one, two] = b.clips;
    b.app.set_speed(one, 0, 0.5, false).unwrap();
    for clip in [one, two] {
        assert_eq!((b.span(clip), b.shows(clip, 80)), ([0, 100], 40), "the rest is hidden");
        assert_eq!(b.points(clip), [[0, 0], [200, 100]]);
    }
    assert_eq!(b.span(b.after[0]), [100, 150]);
    b.run("edit.undo");
    assert_eq!([b.shows(one, 80), b.shows(two, 80)], [80, 80], "one step");
    b.app.set_speed(one, 0, 2.0, false).unwrap();
    assert_eq!((b.span(one), b.span(b.after[0])), ([0, 50], [100, 150]));
}

#[test]
fn ripple_moves_what_comes_after() {
    let mut b = Bench::with(TimelineTool::Ripple);
    b.app.set_speed(b.clips[0], 0, 0.5, false).unwrap();
    for i in 0..2 {
        assert_eq!((b.span(b.clips[i]), b.span(b.after[i])), ([0, 200], [200, 250]));
    }
    b.app.set_speed(b.clips[0], 0, 2.0, false).unwrap();
    assert_eq!((b.span(b.clips[1]), b.span(b.after[1])), ([0, 50], [50, 100]));
}

#[test]
fn a_pull_is_one_step_counted_from_where_it_began() {
    let mut b = Bench::with(TimelineTool::Ripple);
    let one = b.clips[0];
    let steps = b.app.store.steps();
    for speed in [0.9, 0.3, 0.5] {
        b.app.set_speed(one, 0, speed, true).unwrap();
    }
    b.app.store.end_drag().unwrap();
    assert_eq!((b.span(one), b.span(b.after[0]), b.app.store.steps()), ([0, 200], [200, 250], steps + 1));
}

#[test]
fn he_types_back_and_forth_from_the_end() {
    let mut b = Bench::with(TimelineTool::Ripple);
    b.app.type_places(b.clips[0], OnTime::End, &read_places("-2 +5 -1")).unwrap();
    let wanted = [[0, 0], [100, 100], [150, 50], [275, 175], [300, 150]];
    assert_eq!((b.points(b.clips[0]), b.points(b.clips[1])), (wanted.to_vec(), wanted.to_vec()));
    assert_eq!(b.span(b.after[0]), [300, 350]);
    // There at once, and played again.
    b.at(120);
    b.run("speed.jump");
    assert_eq!(b.points(b.clips[1])[1..3], [[100, 100], [100, 50]]);
    let layer = b.clips[0];
    b.app.session.pointed.time = Some((layer, OnTime::Line { stretch: 1, at: 4.0 }));
    b.run("speed.play");
    assert_eq!(b.points(b.clips[1]), wanted);
}

#[test]
fn the_picture_stands_still_from_the_playhead_and_goes_on() {
    let mut b = Bench::with(TimelineTool::Ripple);
    b.at(40);
    b.run("speed.freeze");
    for i in 0..2 {
        assert_eq!((b.span(b.clips[i]), b.span(b.after[i])), ([0, 150], [150, 200]));
        assert_eq!([30, 60, 100].map(|f| b.shows(b.clips[i], f)), [30, 40, 50]);
    }
    b.run("speed.normal");
    assert_eq!((b.span(b.clips[0]), b.shows(b.clips[0], 60)), ([0, 100], 60));
    assert!(b.app.store.project().layer(b.clips[0]).unwrap().time.is_plain());
}

#[test]
fn backwards_shows_the_same_film_the_other_way_and_back_again() {
    let mut b = Bench::new();
    b.run("speed.reverse");
    for clip in b.clips {
        assert_eq!((b.span(clip), b.shows(clip, 0), b.shows(clip, 75)), ([0, 100], 100, 25));
    }
    b.run("speed.reverse");
    assert_eq!(b.shows(b.clips[1], 75), 75);
}

#[test]
fn several_points_are_picked_moved_and_deleted_together() {
    let mut b = Bench::new();
    let [one, two] = b.clips;
    b.app.add_times(one, 2.0, None).unwrap();
    assert_eq!(
        (b.points(one), b.points(two)),
        (vec![[0, 0], [50, 50], [100, 100]], vec![[0, 0], [50, 50], [100, 100]])
    );
    assert_eq!(b.app.session.timeline.times.len(), 2, "the new one on both");
    let id = b.id(one, 1);
    b.app.move_times(one, id, 0.4, -0.4).unwrap();
    b.app.store.end_drag().unwrap();
    assert_eq!((b.points(one)[1], b.points(two)[1]), ([60, 40], [60, 40]));
    b.run("speed.delete");
    assert_eq!((b.points(one).len(), b.points(two).len()), (2, 2));
    let first = b.id(one, 0);
    b.app.pick_time(one, first, false);
    assert!(b.commands.run("speed.delete", &mut b.app).is_err(), "a clip begins somewhere");
}

#[test]
fn what_he_has_locked_and_what_has_no_time_stays() {
    let mut b = Bench::new();
    let two = b.clips[1];
    b.app.pick([]);
    let comp = b.app.comp().unwrap().id;
    let track = b.app.store.project().layer(two).unwrap().track;
    b.app
        .store
        .edit("lock", Place::default(), |e| {
            e.track(track)?.locked = true;
            let over = e.add_track(comp, None)?;
            e.add_layer(comp, over, Span { start: Frame(0), end: Frame(100) }, LayerKind::Solid, Name::own("Solid"))
        })
        .unwrap();
    let all: Vec<_> = b.app.comp().unwrap().layers().map(|l| l.id).collect();
    b.app.pick(all);
    b.app.set_speed(b.clips[0], 0, 2.0, false).unwrap();
    assert_eq!((b.span(b.clips[0]), b.span(two)), ([0, 50], [0, 100]));
}

#[test]
fn it_stops_at_the_next_clip_on_an_open_track_too() {
    let mut b = Bench::new();
    b.run("mode.composite");
    b.app.set_speed(b.clips[0], 0, 0.5, false).unwrap();
    assert_eq!((b.span(b.clips[0]), b.span(b.after[0])), ([0, 100], [100, 150]));
}

#[test]
fn each_goes_backwards_as_fast_as_it_went() {
    let mut b = Bench::with(TimelineTool::Ripple);
    let [one, two] = b.clips;
    b.app.pick([two]);
    b.app.set_speed(two, 0, 2.0, false).unwrap();
    b.app.pick([one, two]);
    b.run("speed.reverse");
    let speed = |l| b.app.time_of(l).unwrap().0.stretch(0).unwrap().speed();
    assert_eq!([speed(one), speed(two)], [-1.0, -2.0]);
}

#[test]
fn only_clips_that_are_at_the_playhead_get_a_point_there() {
    let mut b = Bench::with(TimelineTool::Ripple);
    let (one, next) = (b.clips[0], b.after[0]);
    b.app.pick([one, next]);
    b.at(80);
    // The first one gets shorter, and the next one comes to lie at the playhead.
    b.app.type_places(one, OnTime::Field, &read_places("1")).unwrap();
    assert_eq!((b.points(one)[1], b.points(next).len()), ([25, 25], 2));
}
