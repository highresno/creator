//! The volume as a line with points: every pull, on one clip and on several, as one step each.

#![cfg(test)]

use app_commands::value_rows::{RowGroup, ValueRow};
use app_commands::{App, OnLine, Registry};
use app_project::{
    Address, Driver, Key, LayerId, LayerKind, MediaFacts, MediaKind, Name, Place, Project, Span, Store, Thing, Value,
};
use app_time::Frame;

struct Bench {
    app: App,
    commands: Registry,
    clips: [LayerId; 3],
}

impl Bench {
    /// Three sounds from 0 to 100, each on a track of its own.
    fn new() -> Self {
        let (mut app, commands) = (App::default(), Registry::default());
        commands.run("comp.new", &mut app).unwrap();
        let comp = app.comp().unwrap().id;
        let clips = app.store.edit("setup", Place::default(), |e| {
            let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 9.0, has_sound: true };
            let media = e.add_media("a.wav", "a.wav", facts);
            let mut add = || {
                let track = e.add_track(comp, None)?;
                let span = Span { start: Frame(0), end: Frame(100) };
                e.add_layer(comp, track, span, LayerKind::Audio { media }, Name::Source)
            };
            Ok([add()?, add()?, add()?])
        });
        app.pick([]);
        Self { app, commands, clips: clips.unwrap() }
    }

    fn at(&self, clip: usize) -> Address {
        Address::layer(self.clips[clip], "volume")
    }

    fn pick(&mut self, clips: &[usize]) {
        self.app.pick(clips.iter().map(|c| self.clips[*c]).collect::<Vec<_>>());
    }

    fn keys(&self, clip: usize) -> Vec<Key> {
        self.app.store.project().prop(&self.at(clip)).unwrap().keys.clone()
    }

    /// The frame and the volume of each point.
    fn points(&self, clip: usize) -> Vec<(i64, f64)> {
        self.keys(clip).iter().map(|k| (k.frame.0, k.value.number().unwrap())).collect()
    }

    fn base(&self, clip: usize) -> f64 {
        self.app.store.project().prop(&self.at(clip)).unwrap().base.number().unwrap()
    }

    fn with_points(clip: usize, points: &[(i64, f64)]) -> Self {
        let mut bench = Self::new();
        bench.set(clip, points);
        bench
    }

    fn set(&mut self, clip: usize, points: &[(i64, f64)]) {
        let at = self.at(clip);
        let done = self.app.store.edit("setup", Place::default(), |e| {
            points.iter().try_for_each(|(frame, volume)| e.set_key(&at, Frame(*frame), &Value::Number(*volume)))
        });
        done.unwrap();
    }

    fn pull(&mut self, clip: usize, frame: i64, by: f64) {
        let at = self.at(clip);
        // On the way it was somewhere else: that must leave nothing behind.
        self.app.pull_line(&at, Frame(frame), -100.0).unwrap();
        self.app.pull_line(&at, Frame(frame), by).unwrap();
        self.app.store.end_drag().unwrap();
    }

    fn before(&mut self) -> &Project {
        self.app.store.undo();
        self.app.store.project()
    }
}

#[test]
fn a_line_without_points_is_pulled_as_a_whole_on_all_picked_clips() {
    let mut bench = Bench::new();
    bench.pull(0, 50, -6.0);
    assert_eq!([0, 1, 2].map(|c| bench.base(c)), [-6.0, 0.0, 0.0], "only this one when it is not picked");
    bench.pick(&[0, 1, 2]);
    bench.pull(1, 50, 3.0);
    assert_eq!([0, 1, 2].map(|c| bench.base(c)), [-3.0, 3.0, 3.0], "as far, not to the same");
    bench.before();
    assert_eq!([0, 1, 2].map(|c| bench.base(c)), [-6.0, 0.0, 0.0], "one step");
    bench.pull(1, 50, 90.0);
    assert_eq!(bench.base(1), 12.0, "no louder than it can be");
}

#[test]
fn between_two_points_both_go_and_at_the_ends_only_the_last_one() {
    let start = [(10, 0.0), (20, -6.0), (30, -12.0)];
    let mut bench = Bench::with_points(0, &start);
    bench.pull(0, 25, 2.0);
    assert_eq!(bench.points(0), [(10, 0.0), (20, -4.0), (30, -10.0)]);
    bench.before();
    bench.pull(0, 5, 2.0);
    assert_eq!(bench.points(0), [(10, 2.0), (20, -6.0), (30, -12.0)]);
    bench.before();
    bench.pull(0, 90, 2.0);
    assert_eq!(bench.points(0), [(10, 0.0), (20, -6.0), (30, -10.0)]);
}

#[test]
fn a_held_point_is_pulled_alone() {
    let mut bench = Bench::with_points(0, &[(10, 0.0), (20, -6.0)]);
    let key = bench.keys(0)[0].id;
    bench.app.pick_key(bench.clips[0], key, false);
    app_commands::Registry::default().run("key.hold", &mut bench.app).unwrap();
    assert!(bench.keys(0)[0].hold && !bench.keys(0)[1].hold);
    bench.pull(0, 15, 2.0);
    assert_eq!(bench.points(0), [(10, 2.0), (20, -6.0)]);
}

#[test]
fn a_click_makes_a_point_that_changes_nothing_you_hear() {
    let mut bench = Bench::with_points(0, &[(10, 0.0), (30, -12.0)]);
    let at = bench.at(0);
    bench.app.add_points(&at, Frame(20)).unwrap();
    assert_eq!(bench.points(0), [(10, 0.0), (20, -6.0), (30, -12.0)]);
    let new = bench.keys(0)[1].id;
    assert_eq!(bench.app.session.keys.iter().copied().collect::<Vec<_>>(), [new], "it is what is picked");
    // Three picked, one of them not there at that time.
    bench.pick(&[0, 1, 2]);
    let away = bench.clips[2];
    let span = Span { start: Frame(200), end: Frame(210) };
    bench.app.store.edit("setup", Place::default(), |e| e.layer(away).map(|l| l.span = span)).unwrap();
    bench.app.add_points(&at, Frame(50)).unwrap();
    assert_eq!([0, 1, 2].map(|c| bench.keys(c).len()), [4, 1, 0]);
    assert_eq!((bench.app.session.keys.len(), bench.app.session.picked.len()), (2, 3));
}

#[test]
fn points_move_in_time_and_in_volume_and_stay_within_what_there_is() {
    let mut bench = Bench::with_points(0, &[(10, 0.0), (20, -6.0)]);
    bench.set(1, &[(10, -50.0)]);
    let (keys, at) = ([bench.keys(0)[0].id, bench.keys(1)[0].id], bench.at(0));
    bench.app.pick_key(bench.clips[0], keys[0], false);
    bench.app.pick_key(bench.clips[1], keys[1], true);
    let picked = bench.app.picked_keys();
    bench.app.move_points(&picked, &at, Frame(3), -20.0).unwrap();
    assert_eq!((bench.points(0), bench.points(1)), (vec![(13, -20.0), (20, -6.0)], vec![(13, -60.0)]));
    bench.app.move_points(&picked, &at, Frame(3), -1.0).unwrap();
    bench.app.store.end_drag().unwrap();
    assert_eq!((bench.points(0), bench.points(1)), (vec![(13, -1.0), (20, -6.0)], vec![(13, -51.0)]));
    bench.before();
    assert_eq!((bench.points(0), bench.points(1)), (vec![(10, 0.0), (20, -6.0)], vec![(10, -50.0)]), "one step");
}

#[test]
fn a_picked_keyframe_of_another_value_moves_in_time_only() {
    let mut bench = Bench::with_points(0, &[(10, 0.0)]);
    bench.commands.run("layer.new_solid", &mut bench.app).unwrap();
    let solid = bench.app.session.active.unwrap();
    let turn = Address::layer(solid, "opacity");
    bench.app.store.edit("setup", Place::default(), |e| e.set_key(&turn, Frame(10), &Value::Number(50.0))).unwrap();
    let other = bench.app.store.project().prop(&turn).unwrap().keys[0].id;
    let (own, at) = (bench.keys(0)[0].id, bench.at(0));
    bench.app.pick_key(bench.clips[0], own, false);
    bench.app.pick_key(solid, other, true);
    let picked = bench.app.picked_keys();
    bench.app.move_points(&picked, &at, Frame(5), -6.0).unwrap();
    bench.app.store.end_drag().unwrap();
    assert_eq!(bench.points(0), [(15, -6.0)]);
    let key = bench.app.store.project().prop(&turn).unwrap().keys[0].clone();
    assert_eq!((key.frame, key.value), (Frame(15), Value::Number(50.0)));
}

#[test]
fn backspace_on_a_point_is_about_that_point_and_beside_them_about_the_whole_line() {
    let mut bench = Bench::with_points(0, &[(10, -3.0), (20, -6.0), (30, -9.0)]);
    let (at, ids) = (bench.at(0), bench.keys(0).iter().map(|k| k.id).collect::<Vec<_>>());
    let reset = |bench: &mut Bench, line| {
        bench.app.session.pointed.value = Some(at.clone());
        bench.app.session.pointed.line = Some(line);
        bench.app.reset_pointed().unwrap();
    };
    reset(&mut bench, OnLine::Point(ids[1]));
    assert_eq!(bench.points(0), [(10, -3.0), (20, 0.0), (30, -9.0)]);
    bench.before();
    let first = bench.clips[0];
    bench.app.pick_key(first, ids[0], false);
    bench.app.pick_key(first, ids[1], true);
    reset(&mut bench, OnLine::Point(ids[1]));
    assert_eq!(bench.points(0), [(10, 0.0), (20, 0.0), (30, -9.0)], "all picked ones");
    reset(&mut bench, OnLine::Point(ids[2]));
    assert_eq!(bench.points(0), [(10, 0.0), (20, 0.0), (30, 0.0)], "one that is not picked goes alone");
    bench.set(1, &[(10, -3.0)]);
    bench.pick(&[0, 1]);
    assert!(!bench.app.is_line_as_new(&at));
    reset(&mut bench, OnLine::Beside);
    assert_eq!((bench.points(0), bench.points(1), bench.base(0)), (vec![], vec![], 0.0));
    assert!(bench.app.is_line_as_new(&at));
}

#[test]
fn a_locked_clip_and_one_that_follows_another_value_stay_as_they_are() {
    let mut bench = Bench::new();
    let (free, follows) = (bench.at(0), bench.at(1));
    let locked = bench.app.comp().unwrap().layer(bench.clips[2]).unwrap().track;
    bench.pick(&[0, 1, 2]);
    let done = bench.app.store.edit("setup", Place::default(), |e| {
        let source = Address { owner: Thing::Layer(bench.clips[2]), param: free.param.clone() };
        e.prop(&follows)?.drivers = vec![Driver { source, component: None, source_component: None }];
        e.track(locked)?.locked = true;
        Ok(())
    });
    done.unwrap();
    assert!(bench.app.is_free_to_draw(&free) && !bench.app.is_free_to_draw(&follows));
    bench.pull(0, 50, -6.0);
    assert_eq!([0, 1, 2].map(|c| bench.base(c)), [-6.0, 0.0, 0.0]);
    // Nor do its points go up and down with those of the others: only in time.
    bench.set(0, &[(10, 0.0)]);
    bench.set(1, &[(10, -3.0)]);
    bench.app.session.keys = [bench.keys(0)[0].id, bench.keys(1)[0].id].into();
    let picked = bench.app.picked_keys();
    bench.app.move_points(&picked, &free, Frame(5), -6.0).unwrap();
    bench.app.store.end_drag().unwrap();
    assert_eq!((bench.points(0), bench.points(1)), (vec![(15, -6.0)], vec![(15, -3.0)]));
}

#[test]
fn what_he_changed_without_a_key_is_gone_when_the_line_is_pulled() {
    let mut bench = Bench::with_points(0, &[(10, 0.0), (30, 0.0)]);
    let at = bench.at(0);
    let shown = |b: &Bench| b.app.store.project().prop(&at).unwrap().keyed_value(20.0);
    bench.app.go_to(Frame(20));
    bench.app.set_value(&at, |_| Value::Number(-40.0)).unwrap();
    assert_eq!((bench.keys(0).len(), shown(&bench)), (2, Value::Number(-40.0)));
    bench.pull(0, 20, -6.0);
    assert_eq!((bench.points(0), shown(&bench)), (vec![(10, -6.0), (30, -6.0)], Value::Number(-6.0)));
}

#[test]
fn a_row_gets_its_height_with_those_that_are_picked() {
    let mut bench = Bench::new();
    let [first, second, third] = bench.clips;
    bench.app.open_value(first, &bench.at(0));
    let row = bench.app.rows_of(bench.app.store.project().layer(first).unwrap()).pop().unwrap();
    bench.app.set_row_height(first, &row, Some(50.0));
    bench.pick(&[1, 2]);
    bench.app.open_value(second, &bench.at(1));
    let row = bench.app.rows_of(bench.app.store.project().layer(second).unwrap()).pop().unwrap();
    bench.app.set_row_height(second, &row, Some(120.0));
    bench.app.set_row_height(second, &ValueRow::Time, Some(90.0));
    let heights = &bench.app.session.timeline.heights;
    assert_eq!([first, second, third].map(|l| heights.get(&l).copied()), [Some(50.0), Some(120.0), Some(120.0)]);
}

#[test]
fn all_other_rows_of_values_share_one_height_also_in_the_next_project() {
    let mut bench = Bench::new();
    let [first, second, _] = bench.clips;
    let row =
        |layer| ValueRow::Value { at: Address::layer(layer, "position"), group: RowGroup::Transform, inside: false };
    bench.app.set_row_height(first, &row(first), Some(60.0));
    assert_eq!(bench.app.session.timeline.values_height, Some(60.0));
    bench.app.set_row_height(second, &row(second), Some(40.0));
    assert_eq!(bench.app.session.timeline.values_height, Some(40.0));
    assert!(bench.app.session.timeline.heights.is_empty(), "the sound has its own");
    bench.app.take_project(Store::default());
    assert_eq!(bench.app.session.timeline.values_height, Some(40.0));
    bench.app.session.pointed.edge = Some((second, row(second)));
    bench.app.reset_pointed().unwrap();
    assert_eq!(bench.app.session.timeline.values_height, None);
}
