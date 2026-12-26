//! Easing between picked keyframes: several layers, one key alone, copying, and what belongs to a drag.

#![cfg(test)]

use app_commands::eases::{EasePart, EaseSide};
use app_commands::{App, Registry};
use app_project::{Address, Ease, KeyId, Swing, SwingKind, Value};
use app_time::Frame;

const FAST: Ease = Ease::Curve([0.1, 0.8, 0.2, 1.0]);
const SLOW: Ease = Ease::Curve([0.8, 0.0, 0.9, 0.2]);

/// Two solids with a position that goes far across and a little down, at 0, 10, 30 and 40. All of it is picked.
struct Bench {
    app: App,
    commands: Registry,
    at: Vec<Address>,
}

impl Bench {
    fn new() -> Self {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_solid", "layer.select_all"] {
            commands.run(id, &mut app).unwrap();
        }
        let at = app.target_values("position");
        app.store
            .edit("setup", app.place(), |e| {
                for at in &at {
                    for (frame, x, y) in [(0, 0.0, 0.0), (10, 100.0, 10.0), (30, 300.0, -20.0), (40, 0.0, 0.0)] {
                        e.set_key(at, Frame(frame), &Value::Pair([x, y]))?;
                    }
                }
                Ok(())
            })
            .unwrap();
        let mut bench = Self { app, commands, at };
        bench.pick(&[0, 1, 2, 3]);
        bench
    }

    fn key(&self, layer: usize, key: usize) -> KeyId {
        self.app.store.project().prop(&self.at[layer]).unwrap().keys[key].id
    }

    /// These keys on both layers.
    fn pick(&mut self, keys: &[usize]) {
        self.app.session.keys = [0, 1].iter().flat_map(|l| keys.iter().map(|k| self.key(*l, *k))).collect();
    }

    fn run(&mut self, command: &str) {
        self.commands.run(command, &mut self.app).unwrap_or_else(|e| panic!("{command}: {e:?}"));
    }

    fn grey(&self, command: &str) -> Option<&'static str> {
        self.commands.why_not(command, &self.app).map(|r| r.0)
    }

    fn give(&mut self, ease: Ease) {
        self.app.give_ease(&[ease], false).unwrap();
    }

    fn ease(&self, layer: usize, key: usize, number: usize) -> Ease {
        self.app.store.project().prop(&self.at[layer]).unwrap().ease(self.key(layer, key), number).unwrap()
    }

    /// The four numbers of a curve on the first layer.
    fn curve(&self, key: usize) -> [f64; 4] {
        let Ease::Curve(p) = self.ease(0, key, 0) else { panic!("not a curve") };
        p.map(|n| (n * 100.0).round() / 100.0)
    }
}

#[test]
fn an_ease_goes_to_every_picked_way_on_all_picked_layers_in_one_step() {
    let mut b = Bench::new();
    b.pick(&[0, 1, 3]);
    let steps = b.app.store.revision();
    b.give(FAST);
    for layer in [0, 1] {
        assert!(b.ease(layer, 0, 0).is_like(&FAST) && b.ease(layer, 0, 1).is_like(&FAST));
        assert!(b.ease(layer, 1, 0).is_linear() && b.ease(layer, 2, 0).is_linear(), "the last one has no neighbour");
    }
    assert!(b.app.store.revision() > steps);
    b.run("edit.undo");
    assert!((0..2).all(|l| b.ease(l, 0, 0).is_linear()), "one step");
}

#[test]
fn a_locked_track_is_left_alone() {
    let mut b = Bench::new();
    let track = b.app.comp().unwrap().tracks[0].id;
    b.app.store.edit("lock", b.app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    b.give(FAST);
    let eased = [0, 1].map(|l| b.ease(l, 0, 0).is_like(&FAST));
    assert_eq!(eased.iter().filter(|e| **e).count(), 1);
}

#[test]
fn one_key_alone_is_its_way_in_and_its_way_out() {
    let mut b = Bench::new();
    b.pick(&[1]);
    let parts: Vec<_> = b.app.eased().iter().map(|s| s.part).collect();
    assert_eq!(parts, [EasePart::Arriving, EasePart::Leaving, EasePart::Arriving, EasePart::Leaving]);
    b.give(FAST);
    assert_eq!(b.curve(0), [0.33, 0.33, 0.2, 1.0], "it arrives as the curve does");
    assert_eq!(b.curve(1), [0.1, 0.8, 0.67, 0.67], "and leaves as it does");
    assert!(b.app.eases_now().unwrap()[0].is_like(&FAST), "he sees the two sides as one");
    b.run("key.hold");
    assert_eq!((b.ease(0, 1, 0), b.ease(0, 0, 0) == Ease::Hold), (Ease::Hold, false), "it holds what comes after");
    b.run("key.hold");
    assert_eq!(b.curve(1), [0.1, 0.8, 0.67, 0.67], "and goes on as before");
    let spring = Ease::Swing(Swing::new(SwingKind::Spring));
    b.give(spring);
    assert!(b.ease(0, 0, 0) == spring && b.ease(0, 1, 0) != spring, "it swings on the way to it");
}

#[test]
fn hold_is_grey_where_nothing_comes_after() {
    let mut b = Bench::new();
    b.pick(&[3]);
    assert_eq!(b.grey("key.hold"), Some("no_next_keyframe"));
    b.pick(&[0]);
    assert_eq!((b.grey("key.hold"), b.grey("ease.join")), (None, Some("no_single_keyframe")));
}

#[test]
fn several_copied_ones_are_pasted_in_the_same_order_and_over_again() {
    let mut b = Bench::new();
    b.pick(&[0, 1]);
    b.give(FAST);
    b.pick(&[1, 2]);
    b.give(SLOW);
    b.pick(&[0, 1, 2]);
    b.run("ease.copy");
    b.pick(&[0, 1, 2, 3]);
    b.give(Ease::LINEAR);
    b.run("ease.paste");
    for layer in [0, 1] {
        let now: Vec<_> = (0..3).map(|k| b.ease(layer, k, 0)).collect();
        assert!(now[0].is_like(&FAST) && now[1].is_like(&SLOW) && now[2].is_like(&FAST));
    }
    assert_eq!(b.grey("ease.paste"), Some("already_so"));
}

#[test]
fn turned_around_twice_is_as_before() {
    let mut b = Bench::new();
    assert_eq!(b.grey("ease.reverse"), Some("already_so"), "a straight line is the same backwards");
    b.give(FAST);
    b.run("ease.reverse");
    assert!(b.ease(0, 0, 0).is_like(&FAST.reversed()));
    b.run("ease.reverse");
    assert!(b.ease(0, 0, 0).is_like(&FAST));
    b.pick(&[1]);
    b.run("ease.reverse");
    assert_eq!((b.curve(0), b.curve(1)), ([0.1, 0.8, 0.9, 0.2], [0.8, 0.0, 0.2, 1.0]), "its two sides change places");
}

#[test]
fn only_x_or_only_y_when_he_wants_that() {
    let mut b = Bench::new();
    b.pick(&[0, 1]);
    b.app.session.eased.only = Some(1);
    b.give(FAST);
    assert!(b.ease(0, 0, 0).is_linear() && b.ease(1, 0, 1).is_like(&FAST));
    let one = b.app.eased()[0].clone();
    assert_eq!(b.app.eased_number(&one), 1);
    b.app.session.eased.only = None;
    assert_eq!(b.app.eased_number(&one), 0, "it goes furthest across");
}

#[test]
fn a_handle_that_is_pulled_starts_from_where_it_was_and_can_be_taken_back() {
    let mut b = Bench::new();
    b.pick(&[0, 1]);
    b.give(FAST);
    for to in [[0.5, 0.5], [2.0, -1.5]] {
        b.app.pull_ease(EaseSide::Leaving, to).unwrap();
    }
    assert_eq!(b.curve(0), [1.0, -1.5, 0.2, 1.0], "the time stays between the keys");
    b.app.store.cancel_drag().unwrap();
    assert!(b.ease(0, 0, 0).is_like(&FAST));
    b.app.pull_ease(EaseSide::Arriving, [0.4, 1.3]).unwrap();
    b.app.store.end_drag().unwrap();
    assert_eq!(b.curve(0), [0.1, 0.8, 0.4, 1.3]);
}

#[test]
fn joined_sides_have_the_same_speed_through_the_key() {
    let mut b = Bench::new();
    b.pick(&[1]);
    b.run("ease.join");
    b.app.pull_ease(EaseSide::Leaving, [0.25, 0.75]).unwrap();
    b.app.store.end_drag().unwrap();
    let speed = |b: &Bench, from: f64, to: f64| {
        let value = |f| b.app.store.project().prop(&b.at[0]).unwrap().keyed_value(f).numbers()[0];
        (value(to) - value(from)) / (to - from)
    };
    let (before, after) = (speed(&b, 9.99, 10.0), speed(&b, 10.0, 10.01));
    assert!((before - after).abs() < 0.5 && after > 20.0, "{before} {after}");
}

#[test]
fn the_dropper_takes_the_easing_of_another_value() {
    let mut b = Bench::new();
    b.pick(&[2, 3]);
    b.give(SLOW);
    b.pick(&[0, 1]);
    b.run("ease.pick");
    assert!(b.app.session.eased.picking);
    let (at, from) = (b.at[1].clone(), b.key(1, 2));
    b.app.take_ease_from(&at, from).unwrap();
    assert!(!b.app.session.eased.picking && b.ease(0, 0, 0).is_like(&SLOW) && b.ease(1, 0, 0).is_like(&SLOW));
}

#[test]
fn what_he_keeps_is_what_he_sees_and_gives_it_back() {
    let mut b = Bench::new();
    b.pick(&[0, 1]);
    b.give(FAST);
    let count = b.app.shelf.eases.all().len();
    b.run("ease.keep");
    let kept = b.app.shelf.eases.all()[count].eases.clone();
    assert_eq!(kept.len(), 1, "both numbers go the same way");
    b.pick(&[2, 3]);
    b.app.give_ease(&kept, false).unwrap();
    assert!(b.ease(1, 2, 1).is_like(&FAST));
}
