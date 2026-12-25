//! Moving, scaling and turning everything that is picked, whatever it hangs on.

#![cfg(test)]

use app_commands::holding::{Change, Given};
use app_commands::places::around;
use app_commands::{App, Link, Part, Registry, Switch};
use app_project::content::StyledText;
use app_project::{Address, LayerId, Thing, Value};
use app_time::Frame;
use std::sync::Arc;

fn app(commands: &[&str]) -> App {
    let (mut app, registry) = (App::default(), Registry::default());
    commands.iter().for_each(|c| registry.run(c, &mut app).unwrap());
    app
}

fn set(app: &mut App, layer: LayerId, param: &str, value: Value) {
    app.store
        .edit("set", app.place(), |e| e.change_value(&Address::layer(layer, param), Frame(0), &value, false))
        .unwrap();
}

fn set_at(app: &mut App, layer: LayerId, frame: i64, param: &str, value: Value) {
    app.store.edit("set", app.place(), |e| e.set_key(&Address::layer(layer, param), Frame(frame), &value)).unwrap();
}

fn pair(app: &App, layer: LayerId, param: &str) -> [f64; 2] {
    app.eval().value(&Address::layer(layer, param), app.now().unwrap()).unwrap().pair().unwrap()
}

fn number(app: &App, layer: LayerId, param: &str) -> f64 {
    app.eval().value(&Address::layer(layer, param), app.now().unwrap()).unwrap().number().unwrap()
}

fn near(a: [f64; 2], b: [f64; 2]) {
    assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6, "{a:?} {b:?}");
}

#[test]
fn three_layers_move_as_far_also_one_in_a_turned_parent_as_one_step() {
    let mut app = app(&["layer.new_empty", "layer.new_solid", "layer.new_solid", "layer.new_solid"]);
    let all: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
    let [parent, a, b, c] = all[..] else { panic!() };
    set(&mut app, parent, "rotation", Value::Number(90.0));
    app.store.edit("tie", app.place(), |e| e.set_parent(b, Some(parent), Frame(0))).unwrap();
    app.pick([a, b, c]);
    let place = |app: &App, l| {
        let pivot = pair(app, l, "anchor");
        app.eval().layer_matrix(l, app.now().unwrap()).point(pivot)
    };
    let before = [a, b, c].map(|l| place(&app, l));
    let held = app.held_layers().unwrap();
    for by in [[5.0, 500.0], [100.0, 30.0]] {
        held.change(&mut app, "step.move", Change::Move(by, Given::Hand)).unwrap();
    }
    app.store.end_drag().unwrap();
    for (layer, [x, y]) in [a, b, c].into_iter().zip(before) {
        near(place(&app, layer), [x + 100.0, y + 30.0]);
    }
    app.store.undo();
    assert_eq!([a, b, c].map(|l| place(&app, l)), before);
}

#[test]
fn growing_and_turning_give_each_the_same_and_typing_the_same_size() {
    let mut app = app(&["layer.new_solid", "layer.new_solid"]);
    let [a, b] = app.comp().unwrap().layers().map(|l| l.id).collect::<Vec<_>>()[..] else { panic!() };
    set(&mut app, a, "scale", Value::Pair([50.0, 20.0]));
    app.pick([a, b]);
    let held = app.held_layers().unwrap();
    let scales = |app: &App| [pair(app, a, "scale"), pair(app, b, "scale")];
    held.change(&mut app, "step.scale", Change::Grow([2.0, 1.0])).unwrap();
    assert_eq!(scales(&app), [[100.0, 20.0], [200.0, 100.0]]);
    held.change(&mut app, "step.scale", Change::GrowTo(25.0, None)).unwrap();
    assert_eq!(scales(&app), [[25.0, 10.0], [25.0, 25.0]]);
    app.store.cancel_drag().unwrap();
    held.change(&mut app, "step.turn", Change::Turn(400.0)).unwrap();
    assert_eq!((number(&app, a, "rotation"), number(&app, b, "rotation")), (400.0, 400.0));
}

#[test]
fn the_anchor_moves_and_the_picture_stays() {
    let mut app = app(&["layer.new_solid"]);
    let layer = app.session.active.unwrap();
    set(&mut app, layer, "scale", Value::Pair([50.0, -30.0]));
    set(&mut app, layer, "rotation", Value::Number(33.0));
    let corners = app.layer_corners(layer).unwrap();
    app.held_layers().unwrap().change(&mut app, "step.anchor", Change::Anchor([-70.0, 11.0])).unwrap();
    app.store.end_drag().unwrap();
    for (now, was) in app.layer_corners(layer).unwrap().into_iter().zip(corners) {
        near(now, was);
    }
    Registry::default().run("layer.center_anchor", &mut app).unwrap();
    near(app.layer_corners(layer).unwrap()[0], corners[0]);
    let [x0, y0, x1, y1] = app.layer_box(layer).unwrap();
    near(pair(&app, layer, "anchor"), [x1 / 2.0 + x0 / 2.0, y1 / 2.0 + y0 / 2.0]);
}

#[test]
fn the_picture_stays_at_all_times_when_only_the_position_has_keys() {
    for auto in [false, true] {
        let mut app = app(&["layer.new_solid", "key.position", "key.rotation"]);
        let layer = app.session.active.unwrap();
        app.go_to(Frame(40));
        app.session.auto_key = true;
        set_at(&mut app, layer, 40, "position", Value::Pair([900.0, 300.0]));
        set_at(&mut app, layer, 40, "rotation", Value::Number(90.0));
        app.session.auto_key = auto;
        let corners = |app: &mut App, at: i64| {
            app.go_to(Frame(at));
            app.layer_corners(layer).unwrap()
        };
        let before = [0, 40].map(|at| corners(&mut app, at));
        app.go_to(Frame(20));
        let now = app.layer_corners(layer).unwrap();
        let held = app.held_layers().unwrap();
        held.change(&mut app, "step.anchor", Change::Anchor([-70.0, 11.0])).unwrap();
        held.change(&mut app, "step.anchor", Change::Anchor([-170.0, 21.0])).unwrap();
        app.store.end_drag().unwrap();
        for (at, was) in [0, 40].into_iter().zip(before) {
            for (now, was) in corners(&mut app, at).into_iter().zip(was) {
                near(now, was);
            }
        }
        // Turning on the way it can not be exact, but it is no jump of its whole way either.
        let after = corners(&mut app, 20);
        let far = (after[0][0] - now[0][0]).hypot(after[0][1] - now[0][1]);
        assert!(far < 60.0, "{far}");
        assert_eq!(app.store.project().prop(&Address::layer(layer, "position")).unwrap().keys.len(), 2);
    }
}

#[test]
fn a_text_is_held_around_its_letters_and_locked_layers_are_not_held() {
    let mut app = app(&["text.new"]);
    let text = app.session.active.unwrap();
    let words = StyledText { text: "Hello".into(), ..StyledText::default() };
    set(&mut app, text, "text", Value::StyledText(Arc::new(words)));
    let [x0, y0, x1, y1] = app.layer_box(text).unwrap();
    assert!(x1 - x0 > 10.0 && y1 - y0 > 10.0);
    assert_eq!(around(app.layer_corners(text).unwrap()).map(|b| b[2] > b[0]), Some(true));
    let track = app.comp().unwrap().tracks[0].id;
    app.toggle_track(track, Switch::Locked).unwrap();
    assert!(app.held_layers().is_none());
}

#[test]
fn an_animated_layer_gets_a_key_where_it_is_reset() {
    let mut app = app(&["layer.new_solid", "key.position"]);
    let layer = app.session.active.unwrap();
    app.go_to(Frame(10));
    app.session.auto_key = true;
    let held = app.held_layers().unwrap();
    held.change(&mut app, "step.move", Change::Move([9.4, 0.0], Given::Hand)).unwrap();
    app.store.end_drag().unwrap();
    Registry::default().run("layer.reset_position", &mut app).unwrap();
    let keys = |app: &App| app.selected()[0].params.get("position").unwrap().keys.len();
    assert_eq!((keys(&app), pair(&app, layer, "position")), (2, [1920.0, 1080.0]));
}

#[test]
fn what_is_written_changes_and_an_expression_on_it_is_not_counted_twice() {
    let mut app = app(&["layer.new_solid"]);
    app.expressions = Some(std::sync::Arc::new(app_expr::Scripts));
    let layer = app.session.active.unwrap();
    let at = Address::layer(layer, "position");
    app.write_code(&at, "[value[0] + 100, value[1]]").unwrap();
    let seen = |app: &App| app.eval().value(&at, app.now().unwrap()).unwrap().pair().unwrap();
    near(seen(&app), [2020.0, 1080.0]);
    app.held_layers().unwrap().change(&mut app, "step.move", Change::Move([10.0, 0.0], Given::Hand)).unwrap();
    app.store.end_drag().unwrap();
    near(seen(&app), [2030.0, 1080.0]);
}

#[test]
fn a_child_that_is_picked_with_its_parent_moves_as_far_as_the_parent() {
    let mut app = app(&["layer.new_solid", "layer.new_solid"]);
    let layers: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    app.pick([layers[0]]);
    app.set_parent(Some(layers[1])).unwrap();
    app.pick(layers.clone());
    let middle = |app: &App, l| app.eval().layer_matrix(l, app.now().unwrap()).point([1920.0, 1080.0]);
    app.held_layers().unwrap().change(&mut app, "step.move", Change::Move([100.0, 0.0], Given::Hand)).unwrap();
    app.store.end_drag().unwrap();
    layers.iter().for_each(|l| near(middle(&app, *l), [2020.0, 1080.0]));
}

#[test]
fn an_anchor_typed_dragged_or_put_back_leaves_every_picked_layer_where_it_is_seen() {
    let mut app = app(&["layer.new_solid", "layer.new_solid", "layer.new_solid"]);
    let all: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
    let [flat, turned, deep] = all[..] else { panic!() };
    set(&mut app, turned, "scale", Value::Pair([50.0, -30.0]));
    set(&mut app, turned, "rotation", Value::Number(33.0));
    app.pick([deep]);
    Registry::default().run("layer.three_d", &mut app).unwrap();
    set(&mut app, deep, "rotation_y", Value::Number(40.0));
    app.pick(all.clone());
    let corners = |app: &App| all.iter().map(|l| app.layer_corners(*l).unwrap()).collect::<Vec<_>>();
    let before = corners(&app);
    let same = |app: &App| {
        let now = corners(app);
        now.iter().flatten().zip(before.iter().flatten()).for_each(|(now, was)| near(*now, *was));
    };
    let at = Address::layer(flat, "anchor");
    let write = |to: f64| move |was: &Value| Part::X.write(was, to, Link::Off);
    app.set_value(&at, write(40.0)).unwrap();
    assert_eq!(all.iter().map(|l| pair(&app, *l, "anchor")[0]).collect::<Vec<_>>(), [40.0; 3]);
    same(&app);
    for to in [90.0, 300.0] {
        app.drag_value(&at, write(to)).unwrap();
        same(&app);
    }
    app.store.end_drag().unwrap();
    app.set_value(&Address::layer(deep, "anchor_z"), |_| Value::Number(25.0)).unwrap();
    same(&app);
    app.reset_value(&at).unwrap();
    same(&app);
}

#[test]
fn a_child_that_is_picked_with_its_parent_turns_and_grows_only_once() {
    for change in [Change::Turn(30.0), Change::Grow([2.0; 2]), Change::GrowTo(200.0, None)] {
        let mut app = app(&["layer.new_solid", "layer.new_solid"]);
        let layers: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
        app.pick([layers[0]]);
        app.set_parent(Some(layers[1])).unwrap();
        app.pick(layers.clone());
        app.held_layers().unwrap().change(&mut app, "step.scale", change).unwrap();
        app.store.end_drag().unwrap();
        let [child, parent] = [layers[0], layers[1]].map(|l| app.layer_corners(l).unwrap());
        for (child, parent) in child.into_iter().zip(parent) {
            near(child, parent);
        }
    }
}

#[test]
fn a_mirrored_layer_that_gets_a_size_stays_mirrored() {
    let mut app = app(&["layer.new_solid"]);
    let layer = app.session.active.unwrap();
    for (was, wanted) in [([-120.0, 120.0], [-50.0, 50.0]), ([100.0, -40.0], [50.0, -20.0])] {
        set(&mut app, layer, "scale", Value::Pair(was));
        app.held_layers().unwrap().change(&mut app, "step.scale", Change::GrowTo(50.0, None)).unwrap();
        app.store.end_drag().unwrap();
        near(pair(&app, layer, "scale"), wanted);
    }
}

/// A small solid in the middle, with one over it that covers everything.
fn covered(over: &str) -> (App, LayerId, LayerId) {
    let app = app(&["layer.new_solid", over]);
    let layers: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    (app, layers[0], layers[1])
}

const HERE: [f64; 2] = [1000.0, 700.0];

#[test]
fn a_click_goes_through_what_has_nothing_to_see_there() {
    let (app_, below, over) = covered("layer.new_adjustment");
    assert_eq!(app_.layer_at(HERE, 1.0), Some(below));
    let mut alone = app_;
    alone.store.edit("gone", alone.place(), |e| e.remove(&[Thing::Layer(below)], Frame(0))).unwrap();
    assert_eq!(alone.layer_at(HERE, 1.0), Some(over), "nothing else is there");
    let (mut app, below, over) = covered("layer.new_solid");
    assert_eq!(app.layer_at(HERE, 1.0), Some(over));
    set(&mut app, over, "opacity", Value::Number(0.0));
    assert_eq!(app.layer_at(HERE, 1.0), Some(below));
}

#[test]
fn a_comp_is_hit_where_its_own_layers_are() {
    let (mut app, below, over) = covered("layer.new_solid");
    set(&mut app, over, "solid_size", Value::Pair([200.0, 200.0]));
    app.pick([over]);
    Registry::default().run("layer.precompose", &mut app).unwrap();
    let nested = app.session.active.unwrap();
    let corner = app.layer_corners(nested).unwrap()[0];
    assert!(corner[0] < 1.0, "it is as large as the comp: {corner:?}");
    assert_eq!(app.layer_at(HERE, 1.0), Some(below));
    let inner = app.store.project().comps().flat_map(|c| c.layers()).find(|l| l.id == over).unwrap().id;
    let at = pair(&app, inner, "position");
    let anchor = pair(&app, inner, "anchor");
    assert_eq!(app.layer_at([at[0] - anchor[0] + 100.0, at[1] - anchor[1] + 100.0], 1.0), Some(nested));
}
