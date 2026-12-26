//! Fades at the ends of clips, and clips that go over into the next.

#![cfg(test)]

use app_commands::cuts::{Cut, End};
use app_commands::{App, OnFade, Registry, Shift};
use app_project::{Layer, LayerId, LayerKind, MediaFacts, MediaKind, Name, Place, Span};
use app_time::{Fps, Frame};

struct Bench {
    app: App,
    commands: Registry,
    clips: Vec<LayerId>,
}

/// On one track that is closed: solids from and to these frames, or a film of 10 seconds from this place in it.
fn bench(clips: &[(i64, i64, Option<f64>)]) -> Bench {
    let (mut app, commands) = (App::default(), Registry::default());
    commands.run("comp.new", &mut app).unwrap();
    commands.run("mode.edit", &mut app).unwrap();
    let comp = app.comp().unwrap().id;
    let made = app.store.edit("setup", Place::default(), |e| {
        e.comp(comp)?.fps = Fps::FPS_25;
        let track = e.comp(comp)?.tracks[0].id;
        let (kind, fps) = (MediaKind::Video, Some(Fps::FPS_25));
        let facts = MediaFacts { kind, size: [64, 64], fps, seconds: 10.0, has_sound: true };
        let media = e.add_media("a.mov", "a.mov", facts);
        let mut add = |(start, end, film): &(i64, i64, Option<f64>)| {
            let span = Span { start: Frame(*start), end: Frame(*end) };
            let kind = if film.is_some() { LayerKind::Video { media } } else { LayerKind::Solid };
            let layer = e.add_layer(comp, track, span, kind, Name::Source)?;
            e.layer(layer)?.source_start = film.unwrap_or(0.0);
            Ok(layer)
        };
        clips.iter().map(&mut add).collect::<Result<Vec<_>, _>>()
    });
    let clips = made.unwrap();
    app.pick(clips.clone());
    Bench { app, commands, clips }
}

impl Bench {
    fn run(&mut self, id: &str) {
        self.commands.run(id, &mut self.app).unwrap();
    }

    fn layer(&self, n: usize) -> &Layer {
        self.app.store.project().layer(self.clips[n]).unwrap()
    }

    /// Start, end and the two fades of each clip that is left.
    fn read(&self) -> Vec<[i64; 4]> {
        let one = |l: &Layer| [l.span.start.0, l.span.end.0, l.fades.start.long.0, l.fades.finish.long.0];
        self.clips.iter().filter_map(|l| self.app.store.project().layer(*l)).map(|l| one(l)).collect()
    }

    fn crosses(&self) -> usize {
        self.app.comp().unwrap().crosses().len()
    }

    /// How much is there on these frames.
    fn seen(&self, n: usize, frames: &[f64]) -> Vec<f64> {
        let layer = self.layer(n);
        frames.iter().map(|f| (self.app.comp().unwrap().faded(layer, *f).picture() * 1000.0).round() / 1000.0).collect()
    }

    fn cut(&mut self, n: usize, cut: Cut, by: i64) {
        let comp = self.app.comp().unwrap();
        let plan =
            app_commands::cuts::plan(self.app.store.project(), comp, &[self.clips[n]], (cut, Frame(by)), &|_| false);
        self.app.cut_clips(cut, &plan).unwrap();
    }

    fn moved(&mut self, n: usize, by: i64) {
        self.app.move_clips(&[self.clips[n]], Shift { by: Frame(by), up: 0 }, Shift::default()).unwrap();
        self.app.store.end_drag().unwrap();
    }
}

#[test]
fn every_picked_clip_fades() {
    let mut b = bench(&[(0, 100, None), (120, 200, None), (220, 230, None)]);
    let steps = b.app.store.steps();
    b.run("fade.in");
    b.run("fade.out");
    assert_eq!(b.app.store.steps(), steps + 2);
    assert_eq!(b.read(), [[0, 100, 25, 25], [120, 200, 25, 25], [220, 230, 10, 0]], "no longer than the clip");
    assert_eq!(b.seen(0, &[0.0, 12.5, 25.0, 50.0, 75.0, 87.5, 100.0]), [0.0, 0.5, 1.0, 1.0, 1.0, 0.5, 0.0]);
    assert!(b.commands.why_not("fade.in", &b.app).is_some());
    // The handles: all by the same amount, each as far as it can, and one step.
    let clips = b.clips.clone();
    for by in [10, 60, -5] {
        b.app.pull_fades(&clips, End::Finish, Frame(by)).unwrap();
    }
    b.app.store.end_drag().unwrap();
    assert_eq!(b.read(), [[0, 100, 25, 20], [120, 200, 25, 20], [220, 230, 10, 0]]);
    b.app.bend_fades(&clips, End::Start, 1.0).unwrap();
    b.app.store.end_drag().unwrap();
    assert!(b.seen(0, &[12.5])[0] > 0.8);
    b.app.clear_fade(OnFade::Bend(clips[1], End::Start)).unwrap();
    assert_eq!(b.seen(0, &[12.5]), [0.5]);
    b.app.clear_fade(OnFade::Long(clips[1], End::Start)).unwrap();
    assert_eq!(b.seen(0, &[0.0]), [1.0]);
}

#[test]
fn a_fade_goes_along_with_its_end() {
    let mut b = bench(&[(0, 100, None)]);
    b.run("fade.in");
    b.run("fade.out");
    b.cut(0, Cut::Trim(End::Finish), -40);
    assert_eq!(b.seen(0, &[35.0, 47.5, 60.0]), [1.0, 0.5, 0.0]);
    // Shorter than both: the one at the start first, and all of it again when there is room.
    b.cut(0, Cut::Trim(End::Finish), -30);
    assert_eq!(b.layer(0).fades_now().finish.long, Frame(5));
    b.cut(0, Cut::Trim(End::Finish), 70);
    assert_eq!(b.read(), [[0, 100, 25, 25]]);
    // A piece from the middle has none.
    b.app.session.frame = Frame(50);
    b.run("layer.split");
    assert_eq!(b.read(), [[0, 50, 25, 0]]);
    let last = b.app.comp().unwrap().layers().find(|l| l.span.start == Frame(50)).unwrap();
    assert_eq!([last.fades.start.long, last.fades.finish.long], [Frame(0), Frame(25)]);
}

#[test]
fn two_clips_go_over_into_each_other_and_back() {
    let mut b = bench(&[(0, 100, Some(0.0)), (100, 200, Some(2.0))]);
    b.run("fade.cross");
    assert_eq!((b.read(), b.crosses()), (vec![[0, 113, 0, 0], [88, 200, 25, 0]], 1));
    // The first stands still under the second, and its sound goes down as that of the other comes up.
    assert_eq!((b.seen(0, &[100.0]), b.seen(1, &[88.0, 100.5, 113.0])), (vec![1.0], vec![0.0, 0.5, 1.0]));
    let comp = b.app.comp().unwrap();
    let power: f64 = [0, 1].map(|n| comp.faded(b.layer(n), 95.0).sound().powi(2)).iter().sum();
    assert!((power - 1.0).abs() < 1e-9, "{power}");
    assert!((b.layer(1).source_start - (2.0 - 12.0 / 25.0)).abs() < 1e-9, "the same picture on every frame");
    b.run("fade.remove");
    assert_eq!((b.read(), b.crosses()), (vec![[0, 100, 0, 0], [100, 200, 0, 0]], 0));
    b.app.pull_cross([b.clips[0], b.clips[1]], Frame(10)).unwrap();
    b.app.pull_cross([b.clips[0], b.clips[1]], Frame(41)).unwrap();
    b.app.store.end_drag().unwrap();
    assert_eq!(b.read(), [[0, 121, 0, 0], [80, 200, 41, 0]]);
}

#[test]
fn a_film_goes_no_further_than_it_is_long() {
    // The first ends with its film, and the second has 5 frames before it begins.
    let mut b = bench(&[(0, 100, Some(6.0)), (100, 200, Some(0.2))]);
    b.run("fade.cross");
    assert_eq!(b.read(), [[0, 100, 0, 0], [95, 200, 5, 0]]);
    assert!(b.commands.why_not("fade.cross", &b.app).is_some(), "there is no more");
    let b = bench(&[(0, 100, Some(6.0)), (100, 200, Some(0.0))]);
    assert_eq!(b.commands.why_not("fade.cross", &b.app).unwrap().0, "no_more_film");
}

#[test]
fn a_crossfade_lives_on_when_clips_are_moved_and_trimmed() {
    let two = || {
        let mut b = bench(&[(0, 100, None), (100, 200, None), (200, 300, None)]);
        b.app.pull_cross([b.clips[0], b.clips[1]], Frame(20)).unwrap();
        b.app.store.end_drag().unwrap();
        assert_eq!(b.read(), [[0, 110, 0, 0], [90, 200, 20, 0], [200, 300, 0, 0]]);
        b
    };
    let after = |cut: Cut, n: usize, by: i64| {
        let mut b = two();
        b.cut(n, cut, by);
        (b.read().iter().map(|l| (l[0], l[1], l[2])).collect::<Vec<_>>(), b.crosses())
    };
    let ripple = after(Cut::Ripple(End::Finish), 0, 10);
    assert_eq!(ripple, (vec![(0, 120, 0), (100, 210, 20), (210, 310, 0)], 1), "what comes after goes along");
    assert_eq!(after(Cut::Roll(End::Finish), 0, 10), (vec![(0, 120, 0), (100, 200, 20), (200, 300, 0)], 1));
    assert_eq!(after(Cut::Slide, 1, 10), (vec![(0, 120, 0), (100, 210, 20), (210, 300, 0)], 1));
    assert_eq!(after(Cut::Trim(End::Start), 1, -5), (vec![(0, 110, 0), (85, 200, 25), (200, 300, 0)], 1));
    assert_eq!(after(Cut::Trim(End::Start), 1, 30), (vec![(0, 110, 0), (120, 200, 0), (200, 300, 0)], 0));
    assert_eq!(after(Cut::Trim(End::Finish), 0, -5), (vec![(0, 105, 0), (90, 200, 15), (200, 300, 0)], 1));

    let moved = |n: usize, by: i64| {
        let mut b = two();
        b.moved(n, by);
        (b.read().iter().map(|l| (l[0], l[1], l[2])).collect::<Vec<_>>(), b.crosses())
    };
    assert_eq!(moved(0, -5), (vec![(-5, 105, 0), (90, 200, 15), (200, 300, 0)], 1));
    assert_eq!(moved(0, -40), (vec![(-40, 70, 0), (90, 200, 0), (200, 300, 0)], 0), "a plain end again");
    assert_eq!(moved(0, 40), (vec![(40, 150, 0), (130, 200, 20), (200, 300, 0)], 1));
    // Laid over more of the first clip, that one is cut where the fade is whole.
    assert_eq!(moved(1, -30), (vec![(0, 80, 0), (60, 170, 20), (200, 300, 0)], 1));

    // Cut in two, the last piece is the one that goes over.
    let mut b = two();
    b.app.pick([b.clips[0]]);
    b.app.session.frame = Frame(50);
    b.run("layer.split");
    assert_eq!((b.read()[1][2], b.crosses()), (20, 1));
}
