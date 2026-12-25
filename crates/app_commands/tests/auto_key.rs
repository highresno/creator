//! When a change makes a keyframe, and when it does not.

#![cfg(test)]

use app_commands::{App, Registry};
use app_project::{Address, LayerId, Value};
use app_time::Frame;

struct Bench {
    app: App,
    layers: Vec<LayerId>,
}

fn bench(solids: usize) -> Bench {
    let (mut app, registry) = (App::default(), Registry::default());
    let new = |_| {
        registry.run("layer.new_solid", &mut app).unwrap();
        app.session.active.unwrap()
    };
    let layers = (0..solids).map(new).collect();
    Bench { app, layers }
}

impl Bench {
    fn at(&self, param: &str) -> Address {
        Address::layer(self.layers[0], param)
    }

    fn set(&mut self, param: &str, number: f64) {
        self.app.set_value(&self.at(param), |_| Value::Number(number)).unwrap();
    }

    /// Frame and number of each key.
    fn keys(&self, layer: usize, param: &str) -> Vec<(i64, f64)> {
        let prop = self.app.store.project().prop(&Address::layer(self.layers[layer], param)).unwrap();
        prop.keys.iter().map(|k| (k.frame.0, k.value.number().unwrap())).collect()
    }

    fn shown(&self, param: &str) -> f64 {
        self.app.value_now(&self.at(param)).unwrap().number().unwrap()
    }

    /// 0 at frame 0 and 100 at frame 10, and the playhead at 5.
    fn moving_opacity(&mut self) {
        let opacity = self.at("opacity");
        self.set("opacity", 0.0);
        self.app.toggle_key(&opacity).unwrap();
        self.app.go_to(Frame(10));
        self.app.toggle_key(&opacity).unwrap();
        self.set("opacity", 100.0);
        self.app.go_to(Frame(5));
    }
}

#[test]
fn auto_key_never_gives_a_value_its_first_key() {
    let mut b = bench(1);
    b.app.session.auto_key = true;
    b.set("opacity", 40.0);
    assert_eq!((b.keys(0, "opacity"), b.shown("opacity")), (vec![], 40.0));
    b.moving_opacity();
    b.set("opacity", 20.0);
    assert_eq!(b.keys(0, "opacity"), [(0, 0.0), (5, 20.0), (10, 100.0)]);
}

#[test]
fn without_auto_key_a_change_between_keys_is_seen_until_the_playhead_moves() {
    let mut b = bench(1);
    b.moving_opacity();
    b.set("opacity", 20.0);
    assert_eq!((b.keys(0, "opacity"), b.shown("opacity")), (vec![(0, 0.0), (10, 100.0)], 20.0));
    let film = b.app.store.without_held();
    assert_eq!(film.value(&b.at("opacity"), Frame(5)), Some(Value::Number(50.0)), "it is in no film");
    let steps = b.app.store.steps();
    b.app.go_to(Frame(6));
    b.app.go_to(Frame(5));
    assert_eq!((b.shown("opacity"), b.app.store.steps()), (50.0, steps - 1), "a step that is gone is nothing to undo");
    // Where there is a key, the change is of that one.
    b.app.go_to(Frame(10));
    b.set("opacity", 80.0);
    assert_eq!(b.keys(0, "opacity"), [(0, 0.0), (10, 80.0)]);
}

#[test]
fn one_step_keys_all_that_was_changed_here_on_every_picked_layer() {
    let mut b = bench(3);
    assert!(!b.app.key_what_changed().unwrap(), "a new layer is no change");
    b.app.pick(b.layers.iter().copied());
    b.set("opacity", 40.0);
    b.set("rotation", 30.0);
    assert!(b.app.key_what_changed().unwrap());
    for layer in 0..3 {
        assert_eq!([b.keys(layer, "opacity"), b.keys(layer, "rotation")], [[(0, 40.0)], [(0, 30.0)]]);
    }
    assert!(!b.app.key_what_changed().unwrap(), "all of it has its key");
    b.app.store.undo();
    assert!((0..3).all(|l| b.keys(l, "opacity").is_empty() && b.keys(l, "rotation").is_empty()));
}

#[test]
fn a_held_value_gets_its_key_when_he_asks_and_nothing_does_after_the_playhead_moved() {
    let mut b = bench(1);
    b.moving_opacity();
    b.set("opacity", 20.0);
    assert!(b.app.key_what_changed().unwrap());
    assert_eq!(b.keys(0, "opacity"), [(0, 0.0), (5, 20.0), (10, 100.0)]);
    b.set("rotation", 70.0);
    b.app.go_to(Frame(8));
    assert!(!b.app.key_what_changed().unwrap());
    assert_eq!((b.keys(0, "rotation"), b.shown("rotation")), (vec![], 70.0));
}
