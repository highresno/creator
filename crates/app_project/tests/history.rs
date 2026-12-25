//! The promises of the store: everything can be undone, and a change that fails has not happened.

#![cfg(test)]

use app_project::{
    Address, AnyId, CompId, CopyTo, Driver, Edit, EditError, Eval, Family, Key, KeyId, LayerId, LayerKind, MediaFacts,
    MediaKind, Moment, Name, Place, Prop, Span, Store, Thing, TrackId, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

struct Scene {
    store: Store,
    comp: CompId,
    track: TrackId,
    layers: Vec<LayerId>,
}

fn scene(count: usize) -> Scene {
    let mut store = Store::default();
    let (comp, track, layers) = store
        .edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250));
            let track = e.comp(comp)?.tracks[0].id;
            let mut layers = Vec::new();
            for _ in 0..count {
                layers.push(e.add_layer(comp, track, span(0, 250), LayerKind::Solid, Name::own("Solid"))?);
            }
            Ok((comp, track, layers))
        })
        .unwrap();
    Scene { store, comp, track, layers }
}

fn span(start: i64, end: i64) -> Span {
    Span { start: Frame(start), end: Frame(end) }
}

fn follow(source: &Address) -> Driver {
    Driver { component: None, source: source.clone(), source_component: None }
}

impl Scene {
    fn at(&self, layer: usize, param: &str) -> Address {
        Address::layer(self.layers[layer], param)
    }
    fn number(&self, at: &Address, frame: i64) -> f64 {
        self.store.project().value(at, Frame(frame)).unwrap().numbers()[0]
    }
    fn set(&mut self, at: &Address, frame: i64, value: Value) -> Result<(), EditError> {
        self.edit(|e| e.change_value(at, Frame(frame), &value, false))
    }
    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        self.store.edit("test", Place::default(), change)
    }
}

/// Small and repeatable, so a failure can be run again from its seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }
}

fn random_change(scene: &mut Scene, dice: &mut Dice) -> Result<(), EditError> {
    let (comp, track) = (scene.comp, scene.track);
    let project = Arc::clone(scene.store.project());
    let layers: Vec<LayerId> = project.comp(comp).unwrap().layers().map(|l| l.id).collect();
    let pick = |d: &mut Dice| layers.get(d.roll(layers.len().max(1) as u64) as usize).copied();
    let (Some(a), Some(b)) = (pick(dice), pick(dice)) else {
        return scene.store.edit("add", Place::default(), |e| {
            e.add_layer(comp, track, span(0, 10), LayerKind::Solid, Name::own("S")).map(|_| ())
        });
    };
    let frame = Frame(dice.roll(100) as i64);
    let amount = dice.roll(200) as f64;
    let opacity = Address::layer(a, "opacity");
    let other = Address::layer(b, "opacity");
    let what = dice.roll(14);
    scene.store.edit("random", Place { comp: Some(comp), ..Place::default() }, |e| match what {
        0 => e.add_layer(comp, track, span(frame.0, frame.0 + 5), LayerKind::Empty, Name::own("E")).map(|_| ()),
        1 => e.remove(&[Thing::Layer(a)], frame),
        2 | 3 => e.change_value(&opacity, frame, &Value::Number(amount), what == 3),
        4 => e.add_key(&opacity, frame),
        5 => e.add_item(Thing::Layer(a), Family::Effect, "gaussian_blur").map(|_| ()),
        6 => e.add_driver(&opacity, follow(&other)),
        7 => e.set_parent(a, Some(b), frame),
        9 => e.copy_layers(comp, &[CopyTo { layer: a, track, by: frame }]).map(|_| ()),
        10 => e.move_layer(a, frame),
        11 => e.add_mask(comp, Name::own("M"), Some(a)).map(|_| ()),
        12 => e.rename(Thing::Layer(a), "Mine"),
        8 => e.layer(a).map(|l| l.span = span(frame.0, amount as i64)),
        _ => e.add_track(comp, Some(track)).map(|_| ()),
    })
}

#[test]
fn anything_can_be_undone_and_done_again() {
    for seed in 0..40 {
        let mut scene = scene(3);
        let mut dice = Dice(seed);
        let start = Arc::clone(scene.store.project());
        let mut refused = 0;
        for _ in 0..150 {
            let before = Arc::clone(scene.store.project());
            if random_change(&mut scene, &mut dice).is_err() {
                refused += 1;
                assert_eq!(before, *scene.store.project(), "seed {seed}: a refused change left something behind");
            }
        }
        assert!(refused > 0, "the test never tried anything impossible");
        let end = Arc::clone(scene.store.project());
        while scene.store.next_undo().is_some_and(|s| s.name != "setup") {
            scene.store.undo();
        }
        assert!(scene.store.project().same_content(&start), "seed {seed}: undo did not get back");
        while scene.store.redo().is_some() {}
        assert!(scene.store.project().same_content(&end), "seed {seed}: redo did not get there");
    }
}

#[test]
fn a_drag_is_one_step_and_starts_from_the_same_place_every_time() {
    let mut s = scene(1);
    let at = s.at(0, "opacity");
    s.store.begin_drag("value", Place::default()).unwrap();
    for by in [10.0, 20.0, 30.0] {
        s.store
            .drag(|e| {
                let from = e.project().value(&at, Frame(0)).unwrap().numbers()[0];
                e.change_value(&at, Frame(0), &Value::Number(from - by), false)
            })
            .unwrap();
        assert_eq!(s.number(&at, 0), 100.0 - by);
    }
    assert!(s.store.undo().is_none(), "no undo in the middle of a drag");
    assert_eq!(s.set(&at, 0, Value::Number(1.0)), Err(EditError::Busy));
    s.store.end_drag().unwrap();
    s.store.undo().unwrap();
    assert_eq!(s.number(&at, 0), 100.0);
    assert_eq!(s.store.next_undo().unwrap().name, "setup");
}

#[test]
fn a_drag_that_is_held_still_is_nothing_new_to_draw() {
    let mut s = scene(1);
    let at = s.at(0, "opacity");
    s.store.begin_drag("value", Place::default()).unwrap();
    let mut seen = Vec::new();
    for to in [40.0, 40.0, 100.0, 100.0] {
        s.store.drag(|e| e.change_value(&at, Frame(0), &Value::Number(to), false)).unwrap();
        assert_eq!(s.number(&at, 0), to);
        seen.push(s.store.revision());
    }
    assert!(seen[0] == seen[1] && seen[1] < seen[2] && seen[2] == seen[3], "{seen:?}");
}

#[test]
fn a_cancelled_or_empty_change_leaves_no_step() {
    let mut s = scene(1);
    let at = s.at(0, "opacity");
    s.store.begin_drag("value", Place::default()).unwrap();
    s.store.drag(|e| e.change_value(&at, Frame(0), &Value::Number(5.0), false)).unwrap();
    s.store.cancel_drag().unwrap();
    s.set(&at, 0, Value::Number(100.0)).unwrap();
    assert_eq!(s.number(&at, 0), 100.0);
    assert_eq!(s.store.next_undo().unwrap().name, "setup");
}

#[test]
fn steps_that_belong_together_become_one() {
    let mut s = scene(1);
    let layer = s.layers[0];
    let mut nudge = |join| {
        s.store.edit_joined("nudge", Place::default(), Some(join), |e| e.move_layer(layer, Frame(1))).unwrap();
        s.store.project().layer(layer).unwrap().span.start.0
    };
    assert_eq!([nudge(1), nudge(1), nudge(1), nudge(2)], [1, 2, 3, 4]);
    s.store.undo().unwrap();
    assert_eq!(s.store.project().layer(layer).unwrap().span, span(3, 253));
    s.store.undo().unwrap();
    assert_eq!(s.store.project().layer(layer).unwrap().span, span(0, 250));
}

#[test]
fn an_id_is_never_used_again() {
    let mut s = scene(1);
    let (comp, track) = (s.comp, s.track);
    let mut add = || {
        let id = s.edit(|e| e.add_layer(comp, track, span(0, 5), LayerKind::Empty, Name::own("E"))).unwrap();
        s.store.undo().unwrap();
        id
    };
    assert_ne!(add(), add());
}

#[test]
fn a_key_can_be_put_anywhere_with_its_value() {
    let mut s = scene(1);
    let at = s.at(0, "opacity");
    s.edit(|e| e.add_key(&at, Frame(0))).unwrap();
    s.edit(|e| e.set_key(&at, Frame(10), &Value::Number(0.0))).unwrap();
    assert_eq!([0, 5, 10].map(|f| s.number(&at, f)), [100.0, 50.0, 0.0]);
}

#[test]
fn a_driver_copies_one_number_stays_in_range_and_can_not_go_round() {
    let mut s = scene(2);
    let (position, opacity) = (s.at(0, "position"), s.at(1, "opacity"));
    let y_from_opacity = Driver { component: Some(1), ..follow(&opacity) };
    s.edit(|e| e.add_driver(&position, y_from_opacity)).unwrap();
    assert_eq!(s.store.project().value(&position, Frame(0)), Some(Value::Pair([960.0, 100.0])));
    let back = Driver { source_component: Some(1), ..follow(&position) };
    assert!(matches!(s.edit(|e| e.add_driver(&opacity, back)), Err(EditError::Broken(_))));

    let (x, other) = (s.at(1, "position"), s.at(0, "opacity"));
    s.edit(|e| e.add_driver(&other, Driver { source_component: Some(0), ..follow(&x) })).unwrap();
    assert_eq!(s.number(&other, 0), 100.0, "x is 960, opacity ends at 100");
}

#[test]
fn a_long_net_of_drivers_is_quick() {
    let mut s = scene(50);
    let start = std::time::Instant::now();
    let places: Vec<Address> = (0..50).map(|i| s.at(i, "position")).collect();
    s.edit(|e| {
        for (to, from) in places.iter().skip(1).zip(&places) {
            e.add_driver(to, Driver { component: Some(0), source_component: Some(0), ..follow(from) })?;
            e.add_driver(to, Driver { component: Some(1), source_component: Some(0), ..follow(from) })?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(s.store.project().value(&places[49], Frame(0)), Some(Value::Pair([960.0, 960.0])));
    assert!(start.elapsed().as_millis() < 1000, "{:?}", start.elapsed());
}

#[test]
fn a_follower_keeps_its_movement_when_its_source_goes() {
    let mut s = scene(3);
    let (master, follower) = (s.at(0, "opacity"), s.at(1, "opacity"));
    s.edit(|e| {
        e.add_key(&follower, Frame(4))?;
        e.add_key(&master, Frame(0))?;
        e.set_key(&master, Frame(10), &Value::Number(0.0))?;
        e.add_driver(&follower, follow(&master))
    })
    .unwrap();
    let before = [0, 3, 4, 10, 20].map(|f| s.number(&follower, f));
    let going = Thing::Layer(s.layers[0]);
    s.edit(|e| e.remove(&[going], Frame(0))).unwrap();
    assert_eq!([0, 3, 4, 10, 20].map(|f| s.number(&follower, f)), before);
    assert!(s.store.project().prop(&follower).unwrap().drivers.is_empty());
    s.store.undo().unwrap();
    assert!(s.store.project().prop(&master).is_some());
}

fn corner(s: &Scene, layer: usize) -> [i64; 2] {
    let project = s.store.project();
    let at = Moment::new(s.comp, Frame(0));
    let [x, y] = Eval::new(project).layer_matrix(s.layers[layer], at).point([10.0, 20.0]);
    [x.round() as i64, y.round() as i64]
}

#[test]
fn a_child_stays_where_it_is_when_it_gets_or_loses_its_parent() {
    let mut s = scene(2);
    let (parent, child) = (s.layers[0], s.layers[1]);
    let (turn, size, place) = (s.at(0, "rotation"), s.at(0, "scale"), s.at(1, "position"));
    s.set(&turn, 0, Value::Number(30.0)).unwrap();
    s.set(&size, 0, Value::Pair([50.0, 50.0])).unwrap();
    s.set(&place, 0, Value::Pair([300.0, 200.0])).unwrap();
    let before = corner(&s, 1);
    s.edit(|e| e.set_parent(child, Some(parent), Frame(0))).unwrap();
    assert_eq!(corner(&s, 1), before);
    s.set(&turn, 0, Value::Number(90.0)).unwrap();
    let moved = corner(&s, 1);
    assert_ne!(moved, before, "it follows its parent");
    s.edit(|e| e.remove(&[Thing::Layer(parent)], Frame(0))).unwrap();
    assert_eq!(corner(&s, 1), moved);
    assert_eq!(s.store.project().layer(child).unwrap().parent, None);
}

#[test]
fn keys_travel_with_their_layer() {
    let mut s = scene(1);
    let (layer, at) = (s.layers[0], s.at(0, "opacity"));
    s.edit(|e| e.add_key(&at, Frame(0))).unwrap();
    s.edit(|e| e.move_layer(layer, Frame(10))).unwrap();
    assert_eq!(s.store.project().prop(&at).unwrap().keys[0].frame, Frame(10));
}

#[test]
fn a_locked_layer_is_never_changed() {
    let mut s = scene(2);
    let (comp, track, layers) = (s.comp, s.track, s.layers.clone());
    let at = s.at(0, "opacity");
    let free = s
        .edit(|e| {
            let top = e.add_track(comp, None)?;
            let free = e.add_layer(comp, top, span(0, 9), LayerKind::Solid, Name::own("Free"))?;
            e.set_parent(layers[0], Some(free), Frame(0))?;
            e.track(track)?.locked = true;
            Ok(free)
        })
        .unwrap();
    assert_eq!(s.set(&at, 0, Value::Number(1.0)), Err(EditError::Locked));
    assert_eq!(s.edit(|e| e.remove(&[Thing::Layer(layers[1])], Frame(0))), Err(EditError::Locked));
    assert_eq!(s.edit(|e| e.move_layer(layers[1], Frame(3))), Err(EditError::Locked));
    // Taking its parent away frees it, and that is all.
    s.edit(|e| e.remove(&[Thing::Layer(free)], Frame(0))).unwrap();
    assert_eq!(s.store.project().layer(layers[0]).unwrap().parent, None);
}

#[test]
fn copies_point_at_each_other_and_share_nothing_with_the_originals() {
    let mut s = scene(2);
    let (comp, track) = (s.comp, s.track);
    let (a, b) = (s.layers[0], s.layers[1]);
    let (from, to) = (s.at(0, "opacity"), s.at(1, "opacity"));
    s.edit(|e| {
        e.set_parent(b, Some(a), Frame(0))?;
        e.add_driver(&to, follow(&from))?;
        e.add_key(&from, Frame(0))?;
        e.add_item(Thing::Layer(a), Family::Effect, "gaussian_blur")?;
        e.add_mask(comp, Name::own("M"), Some(a))
    })
    .unwrap();
    let copy = |layer, by| CopyTo { layer, track, by: Frame(by) };
    let new = s.edit(|e| e.copy_layers(comp, &[copy(a, 5), copy(b, 5)])).unwrap();
    let project = s.store.project();
    let copied = project.layer(new[1]).unwrap();
    assert_eq!((copied.parent, copied.span), (Some(new[0]), span(5, 255)));
    let driver = &project.prop(&Address::layer(new[1], "opacity")).unwrap().drivers[0];
    assert_eq!(driver.source, Address::layer(new[0], "opacity"));
    let key = |layer| project.prop(&Address::layer(layer, "opacity")).unwrap().keys[0].clone();
    assert_ne!(key(a).id, key(new[0]).id);
    assert_eq!(key(new[0]).frame, Frame(5));
    let mask_layers: Vec<_> = project.comp(comp).unwrap().masks().map(|m| m.follows).collect();
    assert_eq!(mask_layers, [Some(a), Some(new[0])]);

    // One of the two alone keeps following the original.
    let alone = s.edit(|e| e.copy_layers(comp, &[copy(b, 0)])).unwrap()[0];
    assert_eq!(s.store.project().layer(alone).unwrap().parent, Some(a));
    // In another comp there is no such parent.
    let other = s
        .edit(|e| {
            let other = e.add_comp(Name::own("Other"), [100, 100], Fps::FPS_25, Frame(9));
            let track = e.comp(other)?.tracks[0].id;
            e.copy_layers(other, &[CopyTo { layer: b, track, by: Frame(0) }])
        })
        .unwrap()[0];
    assert_eq!(s.store.project().layer(other).unwrap().parent, None);
}

#[test]
fn comps_with_other_rates_meet_at_the_same_second() {
    let mut s = scene(1);
    let slow = s.at(0, "opacity");
    let fast = s
        .edit(|e| {
            let comp = e.add_comp(Name::own("Fast"), [100, 100], Fps::new(50, 1).unwrap(), Frame(100));
            let track = e.comp(comp)?.tracks[0].id;
            let layer = e.add_layer(comp, track, span(0, 100), LayerKind::Solid, Name::own("S"))?;
            let at = Address::layer(layer, "opacity");
            for (frame, value) in [(0, 0.0), (100, 100.0)] {
                e.set_key(&at, Frame(frame), &Value::Number(value))?;
            }
            e.add_driver(&slow, follow(&at))?;
            Ok(at)
        })
        .unwrap();
    assert_eq!(s.number(&fast, 50), 50.0);
    assert_eq!(s.number(&slow, 25), 50.0, "both are one second in");
}

#[test]
fn impossible_projects_are_refused() {
    let mut s = scene(2);
    let (comp, layers) = (s.comp, s.layers.clone());
    let before = Arc::clone(s.store.project());
    let mut refuse = |why: &str, change: &dyn Fn(&mut Edit<'_>) -> Result<(), EditError>| {
        assert!(s.store.edit("bad", Place::default(), change).is_err(), "{why} was let through");
        assert_eq!(before, *s.store.project(), "{why} left something behind");
    };
    let opacity = Address::layer(layers[0], "opacity");
    refuse("a layer that is its own parent", &|e| e.layer(layers[0]).map(|l| l.parent = Some(layers[0])));
    refuse("a layer without length", &|e| e.layer(layers[0]).map(|l| l.span = span(5, 5)));
    refuse("a comp inside itself", &|e| {
        let track = e.comp(comp)?.tracks[0].id;
        e.add_layer(comp, track, span(0, 1), LayerKind::Comp { comp }, Name::own("C")).map(|_| ())
    });
    refuse("a text as opacity", &|e| e.change_value(&opacity, Frame(0), &Value::choice("add"), false));
    refuse("a number that is none", &|e| e.prop(&opacity).map(|p| p.base = Value::Number(f64::NAN)));
    refuse("a pointer at nothing", &|e| {
        e.layer(layers[0]).map(|l| {
            let gone = Thing::Mask(app_project::MaskId::from_number(99_999));
            l.params.insert("other", Prop::fixed(Value::Ref(Some(gone))));
        })
    });
    refuse("keys out of order", &|e| {
        let key = |id, f| Key::new(KeyId::from_number(id), Frame(f), Value::Number(1.0));
        e.prop(&opacity).map(|p| p.keys = vec![key(1, 5), key(2, 2)])
    });
    refuse("a missing value", &|e| {
        e.layer(layers[0]).map(|l| {
            l.params = Default::default();
            l.params.insert("opacity", Prop::fixed(Value::Number(1.0)));
        })
    });
}

#[test]
fn two_thousand_layers_stay_quick_to_change() {
    let mut s = scene(2000);
    let at = s.at(1000, "opacity");
    s.store.begin_drag("value", Place::default()).unwrap();
    let start = std::time::Instant::now();
    for i in 0..20 {
        s.store.drag(|e| e.change_value(&at, Frame(0), &Value::Number(f64::from(i)), false)).unwrap();
    }
    let each = start.elapsed() / 20;
    println!("one drag step with 2000 layers: {each:?}");
    // Far above what it takes, so a slow test machine does not fail it, but an accidental full copy does.
    assert!(each.as_millis() < 40, "{each:?}");
}

#[test]
fn an_effect_gets_its_own_and_the_shared_values() {
    let mut s = scene(1);
    let layer = Thing::Layer(s.layers[0]);
    let effect = s.edit(|e| e.add_item(layer, Family::Effect, "gaussian_blur")).unwrap();
    for (param, value) in [("radius", 10.0), ("amount", 100.0)] {
        assert_eq!(s.number(&Address::new(Thing::Item(effect), param), 0), value);
    }
}

#[test]
fn a_new_name_takes_the_lowest_free_number() {
    let numbered = |number| Name::Numbered { kind: "solid".into(), number };
    let taken = [numbered(1), numbered(3), Name::own("Solid 2"), Name::Numbered { kind: "empty".into(), number: 2 }];
    assert_eq!(Name::next("solid", taken.iter()), numbered(2));
}

#[test]
fn what_can_be_heard_is_the_same_question_everywhere() {
    let mut s = scene(1);
    let (outer, track, solid) = (s.comp, s.track, s.layers[0]);
    let facts = |has_sound| MediaFacts {
        kind: MediaKind::Video,
        size: [64, 64],
        fps: Some(Fps::FPS_25),
        seconds: 1.0,
        has_sound,
    };
    let (silent, loud, comp) = s
        .edit(|e| {
            let (silent, loud) = (e.add_media("a", "a", facts(false)), e.add_media("b", "b", facts(true)));
            Ok((silent, loud, e.add_comp(Name::own("Inner"), [64, 64], Fps::new(50, 1).unwrap(), Frame(100))))
        })
        .unwrap();
    let hears = |s: &Scene, kind: LayerKind| s.store.project().has_sound(&kind);
    assert!(!hears(&s, LayerKind::Video { media: silent }) && hears(&s, LayerKind::Video { media: loud }));
    assert!(!hears(&s, LayerKind::Comp { comp }), "nothing in it yet");
    let shown =
        s.edit(|e| e.add_layer(outer, track, span(200, 210), LayerKind::Comp { comp }, Name::own("Shown"))).unwrap();
    let has_volume = |s: &Scene| s.store.project().rows(Thing::Layer(shown)).iter().any(|r| r.key == "volume");
    assert!(!has_volume(&s));
    s.edit(|e| {
        let inside = e.comp(comp)?.tracks[0].id;
        e.add_layer(comp, inside, span(0, 50), LayerKind::Video { media: loud }, Name::own("Clip"))?;
        e.comp(comp)?.range = span(10, 60);
        e.track(track).map(|t| t.muted = true)
    })
    .unwrap();
    assert!(hears(&s, LayerKind::Comp { comp }) && has_volume(&s));

    let project = s.store.project();
    let (home, inner) = (project.comp(outer).unwrap(), project.comp(comp).unwrap());
    assert!(home.is_muted(home.layer(solid).unwrap()), "muted by its track");
    assert_eq!(inner.frame_inside(0.5), 35.0, "it begins where its range begins");
    assert!(inner.range.holds(10.0) && inner.range.holds(59.99) && !inner.range.holds(60.0) && !inner.range.holds(9.9));
}

#[test]
fn only_the_last_thousands_of_steps_are_kept() {
    let Scene { mut store, layers, .. } = scene(1);
    let at = Address::layer(layers[0], "opacity");
    for n in 0..5_100 {
        let value = Value::Number(f64::from(n % 100));
        store.edit("set", Place::default(), |e| e.change_value(&at, Frame(0), &value, false)).unwrap();
    }
    let mut back = 0;
    while store.undo().is_some() {
        back += 1;
    }
    assert_eq!(back, 5_000);
}
