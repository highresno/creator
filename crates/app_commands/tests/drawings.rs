//! What Selection moves on a vector layer, and where the anchor of the layer is after that.

#![cfg(test)]

use app_commands::holding::{Change, Given};
use app_commands::{App, HeldKeys, Pointer, Pressed, Registry, ViewTool};
use app_project::{Address, ItemId, LayerId, Thing, Value};
use app_time::Frame;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

/// As the panel does it: `under` = the layer there.
fn drag(app: &mut App, from: [f64; 2], to: [f64; 2]) -> bool {
    let at = |at| Pointer { at, pixel: 1.0, pressure: 1.0, held: HeldKeys::default() };
    let under = app.layer_at(from, 2.0);
    let Pressed::Drag(mut drag) = app.tool_press(at(from), under).unwrap() else { return false };
    drag.moved(app, at([from[0] + 7.0, from[1] + 50.0])).unwrap();
    drag.moved(app, at(to)).unwrap();
    drag.end(app).unwrap();
    true
}

fn click(app: &mut App, at: [f64; 2]) {
    let pointer = Pointer { at, pixel: 1.0, pressure: 1.0, held: HeldKeys::default() };
    let under = app.layer_at(at, 2.0);
    if let Pressed::Drag(drag) = app.tool_press(pointer, under).unwrap() {
        drag.end(app).unwrap();
    }
}

fn draw(app: &mut App, tool: ViewTool, [x, y]: [f64; 2]) {
    app.session.view_tool = tool;
    assert!(drag(app, [x - 50.0, y - 50.0], [x + 50.0, y + 50.0]));
    app.session.view_tool = ViewTool::Select;
}

/// A layer with squares of 100 around these places. The last one is picked.
fn squares(places: &[[f64; 2]]) -> App {
    let mut app = App::default();
    run(&mut app, "comp.new");
    places.iter().for_each(|at| draw(&mut app, ViewTool::Rectangle, *at));
    app
}

fn layer(app: &App) -> LayerId {
    app.session.active.unwrap()
}

fn value(app: &App, layer: LayerId, param: &str) -> [f64; 2] {
    app.value_now(&Address::layer(layer, param)).unwrap().pair().unwrap()
}

fn set(app: &mut App, at: &Address, value: &Value) {
    app.set_value(at, |_| value.clone()).unwrap();
}

/// Where the middle of each shape is seen.
fn seen(app: &App) -> Vec<[f64; 2]> {
    let shapes = app.tool_shapes(Thing::Layer(layer(app)));
    shapes.iter().map(|s| s.to_comp.point([0.0; 2]).map(|n| (n * 10.0).round() / 10.0)).collect()
}

fn anchor_seen(app: &App) -> [f64; 2] {
    let layer = app.store.project().layer(layer(app)).unwrap();
    app.anchor_seen(layer).unwrap().map(|n| (n * 10.0).round() / 10.0)
}

fn shapes(app: &App) -> Vec<ItemId> {
    app.shape_items(Thing::Layer(layer(app))).iter().map(|s| s.id).collect()
}

fn change(app: &mut App, change: Change) {
    app.held().unwrap().change(app, "step.move", change).unwrap();
    app.store.end_drag().unwrap();
}

#[test]
fn a_shape_alone_takes_its_layer_and_the_anchor_along() {
    for tool in [ViewTool::Rectangle, ViewTool::Star] {
        for is_picked in [true, false] {
            let mut a = squares(&[]);
            draw(&mut a, tool, [200.0, 200.0]);
            let was = a.tool_shapes(Thing::Layer(layer(&a)))[0].values.position;
            if !is_picked {
                a.pick_shapes([]);
            }
            assert!(drag(&mut a, [200.0, 200.0], [300.0, 260.0]));
            assert_eq!(value(&a, layer(&a), "position"), [300.0, 260.0]);
            assert_eq!(a.tool_shapes(Thing::Layer(layer(&a)))[0].values.position, was);
            assert_eq!((seen(&a), anchor_seen(&a)), (vec![[300.0, 260.0]], [300.0, 260.0]));
        }
    }
}

#[test]
fn its_place_is_keyed_on_the_layer() {
    let mut a = squares(&[[200.0, 200.0]]);
    let at = Address::layer(layer(&a), "position");
    a.toggle_key(&at).unwrap();
    a.session.auto_key = true;
    a.go_to(Frame(10));
    drag(&mut a, [200.0, 200.0], [300.0, 200.0]);
    assert_eq!(a.store.project().prop(&at).unwrap().keys.len(), 2);
    a.go_to(Frame(0));
    assert_eq!(seen(&a), [[200.0, 200.0]]);
}

#[test]
fn a_shape_alone_grows_around_the_anchor_of_its_layer_and_turns_with_it() {
    let mut a = squares(&[[200.0, 200.0]]);
    let (id, shape) = (layer(&a), Thing::Item(shapes(&a)[0]));
    // The anchor on its left top corner.
    a.held_layers().unwrap().change(&mut a, "step.anchor", Change::Anchor([-50.0, -50.0])).unwrap();
    a.store.end_drag().unwrap();
    let held = a.held().unwrap();
    assert!(held.has_anchor);
    assert_eq!(held.pivot(), [150.0, 150.0]);
    change(&mut a, Change::Grow([2.0, 1.0]));
    assert_eq!(a.value_now(&Address::new(shape, "scale")), Some(Value::Pair([200.0, 100.0])));
    assert_eq!((value(&a, id, "scale"), anchor_seen(&a)), ([100.0; 2], [150.0, 150.0]));
    let corners = a.held().unwrap().corners().map(|p| p.map(f64::round));
    assert_eq!(corners, [[150.0, 150.0], [350.0, 150.0], [350.0, 250.0], [150.0, 250.0]]);
    change(&mut a, Change::Turn(90.0));
    assert_eq!(a.value_now(&Address::layer(id, "rotation")), Some(Value::Number(90.0)));
    assert_eq!(a.value_now(&Address::new(shape, "rotation")), Some(Value::Number(0.0)));
    assert_eq!(anchor_seen(&a), [150.0, 150.0]);
}

#[test]
fn with_none_picked_the_layer_goes_and_a_click_goes_into_it() {
    let mut a = squares(&[[200.0, 200.0], [400.0, 200.0]]);
    a.pick_shapes([]);
    drag(&mut a, [400.0, 200.0], [410.0, 220.0]);
    assert_eq!(seen(&a), [[210.0, 220.0], [410.0, 220.0]]);
    assert!(a.picked_shapes(Thing::Layer(layer(&a))).is_empty());
    click(&mut a, [410.0, 220.0]);
    assert_eq!(a.picked_shapes(Thing::Layer(layer(&a))), shapes(&a)[1..]);
    drag(&mut a, [410.0, 220.0], [510.0, 220.0]);
    assert_eq!(seen(&a), [[210.0, 220.0], [510.0, 220.0]]);
    // All of them = the layer again.
    let (place, all) = (value(&a, layer(&a), "position"), shapes(&a));
    a.pick_shapes(all);
    drag(&mut a, [210.0, 220.0], [210.0, 230.0]);
    assert_eq!(value(&a, layer(&a), "position"), [place[0], place[1] + 10.0]);
}

#[test]
fn the_anchor_stays_in_the_middle_of_several_shapes() {
    let mut a = squares(&[[200.0, 200.0], [400.0, 200.0]]);
    assert_eq!(anchor_seen(&a), [300.0, 200.0], "a new one");
    let turned = Address::layer(layer(&a), "rotation");
    set(&mut a, &turned, &Value::Number(90.0));
    assert_eq!(seen(&a), [[300.0, 100.0], [300.0, 300.0]]);
    drag(&mut a, [300.0, 300.0], [300.0, 500.0]);
    assert_eq!((seen(&a), anchor_seen(&a)), (vec![[300.0, 100.0], [300.0, 500.0]], [300.0, 300.0]));
    let ids = shapes(&a);
    let place = |i: usize| Address::new(Thing::Item(ids[i]), "position");
    // A number he writes, on both at once.
    a.pick_shapes(ids.clone());
    let was = seen(&a);
    a.set_value(&place(0), |p| p.map(|i, n| if i == 0 { n + 20.0 } else { n })).unwrap();
    assert_eq!(seen(&a)[0], [was[0][0], was[0][1] + 20.0]);
    let [first, last] = seen(&a)[..] else { panic!() };
    assert_eq!(anchor_seen(&a), [300.0, f64::midpoint(first[1], last[1])]);
    a.pick_shapes([ids[1]]);
    run(&mut a, "shape.delete");
    assert_eq!((seen(&a), anchor_seen(&a)), (vec![first], first));
}

#[test]
fn an_anchor_he_has_moved_or_a_layer_with_keys_is_left_alone() {
    let mut a = squares(&[[200.0, 200.0], [400.0, 200.0]]);
    let id = layer(&a);
    a.held_layers().unwrap().change(&mut a, "step.anchor", Change::Anchor([30.0, 0.0])).unwrap();
    a.store.end_drag().unwrap();
    drag(&mut a, [400.0, 200.0], [600.0, 200.0]);
    assert_eq!((seen(&a), anchor_seen(&a)), (vec![[200.0, 200.0], [600.0, 200.0]], [330.0, 200.0]));
    for param in ["anchor", "position", "scale", "rotation"] {
        let mut a = squares(&[[200.0, 200.0], [400.0, 200.0]]);
        let id = layer(&a);
        a.toggle_key(&Address::layer(id, param)).unwrap();
        drag(&mut a, [400.0, 200.0], [600.0, 200.0]);
        assert_eq!((seen(&a)[1], anchor_seen(&a)), ([600.0, 200.0], [300.0, 200.0]), "{param}");
    }
    assert_eq!(a.session.active, Some(id));
}

#[test]
fn the_middle_of_a_star_is_its_own() {
    let mut a = squares(&[]);
    draw(&mut a, ViewTool::Star, [200.0, 200.0]);
    let at = Address::new(Thing::Item(shapes(&a)[0]), "position");
    set(&mut a, &at, &Value::Pair([260.0, 200.0]));
    assert_eq!((seen(&a), anchor_seen(&a)), (vec![[260.0, 200.0]], [260.0, 200.0]));
    draw(&mut a, ViewTool::Rectangle, [500.0, 200.0]);
    assert!(anchor_seen(&a)[0] > 370.0, "{:?}", anchor_seen(&a));
}

#[test]
fn several_picked_layers_go_together_whichever_is_pressed() {
    let mut a = squares(&[[200.0, 200.0]]);
    for x in [400.0, 600.0] {
        a.pick([]);
        draw(&mut a, ViewTool::Rectangle, [x, 200.0]);
    }
    let all: Vec<_> = a.comp().unwrap().layers().map(|l| l.id).collect();
    assert_eq!(all.len(), 3);
    for x in [200.0, 400.0, 600.0] {
        a.pick(all.clone());
        assert!(drag(&mut a, [x, 200.0], [x, 300.0]), "{x}");
        let mut places: Vec<_> = all.iter().map(|l| value(&a, *l, "position")).collect();
        places.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(places, [[200.0, 300.0], [400.0, 300.0], [600.0, 300.0]]);
        assert_eq!(a.selected().len(), 3);
        a.store.undo();
    }
    click(&mut a, [200.0, 200.0]);
    assert_eq!(a.selected().len(), 1);
    // The keys do the same, also when a shape was picked in one of them.
    let last = shapes(&a);
    a.pick(all);
    a.pick_shapes(last);
    change(&mut a, Change::Move([10.0, 0.0], Given::Hand));
    let moved = a.selected().iter().map(|l| value(&a, l.id, "position")[0] % 100.0).collect::<Vec<_>>();
    assert_eq!(moved, [10.0; 3]);
}
