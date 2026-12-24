//! Cameras and layers in space, by command.

#![cfg(test)]

use app_commands::{App, Registry};
use app_project::{Address, LayerId, LayerKind, Thing, Value};

fn with(commands: &[&str]) -> App {
    let mut app = App::default();
    commands.iter().for_each(|id| run(&mut app, id));
    app
}

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn in_space(app: &App) -> usize {
    app.comp().unwrap().layers().filter(|l| l.is_in_space() && l.kind != LayerKind::Camera).count()
}

fn camera(app: &App) -> LayerId {
    app.comp().unwrap().layers().find(|l| l.kind == LayerKind::Camera).unwrap().id
}

#[test]
fn the_first_camera_lies_on_top_and_makes_layers_stand_in_space() {
    let mut app = with(&["layer.new_solid", "layer.new_adjustment", "layer.new_solid", "layer.new_solid"]);
    let low = app.comp().unwrap().draw_order()[0].id;
    app.pick([low]);
    run(&mut app, "layer.new_camera");
    let top = app.comp().unwrap().draw_order().last().unwrap().id;
    assert_eq!((top, app.session.active, in_space(&app)), (camera(&app), Some(top), 1), "only the picked one");
    app.store.undo();
    assert_eq!((in_space(&app), app.comp().unwrap().layers().count()), (0, 4), "one step");
    app.pick([]);
    run(&mut app, "layer.new_camera");
    assert_eq!(in_space(&app), 3, "all that can");
    app.store.undo();
    app.pick([low]);
    run(&mut app, "layer.three_d");
    app.pick([]);
    run(&mut app, "layer.new_camera");
    assert_eq!(in_space(&app), 1, "he has chosen himself");
}

#[test]
fn the_switch_does_the_same_to_all_that_are_picked() {
    let mut app = with(&["layer.new_solid", "layer.three_d", "layer.new_solid", "layer.new_empty", "layer.select_all"]);
    assert_eq!(in_space(&app), 1);
    run(&mut app, "layer.three_d");
    assert_eq!(in_space(&app), 3);
    run(&mut app, "layer.three_d");
    assert_eq!(in_space(&app), 0);
}

#[test]
fn the_place_as_a_whole_takes_the_depth_along() {
    let mut app = with(&["layer.new_solid", "layer.three_d", "key.position", "key.rotation", "key.scale"]);
    let layer = app.targets()[0];
    let keys = |app: &App, param| app.store.project().prop(&Address::layer(layer, param)).unwrap().keys.len();
    let count = |app: &App| ["position", "position_z", "rotation", "rotation_x", "rotation_y"].map(|p| keys(app, p));
    assert_eq!((count(&app), keys(&app, "scale_z")), ([1; 5], 0), "a flat layer has nothing to spread");
    app.store
        .edit("test", app.place(), |e| {
            e.change_value(&Address::layer(layer, "position_z"), app_time::Frame(0), &Value::Number(300.0), false)
        })
        .unwrap();
    run(&mut app, "layer.reset_position");
    let at = Address::layer(layer, "position_z");
    assert_eq!(app.eval().value(&at, app.now().unwrap()), Some(Value::Number(0.0)));
    run(&mut app, "key.clear_position");
    assert_eq!(count(&app), [0, 0, 1, 1, 1]);
}

#[test]
fn a_camera_can_not_look_at_what_hangs_on_it() {
    let mut app = with(&["layer.new_solid", "layer.new_empty", "layer.new_adjustment", "layer.new_camera"]);
    let (camera, at) = (camera(&app), Address::layer(camera(&app), "look_at"));
    assert_eq!(app.may_point_at(&at).len(), 2, "not the adjustment layer, not itself");
    let child = app.comp().unwrap().draw_order()[0].id;
    app.pick([child]);
    app.set_parent(Some(camera)).unwrap();
    app.pick([camera]);
    assert!(!app.may_point_at(&at).contains(&Thing::Layer(child)));
}
