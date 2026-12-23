//! The promises of the store: everything can be undone, and a change that fails has not happened.

#![cfg(test)]

use app_project::{
    Address, CompId, Driver, EditError, EffectId, Key, LayerId, LayerKind, Name, Owner, Place, Prop, Span, Store,
    TrackId, Value,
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

impl Scene {
    fn at(&self, layer: usize, param: &str) -> Address {
        Address::new(Owner::Layer { comp: self.comp, layer: self.layers[layer] }, param)
    }
    fn number(&self, at: &Address, frame: i64) -> f64 {
        self.store.project().value(at, Frame(frame)).unwrap().numbers()[0]
    }
    fn set(&mut self, at: &Address, frame: i64, value: Value) -> Result<(), EditError> {
        self.store.edit("value", Place::default(), |e| e.change_value(at, Frame(frame), &value, false))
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
    let layers: Vec<LayerId> = project.comp(comp).unwrap().layers.keys().copied().collect();
    let pick = |d: &mut Dice| layers.get(d.roll(layers.len().max(1) as u64) as usize).copied();
    let (Some(a), Some(b)) = (pick(dice), pick(dice)) else {
        return scene.store.edit("add", Place::default(), |e| {
            e.add_layer(comp, track, span(0, 10), LayerKind::Solid, Name::own("S")).map(|_| ())
        });
    };
    let frame = Frame(dice.roll(100) as i64);
    let amount = dice.roll(200) as f64;
    let opacity = Address::new(Owner::Layer { comp, layer: a }, "opacity");
    let other = Address::new(Owner::Layer { comp, layer: b }, "opacity");
    let what = dice.roll(10);
    scene.store.edit("random", Place { comp: Some(comp) }, |e| match what {
        0 => e.add_layer(comp, track, span(frame.0, frame.0 + 5), LayerKind::Empty, Name::own("E")).map(|_| ()),
        1 => e.remove_layer(comp, a, frame),
        2 | 3 => e.change_value(&opacity, frame, &Value::Number(amount), what == 3),
        4 => e.add_key(&opacity, frame),
        5 => e.add_effect(comp, a, "gaussian_blur").map(|_| ()),
        6 => e.add_driver(&opacity, Driver { component: None, source: other, source_component: None }),
        7 => e.layer(comp, a).map(|l| l.parent = Some(b)),
        8 => e.layer(comp, a).map(|l| l.span = span(frame.0, amount as i64)),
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
fn an_id_is_never_used_again() {
    let mut s = scene(1);
    let (comp, track) = (s.comp, s.track);
    let add = |store: &mut Store| {
        store
            .edit("add", Place::default(), |e| e.add_layer(comp, track, span(0, 5), LayerKind::Empty, Name::own("E")))
            .unwrap()
    };
    let first = add(&mut s.store);
    s.store.undo().unwrap();
    assert_ne!(add(&mut s.store), first);
}

#[test]
fn editing_an_animated_value_makes_a_key() {
    let mut s = scene(1);
    let at = s.at(0, "opacity");
    s.store.edit("key", Place::default(), |e| e.add_key(&at, Frame(0))).unwrap();
    s.set(&at, 10, Value::Number(0.0)).unwrap();
    assert_eq!([0, 5, 10].map(|f| s.number(&at, f)), [100.0, 50.0, 0.0]);
}

#[test]
fn a_driver_copies_one_number_and_can_not_go_round() {
    let mut s = scene(2);
    let (position, opacity) = (s.at(0, "position"), s.at(1, "opacity"));
    let y_from_opacity = Driver { component: Some(1), source: opacity.clone(), source_component: None };
    s.store.edit("drive", Place::default(), |e| e.add_driver(&position, y_from_opacity)).unwrap();
    assert_eq!(s.store.project().value(&position, Frame(0)), Some(Value::Pair([960.0, 100.0])));
    let back = Driver { component: None, source: position.clone(), source_component: Some(1) };
    let round = s.store.edit("drive", Place::default(), |e| e.add_driver(&opacity, back));
    assert!(matches!(round, Err(EditError::Broken(_))));
}

#[test]
fn removing_a_layer_frees_what_followed_it() {
    let mut s = scene(3);
    let (comp, layers) = (s.comp, s.layers.clone());
    let (master, follower) = (s.at(0, "opacity"), s.at(1, "opacity"));
    s.set(&master, 0, Value::Number(30.0)).unwrap();
    s.store
        .edit("tie", Place::default(), |e| {
            e.add_driver(&follower, Driver { component: None, source: master.clone(), source_component: None })?;
            e.layer(comp, layers[1])?.parent = Some(layers[0]);
            e.remove_layer(comp, layers[0], Frame(0))
        })
        .unwrap();
    assert_eq!(s.number(&follower, 0), 30.0);
    s.store.undo().unwrap();
    assert!(s.store.project().prop(&master).is_some());
}

#[test]
fn impossible_projects_are_refused() {
    let mut s = scene(2);
    let (comp, layers) = (s.comp, s.layers.clone());
    let before = Arc::clone(s.store.project());
    let mut refuse = |why: &str, change: &dyn Fn(&mut app_project::Edit<'_>) -> Result<(), EditError>| {
        assert!(s.store.edit("bad", Place::default(), change).is_err(), "{why} was let through");
        assert_eq!(before, *s.store.project(), "{why} left something behind");
    };
    let opacity = Address::new(Owner::Layer { comp, layer: layers[0] }, "opacity");
    refuse("a layer that is its own parent", &|e| e.layer(comp, layers[0]).map(|l| l.parent = Some(layers[0])));
    refuse("a layer without length", &|e| e.layer(comp, layers[0]).map(|l| l.span = span(5, 5)));
    refuse("a comp inside itself", &|e| {
        let track = e.comp(comp)?.tracks[0].id;
        e.add_layer(comp, track, span(0, 1), LayerKind::Comp { comp }, Name::own("C")).map(|_| ())
    });
    refuse("a text as opacity", &|e| e.change_value(&opacity, Frame(0), &Value::choice("add"), false));
    refuse("a number that is none", &|e| e.prop(&opacity).map(|p| p.base = Value::Number(f64::NAN)));
    refuse("keys out of order", &|e| {
        let key = |f| Key { frame: Frame(f), value: Value::Number(1.0), interpolation: Default::default() };
        let prop = e.prop(&opacity)?;
        prop.set_key(Frame(1), Value::Number(1.0));
        prop.animation[0].keys = vec![key(5), key(2)];
        Ok(())
    });
    refuse("a missing value", &|e| {
        e.layer(comp, layers[0]).map(|l| {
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
    let (comp, layer) = (s.comp, s.layers[0]);
    let effect: EffectId =
        s.store.edit("effect", Place::default(), |e| e.add_effect(comp, layer, "gaussian_blur")).unwrap();
    let owner = Owner::Effect { comp, layer, effect };
    for (param, value) in [("radius", Value::Number(10.0)), ("amount", Value::Number(100.0))] {
        assert_eq!(s.store.project().value(&Address::new(owner, param), Frame(0)), Some(value));
    }
}

#[test]
fn a_new_name_takes_the_lowest_free_number() {
    let numbered = |number| Name::Numbered { kind: "solid".into(), number };
    let taken = [numbered(1), numbered(3), Name::own("Solid 2"), Name::Numbered { kind: "empty".into(), number: 2 }];
    assert_eq!(Name::next("solid", taken.iter()), numbered(2));
}
