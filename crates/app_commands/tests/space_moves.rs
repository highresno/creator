//! Moving layers in space, and looking at them from outside.
#![cfg(test)]

use app_commands::holding::{Change, Given};
use app_commands::{App, Registry, Side, Way};
use app_project::schema::{IN_SPACE, LOOK_AT};
use app_project::{Address, LayerId, LayerKind, Thing, Value};

fn app(commands: &[&str]) -> (Registry, App) {
    let (registry, mut app) = (Registry::default(), App::default());
    for command in commands {
        registry.run(command, &mut app).unwrap();
    }
    (registry, app)
}

fn of(app: &App, kind: &LayerKind) -> LayerId {
    app.comp().unwrap().layers().find(|l| l.kind == *kind).unwrap().id
}

fn value(app: &App, layer: LayerId, param: &str) -> Value {
    app.eval().value(&Address::layer(layer, param), app.now().unwrap()).unwrap()
}

fn number(app: &App, layer: LayerId, param: &str) -> f64 {
    value(app, layer, param).number().unwrap()
}

fn set(app: &mut App, layer: LayerId, param: &str, to: f64) {
    app.set_value(&Address::layer(layer, param), |_| Value::Number(to)).unwrap();
}

fn change(app: &mut App, change: Change) {
    app.held_layers().unwrap().change(app, "step.move", change).unwrap();
    app.store.end_drag().unwrap();
}

const SOLID: &[&str] = &["layer.new_solid", "layer.three_d"];

#[test]
fn a_layer_far_away_follows_the_pointer_and_keeps_its_distance() {
    let (_, mut app) = app(SOLID);
    let solid = of(&app, &LayerKind::Solid);
    let away = app.seen_from().unwrap().distance;
    set(&mut app, solid, "position_z", away.round());
    let (before, was) = (app.held_layers().unwrap().pivot(), value(&app, solid, "position").pair().unwrap());
    change(&mut app, Change::Move([100.0, -40.0], Given::Hand));
    let (after, now) = (app.held_layers().unwrap().pivot(), value(&app, solid, "position").pair().unwrap());
    assert!((after[0] - before[0] - 100.0).abs() < 1.0 && (after[1] - before[1] + 40.0).abs() < 1.0);
    assert!((now[0] - was[0] - 200.0).abs() < 1.5, "twice as far where everything is half as large");
    assert_eq!(number(&app, solid, "position_z"), away.round());
}

#[test]
fn it_is_moved_along_z_and_the_arrow_shows_which_way_that_is() {
    let (_, mut app) = app(SOLID);
    let solid = of(&app, &LayerKind::Solid);
    let deep = app.held_layers().unwrap().deep.unwrap();
    assert!(deep.run(Way::Z).is_made_up, "straight away from who looks");
    let run = deep.run(Way::X);
    assert!(!run.is_made_up && (run.by[0] - 1.0).abs() < 1e-3 && run.by[1].abs() < 1e-3);
    change(&mut app, Change::Shift([0.0, 0.0, 250.0], Given::Hand));
    assert_eq!(number(&app, solid, "position_z"), 250.0);
    change(&mut app, Change::Tilt(Way::Y, 33.0));
    assert_eq!(number(&app, solid, "rotation_y"), 33.0);
    let run = app.held_layers().unwrap().deep.unwrap().run(Way::Z);
    assert!(run.by.iter().all(|n| n.is_finite()));
}

#[test]
fn flat_and_deep_layers_that_are_picked_are_moved_together() {
    let (registry, mut app) = app(&["layer.new_solid", "layer.new_solid", "layer.three_d", "layer.select_all"]);
    let ids: Vec<_> = app.targets();
    let places = |app: &App| -> Vec<_> { ids.iter().map(|l| value(app, *l, "position").pair().unwrap()).collect() };
    let before = places(&app);
    change(&mut app, Change::Move([30.0, 10.0], Given::Hand));
    for (was, now) in before.iter().zip(places(&app)) {
        assert_eq!([was[0] + 30.0, was[1] + 10.0], now);
    }
    registry.run("edit.undo", &mut app).unwrap();
    assert_eq!(places(&app), before, "one step");
}

#[test]
fn moving_the_anchor_of_a_tilted_layer_leaves_the_picture() {
    let (_, mut app) = app(SOLID);
    let solid = of(&app, &LayerKind::Solid);
    set(&mut app, solid, "rotation_y", 40.0);
    set(&mut app, solid, "rotation_x", 20.0);
    let before = app.layer_corners(solid).unwrap();
    change(&mut app, Change::Anchor([200.0, -120.0]));
    for (now, was) in app.layer_corners(solid).unwrap().into_iter().zip(before) {
        assert!((now[0] - was[0]).abs() < 0.01 && (now[1] - was[1]).abs() < 0.01, "{now:?} {was:?}");
    }
}

#[test]
fn a_click_hits_the_nearest_and_a_flat_layer_divides() {
    let (registry, mut app) = app(&["layer.new_solid", "layer.three_d", "layer.new_solid", "layer.three_d"]);
    let [front, back] =
        <[LayerId; 2]>::try_from(app.comp().unwrap().draw_order().into_iter().rev().map(|l| l.id).collect::<Vec<_>>())
            .unwrap();
    let middle = [1900.0, 1000.0];
    assert_eq!(app.layer_at(middle, 1.0), Some(front), "in one plane the upper one");
    set(&mut app, front, "position_z", 300.0);
    assert_eq!(app.layer_at(middle, 1.0), Some(back));
    app.pick_one(Some(back), false);
    registry.run("layer.new_solid", &mut app).unwrap();
    let flat = app.session.active.unwrap();
    app.store
        .edit("test", app.place(), |e| {
            e.change_value(&Address::layer(flat, "solid_size"), app_time::Frame(0), &Value::Pair([10.0, 10.0]), false)
        })
        .unwrap();
    assert_eq!(app.layer_at(middle, 1.0), Some(front), "the flat one stands between them, also where it has no ink");
}

#[test]
fn space_is_seen_from_outside_and_the_camera_goes_there() {
    let (registry, mut app) = app(&["layer.new_solid", "layer.new_camera"]);
    let (solid, camera) = (of(&app, &LayerKind::Solid), of(&app, &LayerKind::Camera));
    app.set_value(&Address::layer(camera, LOOK_AT), |_| Value::Ref(Some(Thing::Layer(solid)))).unwrap();
    assert_eq!(registry.why_not("view.camera_here", &app).map(|r| r.0), Some("not_in_free_view"));
    let straight = app.layer_corners(solid).unwrap();
    app.look_freely(false);
    assert!(app.free_view().is_some());
    let from_outside = app.layer_corners(solid).unwrap();
    assert_ne!(from_outside, straight);
    assert!(app.camera_lines(camera).len() > 8, "the camera is seen");
    let [a, b] = app.camera_lines(camera)[0];
    assert_eq!(app.layer_at([f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])], 2.0), Some(camera));
    assert_eq!(registry.why_not("view.rulers", &app).map(|r| r.0), Some("in_free_view"));
    for id in ["tool.pen", "mask.brush"] {
        assert_eq!(registry.why_not(id, &app).map(|r| r.0), Some("in_free_view"));
    }
    // Round what is looked at, which stays where it is.
    let around = app.orbit_middle().unwrap();
    let before = app.free_view().unwrap().project(around).unwrap();
    app.orbit(around, [25.0, 5.0]);
    let after = app.free_view().unwrap().project(around).unwrap();
    assert!((before[0] - after[0]).abs() < 1e-6 && (before[1] - after[1]).abs() < 1e-6);
    // The camera takes over the look: the same things, as large, in the same place.
    let seen = app.layer_corners(solid).unwrap();
    let middle = app.free_view().unwrap().middle;
    app.camera_here((middle, 1.0)).unwrap();
    assert!(app.free_view().is_none());
    assert_eq!(value(&app, camera, LOOK_AT), Value::Ref(None));
    for (now, was) in app.layer_corners(solid).unwrap().into_iter().zip(seen) {
        assert!((now[0] - was[0]).hypot(now[1] - was[1]) < 900.0, "{now:?} {was:?}");
    }
    registry.run("edit.undo", &mut app).unwrap();
    assert_eq!(value(&app, camera, LOOK_AT), Value::Ref(Some(Thing::Layer(solid))), "one step");
}

#[test]
fn the_free_view_is_only_for_what_stands_in_space() {
    let (registry, mut app) = app(&["layer.new_solid", "layer.new_solid", "layer.three_d"]);
    app.look_freely(false);
    let flat = app.comp().unwrap().layers().find(|l| !l.is_in_space()).unwrap().id;
    assert_eq!(app.seen_matrix(flat), None);
    assert!(!app.is_shown(app.store.project().layer(flat).unwrap()));
    let deep = app.comp().unwrap().layers().find(|l| l.is_in_space()).unwrap().id;
    app.set_value(&Address::layer(deep, IN_SPACE), |_| Value::Bool(false)).unwrap();
    assert!(app.free_view().is_none(), "nothing is left there");
    assert_eq!(registry.why_not("view.free_3d", &app).map(|r| r.0), Some("nothing_in_space"));
}

#[test]
fn a_linked_scale_takes_the_depth_along_where_there_is_some() {
    let (registry, mut app) = app(&["layer.new_empty", "layer.three_d", "layer.new_solid", "layer.three_d"]);
    let (empty, solid) = (of(&app, &LayerKind::Empty), of(&app, &LayerKind::Solid));
    let half = |v: &Value| v.map(|_, n| n / 2.0);
    for layer in [empty, solid] {
        app.pick_one(Some(layer), false);
        app.set_value(&Address::layer(layer, "scale"), half).unwrap();
    }
    assert_eq!((number(&app, empty, "scale_z"), number(&app, solid, "scale_z")), (50.0, 100.0));
    registry.run("edit.undo", &mut app).unwrap();
    registry.run("edit.undo", &mut app).unwrap();
    assert_eq!(number(&app, empty, "scale_z"), 100.0, "one step");
    app.pick_one(Some(empty), false);
    app.set_value(&Address::layer(empty, "scale_linked"), |_| Value::Bool(false)).unwrap();
    app.set_value(&Address::layer(empty, "scale"), half).unwrap();
    assert_eq!(number(&app, empty, "scale_z"), 100.0);
}

#[test]
fn a_camera_alone_can_be_looked_at_from_outside() {
    let (registry, mut app) = app(&["layer.new_solid", "layer.new_camera"]);
    assert!(registry.why_not("view.free_3d", &app).is_none());
    app.look_freely(false);
    assert!(app.free_view().is_some());
}

#[test]
fn from_a_side_there_is_no_perspective_until_he_walks_on() {
    let (registry, mut app) = app(&["layer.new_solid", "layer.three_d"]);
    let solid = of(&app, &LayerKind::Solid);
    app.set_value(&Address::layer(solid, "scale"), |_| Value::Pair([50.0; 2])).unwrap();
    app.set_value(&Address::layer(solid, "position"), |_| Value::Pair([500.0, 700.0])).unwrap();
    let film = app.store.project().clone();
    let ahead = |app: &App| app.free_view().unwrap().place().z.map(|n| n.round() + 0.0);
    let wide = |app: &App| {
        let corners = app.layer_corners(solid).unwrap();
        (corners[1][0] - corners[0][0]).hypot(corners[1][1] - corners[0][1])
    };
    let before = wide(&app);
    for (side, wanted) in [
        (Side::Front, [0.0, 0.0, 1.0]),
        (Side::Right, [-1.0, 0.0, 0.0]),
        (Side::Opposite, [1.0, 0.0, 0.0]),
        (Side::Top, [0.0, 1.0, 0.0]),
        (Side::Opposite, [0.0, -1.0, 0.0]),
        (Side::Front, [0.0, 0.0, 1.0]),
    ] {
        app.look_from(side);
        assert_eq!(ahead(&app), wanted, "{side:?}");
        let (view, around) = (app.free_view().unwrap(), app.orbit_middle().unwrap());
        let [x, y] = view.project(around).unwrap();
        assert!((x - view.middle[0]).abs() < 1e-3 && (y - view.middle[1]).abs() < 1e-3, "{side:?} {x} {y}");
        // As far to the side as before, whatever lies nearer or further away.
        let [ax, ay, az] = around;
        let deeper = view.project([ax + wanted[0] * 900.0, ay + wanted[1] * 900.0, az + wanted[2] * 900.0]).unwrap();
        assert!((deeper[0] - x).abs() < 1e-3 && (deeper[1] - y).abs() < 1e-3);
    }
    assert!((wide(&app) - before).abs() < before * 0.01, "as large as it was: {} {before}", wide(&app));
    let around = app.orbit_middle().unwrap();
    let flat = app.free_view().unwrap();
    app.orbit(around, [30.0, 0.0]);
    let deep = app.free_view().unwrap();
    assert!(deep.distance < flat.distance / 100.0, "the perspective is back");
    let ([ax, ay], [bx, by]) = (flat.project(around).unwrap(), deep.project(around).unwrap());
    assert!((ax - bx).hypot(ay - by) < 1e-3, "and what he walks around stays");
    let large = |v: &app_geom::space::View| v.depth(around) / v.distance;
    assert!((large(&flat) - large(&deep)).abs() < 1e-6);
    assert!(*app.store.project() == film, "nothing in the film is changed");
    registry.run("view.clean", &mut app).unwrap();
    for id in ["view.free_3d", "view.camera", "view.front", "view.right", "view.top", "view.opposite"] {
        assert_eq!(registry.why_not(id, &app).map(|r| r.0), Some("in_clean_view"));
    }
}
