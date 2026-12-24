//! Layers in space and the cameras that see them.

#![cfg(test)]

use app_geom::Point;
use app_project::{
    Address, CompId, Edit, EditError, Eval, LayerId, LayerKind, Moment, Name, Place, Project, Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};

struct Scene {
    store: Store,
    comp: CompId,
}

/// How far away a thing is its own size, through the usual lens on this comp.
const OWN_SIZE: f64 = 1000.0 * 50.0 / 36.0;

impl Scene {
    fn new() -> Self {
        let mut store = Store::default();
        let made = store
            .edit("test", Place::default(), |e| Ok(e.add_comp(Name::own("C"), [1000, 500], Fps::FPS_25, Frame(100))));
        Self { store, comp: made.unwrap() }
    }

    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    fn add(&mut self, kind: LayerKind, values: &[(&str, Value)]) -> LayerId {
        let comp = self.comp;
        let layer = self.edit(|e| {
            let track = e.add_track(comp, None)?;
            e.add_layer(comp, track, Span { start: Frame(0), end: Frame(100) }, kind, Name::own("L"))
        });
        self.set(layer, 0, values);
        layer
    }

    /// 300 by 200, in the middle.
    fn solid(&mut self, values: &[(&str, Value)]) -> LayerId {
        let own = [("solid_size", Value::Pair([300.0, 200.0])), ("anchor", Value::Pair([150.0, 100.0]))];
        let layer = self.add(LayerKind::Solid, &own);
        self.set(layer, 0, values);
        layer
    }

    fn set(&mut self, layer: LayerId, frame: i64, values: &[(&str, Value)]) {
        self.edit(|e| {
            values.iter().try_for_each(|(param, value)| {
                e.change_value(&Address::layer(layer, param), Frame(frame), value, false)
            })
        });
    }

    fn key(&mut self, layer: LayerId, frame: i64, values: &[(&str, Value)]) {
        self.edit(|e| {
            values
                .iter()
                .try_for_each(|(param, value)| e.change_value(&Address::layer(layer, param), Frame(frame), value, true))
        });
    }

    fn project(&self) -> &Project {
        self.store.project()
    }

    fn corners(&self, layer: LayerId, frame: i64) -> Vec<Point> {
        let comp = self.project().comp_of(Thing::Layer(layer)).unwrap().id;
        let matrix = Eval::new(self.project()).layer_matrix(layer, Moment::new(comp, Frame(frame)));
        matrix.outline([0.0, 0.0, 300.0, 200.0])
    }

    fn number(&self, layer: LayerId, param: &str) -> f64 {
        self.project().prop(&Address::layer(layer, param)).unwrap().base.number().unwrap()
    }
}

fn on() -> (&'static str, Value) {
    ("three_d", Value::Bool(true))
}

fn n(param: &'static str, value: f64) -> (&'static str, Value) {
    (param, Value::Number(value))
}

fn near(a: &[Point], b: &[Point]) {
    let far = a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(a.len() == b.len() && far < 1e-6, "{a:?} {b:?}");
}

#[test]
fn switched_on_a_layer_stays_exactly_where_it_was_and_off_keeps_its_depth() {
    let mut scene = Scene::new();
    let turned =
        [("position", Value::Pair([420.0, 230.0])), n("rotation", 20.0), ("scale", Value::Pair([130.0, 90.0]))];
    let layer = scene.solid(&turned);
    let flat = scene.corners(layer, 0);
    scene.set(layer, 0, &[on()]);
    near(&scene.corners(layer, 0), &flat);
    scene.set(layer, 0, &[n("position_z", 500.0), n("rotation_y", 40.0)]);
    let deep = scene.corners(layer, 0);
    scene.set(layer, 0, &[("three_d", Value::Bool(false))]);
    near(&scene.corners(layer, 0), &flat);
    scene.set(layer, 0, &[on()]);
    near(&scene.corners(layer, 0), &deep);
}

#[test]
fn only_what_counts_in_space_has_a_row() {
    let mut scene = Scene::new();
    let layer = scene.solid(&[]);
    let rows = |scene: &Scene, l| -> Vec<String> {
        scene.project().rows(Thing::Layer(l)).iter().map(|s| s.key.to_string()).collect()
    };
    let has = |scene: &Scene, l, key: &str| rows(scene, l).iter().any(|k| k == key);
    assert!(has(&scene, layer, "three_d") && !has(&scene, layer, "position_z"));
    scene.set(layer, 0, &[on()]);
    assert!(has(&scene, layer, "position_z") && has(&scene, layer, "rotation_x") && !has(&scene, layer, "scale_z"));
    let child = scene.solid(&[on()]);
    scene.edit(|e| e.set_parent(child, Some(layer), Frame(0)));
    assert!(has(&scene, layer, "scale_z"), "there is something to spread");
    let adjustment = scene.add(LayerKind::Adjustment, &[]);
    assert!(!has(&scene, adjustment, "three_d"));
    let camera = scene.add(LayerKind::Camera, &[]);
    let wanted = ["position", "position_z", "rotation_x", "rotation_y", "rotation"];
    let wanted = [&wanted[..], &["focal", "look_at", "dof"]].concat();
    assert_eq!(rows(&scene, camera), wanted);
    let at = Value::Ref(Some(Thing::Layer(layer)));
    scene.set(camera, 0, &[("dof", Value::Bool(true)), ("look_at", at.clone())]);
    assert!(has(&scene, camera, "focus") && !has(&scene, camera, "rotation_x"));
    scene.set(camera, 0, &[("focus_on", at)]);
    assert!(!has(&scene, camera, "focus") && has(&scene, camera, "dof_amount"));
}

#[test]
fn a_new_camera_changes_nothing_and_moves_the_picture_the_other_way() {
    let mut scene = Scene::new();
    let (layer, flat) = (scene.solid(&[on(), n("rotation_y", 30.0)]), scene.solid(&[]));
    let before = (scene.corners(layer, 0), scene.corners(flat, 0));
    let camera = scene.add(LayerKind::Camera, &[]);
    near(&scene.corners(layer, 0), &before.0);
    scene.set(layer, 0, &[n("rotation_y", 0.0)]);
    scene.set(camera, 0, &[("position", Value::Pair([600.0, 250.0]))]);
    near(&scene.corners(layer, 0), &[[250.0, 150.0], [550.0, 150.0], [550.0, 350.0], [250.0, 350.0]]);
    near(&scene.corners(flat, 0), &before.1);
    // A longer lens from further away: the same size at depth 0.
    let far = [("position", Value::Pair([500.0, 250.0])), n("focal", 100.0), n("position_z", -2.0 * OWN_SIZE)];
    scene.set(camera, 0, &far);
    near(&scene.corners(layer, 0), &before.1);
    scene.edit(|e| e.reset_value(&Address::layer(camera, "position_z")));
    assert!((scene.number(camera, "position_z") + 2.0 * OWN_SIZE).abs() < 1e-9, "where things have their own size");
}

#[test]
fn a_camera_that_looks_at_a_layer_keeps_it_in_the_middle() {
    let mut scene = Scene::new();
    let layer = scene.solid(&[on(), ("position", Value::Pair([420.0, 200.0])), n("position_z", 300.0)]);
    let to = Value::Ref(Some(Thing::Layer(layer)));
    let camera = scene.add(LayerKind::Camera, &[("position", Value::Pair([1500.0, -90.0])), ("look_at", to)]);
    let at = Moment::new(scene.comp, Frame(0));
    let middle = |scene: &Scene| Eval::new(scene.project()).layer_matrix(layer, at).point([150.0, 100.0]);
    near(&[middle(&scene)], &[[500.0, 250.0]]);
    // What hangs on the camera can not be what it looks at.
    scene.edit(|e| {
        e.layer(layer)?.parent = Some(camera);
        Ok(())
    });
    assert!(middle(&scene).iter().all(|n| n.is_finite()));
}

#[test]
fn the_topmost_camera_at_the_playhead_films() {
    let mut scene = Scene::new();
    let (low, high) = (scene.add(LayerKind::Camera, &[]), scene.add(LayerKind::Camera, &[]));
    scene.edit(|e| {
        e.layer(high)?.span.start = Frame(50);
        Ok(())
    });
    let films = |scene: &Scene, frame| {
        let comp = scene.project().comp(scene.comp).unwrap();
        Eval::new(scene.project()).camera(comp, Moment::new(scene.comp, Frame(frame)))
    };
    assert_eq!((films(&scene, 10), films(&scene, 60)), (Some(low), Some(high)));
    scene.edit(|e| {
        e.layer(high)?.muted = true;
        Ok(())
    });
    assert_eq!(films(&scene, 60), Some(low));
}

#[test]
fn a_layer_tied_to_another_or_freed_stays_where_it_is_in_space() {
    let mut scene = Scene::new();
    let turned = [on(), n("rotation_x", 30.0), n("rotation_y", -40.0), n("rotation", 25.0), n("position_z", 200.0)];
    let layer = scene.solid(&turned);
    // Only the pair has keys: the depth gets them too once the parent is turned.
    scene.key(layer, 0, &[("position", Value::Pair([420.0, 200.0]))]);
    scene.key(layer, 50, &[("position", Value::Pair([700.0, 300.0]))]);
    let before = [0, 25, 50].map(|f| scene.corners(layer, f));
    let parent = [on(), ("position", Value::Pair([300.0, 100.0])), n("rotation_y", 35.0), n("position_z", -150.0)];
    let empty = scene.add(LayerKind::Empty, &parent);
    scene.set(empty, 0, &[("scale", Value::Pair([200.0, 200.0])), n("scale_z", 200.0)]);
    let same = |scene: &Scene| [0, 25, 50].iter().zip(&before).for_each(|(f, b)| near(&scene.corners(layer, *f), b));
    scene.edit(|e| e.set_parent(layer, Some(empty), Frame(0)));
    same(&scene);
    let keys = |scene: &Scene, param| scene.project().prop(&Address::layer(layer, param)).unwrap().keys.len();
    assert_eq!((keys(&scene, "position"), keys(&scene, "position_z"), keys(&scene, "rotation")), (2, 2, 0));
    scene.set(empty, 0, &[n("rotation_y", 80.0)]);
    assert!((scene.corners(layer, 0)[0][0] - before[0][0][0]).abs() > 20.0, "it is turned along");
    scene.set(empty, 0, &[n("rotation_y", 35.0)]);
    scene.edit(|e| e.set_parent(layer, None, Frame(0)));
    same(&scene);
}

#[test]
fn a_camera_on_an_empty_swings_round_with_it() {
    let mut scene = Scene::new();
    let empty = scene.add(LayerKind::Empty, &[on()]);
    let camera = scene.add(LayerKind::Camera, &[]);
    scene.edit(|e| e.set_parent(camera, Some(empty), Frame(0)));
    scene.set(empty, 0, &[n("rotation_y", 90.0)]);
    let at = Moment::new(scene.comp, Frame(0));
    let [x, _, z] = Eval::new(scene.project()).anchor_spot(camera, at);
    assert!(z.abs() < 1.0 && (x - 500.0).abs() > 1300.0, "{x} {z}");
}

#[test]
fn layers_in_space_take_a_copy_of_their_camera_into_a_new_comp() {
    let mut scene = Scene::new();
    let (a, b) = (scene.solid(&[on(), n("rotation_y", 40.0)]), scene.solid(&[on(), n("position_z", 300.0)]));
    let target = scene.solid(&[on(), ("position", Value::Pair([400.0, 300.0]))]);
    let empty = scene.add(LayerKind::Empty, &[on(), n("rotation_y", 10.0)]);
    let to = Value::Ref(Some(Thing::Layer(target)));
    let camera = scene.add(LayerKind::Camera, &[("look_at", to.clone()), ("focus_on", to)]);
    scene.edit(|e| e.set_parent(camera, Some(empty), Frame(0)));
    let before = [a, b].map(|l| scene.corners(l, 0));
    let tracks = scene.project().comp(scene.comp).unwrap().tracks.len();
    let (inner, layer) = scene.edit(|e| e.nest_layers(&[a, b], Name::own("Inner"), Frame(0)));
    [a, b].iter().zip(&before).for_each(|(l, before)| near(&scene.corners(*l, 0), before));
    let project = scene.project();
    let cameras = |comp| project.comp(comp).unwrap().layers().filter(|l| l.kind == LayerKind::Camera).count();
    assert_eq!((cameras(inner), cameras(scene.comp)), (1, 1));
    assert_eq!(project.comp(scene.comp).unwrap().tracks.len(), tracks);
    assert!(!project.layer(layer).unwrap().is_in_space(), "from outside it is a flat picture");
    // Moving the camera outside does not touch what is inside.
    scene.set(empty, 0, &[n("rotation_y", 50.0)]);
    near(&scene.corners(a, 0), &before[0]);
}

#[test]
fn what_the_camera_focuses_on_is_sharp() {
    let mut scene = Scene::new();
    let far = scene.solid(&[on(), n("position_z", 900.0)]);
    let camera = scene.add(LayerKind::Camera, &[]);
    let focus = |scene: &Scene| {
        Eval::new(scene.project()).focus(scene.project().comp(scene.comp).unwrap(), Moment::new(scene.comp, Frame(0)))
    };
    assert_eq!(focus(&scene), None);
    scene.set(camera, 0, &[("dof", Value::Bool(true)), n("dof_amount", 100.0)]);
    let near_by = focus(&scene).unwrap();
    assert!(near_by.blur_at(OWN_SIZE) < 1e-9 && near_by.blur_at(OWN_SIZE + 900.0) > 25.0);
    scene.set(camera, 0, &[("focus_on", Value::Ref(Some(Thing::Layer(far))))]);
    let on_far = focus(&scene).unwrap();
    assert!(on_far.blur_at(OWN_SIZE + 900.0) < 1e-9 && on_far.blur_at(OWN_SIZE) > 25.0);
}
