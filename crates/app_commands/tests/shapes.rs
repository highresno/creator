//! What is done to picked shapes and points: the handles, G, S and R, and the commands.

#![cfg(test)]

use app_commands::holding::{Change, Given};
use app_commands::{App, HeldKeys, Pointer, Pressed, Registry, ToolShape, ViewTool};
use app_path::PointAt;
use app_project::{Address, Expression, ItemId, Thing, Value};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn draw(app: &mut App, tool: ViewTool, from: [f64; 2], to: [f64; 2], ctrl: bool) {
    let at = |at| Pointer { at, pixel: 1.0, pressure: 1.0, held: HeldKeys { ctrl, ..HeldKeys::default() } };
    app.session.view_tool = tool;
    let Pressed::Drag(mut drag) = app.tool_press(at(from), None).unwrap() else { panic!("nothing") };
    drag.moved(app, at(to)).unwrap();
    drag.end(app).unwrap();
    app.session.view_tool = ViewTool::Select;
}

/// Two squares of 200 beside each other, both picked.
fn two() -> App {
    let mut app = App::default();
    run(&mut app, "comp.new");
    draw(&mut app, ViewTool::Rectangle, [100.0, 100.0], [300.0, 300.0], false);
    draw(&mut app, ViewTool::Rectangle, [500.0, 100.0], [700.0, 300.0], false);
    let all = ids(&app);
    app.pick_shapes(all);
    app
}

fn shapes(app: &App) -> Vec<ToolShape> {
    app.holder().map(|h| app.tool_shapes(h)).unwrap_or_default()
}

fn ids(app: &App) -> Vec<ItemId> {
    shapes(app).iter().map(ToolShape::id).collect()
}

fn picked(app: &App) -> Vec<ItemId> {
    app.picked_shapes(app.holder().unwrap())
}

/// Around the points of each shape, in the comp.
fn boxes(app: &App) -> Vec<[i64; 4]> {
    let one = |shape: &ToolShape| {
        let points: Vec<_> = shape.points().map(|(_, at)| at.map(|n| n.round() as i64)).collect();
        let side = |i: usize| points.iter().map(move |p| p[i]);
        [side(0).min().unwrap(), side(1).min().unwrap(), side(0).max().unwrap(), side(1).max().unwrap()]
    };
    shapes(app).iter().map(one).collect()
}

fn change(app: &mut App, change: Change) {
    let held = app.held().unwrap();
    held.change(app, "step.move", change).unwrap();
    app.store.end_drag().unwrap();
}

fn value(app: &App, shape: ItemId, param: &str) -> Value {
    app.store.project().value(&Address::new(Thing::Item(shape), param), Frame(0)).unwrap()
}

#[test]
fn several_shapes_have_one_box_and_grow_and_turn_around_its_middle() {
    let mut app = two();
    let held = app.held().unwrap();
    assert_eq!(held.corners()[0].map(f64::round), [100.0, 100.0]);
    assert_eq!(held.corners()[2].map(f64::round), [700.0, 300.0]);
    change(&mut app, Change::Grow([2.0, 1.0]));
    assert_eq!(boxes(&app), [[-200, 100, 200, 300], [600, 100, 1000, 300]]);
    app.store.undo();
    change(&mut app, Change::Turn(90.0));
    assert_eq!(boxes(&app), [[300, -100, 500, 100], [300, 300, 500, 500]]);
    app.store.undo();
    change(&mut app, Change::Move([10.0, 20.0], Given::Hand));
    assert_eq!(boxes(&app), [[110, 120, 310, 320], [510, 120, 710, 320]]);
}

#[test]
fn one_shape_grows_along_its_own_sides_and_the_layer_stays() {
    let mut app = two();
    let first = ids(&app)[0];
    app.pick_shapes([first]);
    let layer = app.selected()[0].params.clone();
    change(&mut app, Change::Turn(90.0));
    change(&mut app, Change::GrowTo(50.0, Some(app_commands::Way::X)));
    assert_eq!(boxes(&app)[0], [100, 150, 300, 250], "its own x stands up now");
    assert_eq!(value(&app, first, "scale"), Value::Pair([50.0, 100.0]));
    assert_eq!(boxes(&app)[1], [500, 100, 700, 300]);
    assert_eq!(app.selected()[0].params, layer);
    app.pick_shapes([]);
    assert_eq!(app.held().unwrap().scale, app.held_layers().unwrap().scale, "nothing picked in it: the layer");
}

#[test]
fn picked_points_grow_together_and_the_others_stay() {
    let mut app = two();
    let all = ids(&app);
    let at = |point| PointAt { contour: 0, point };
    let has_handles = |app: &mut App, tool| {
        app.session.view_tool = tool;
        app.has_handles()
    };
    let tools = [ViewTool::Select, ViewTool::Text, ViewTool::Pen, ViewTool::Rectangle];
    assert_eq!(tools.map(|tool| has_handles(&mut app, tool)), [true, true, false, false]);
    app.session.view_tool = ViewTool::Direct;
    app.session.points = [(all[0], BTreeSet::from([at(1)]))].into();
    assert!(!app.has_handles(), "a single point is only moved");
    // The right side of the first and the left side of the second.
    app.session.points = [(all[0], [at(1), at(2)].into()), (all[1], [at(0), at(3)].into())].into();
    assert!(app.has_handles());
    change(&mut app, Change::Grow([0.5, 1.0]));
    assert_eq!(boxes(&app), [[100, 100, 350, 300], [450, 100, 700, 300]]);
    app.store.undo();
    assert_eq!(boxes(&app), [[100, 100, 300, 300], [500, 100, 700, 300]], "one step");
}

#[test]
fn ctrl_catches_on_the_ruler_guides_that_are_seen() {
    let mut app = App::default();
    run(&mut app, "comp.new");
    let comp = app.session.comp.unwrap();
    app.store.edit("guide", app.place(), |e| e.add_ruler_guide(comp, app_project::Axis::X, 640)).unwrap();
    draw(&mut app, ViewTool::Rectangle, [100.0, 100.0], [636.0, 420.0], true);
    assert_eq!(boxes(&app)[0][2], 640);
    app.session.view.ruler_guides = false;
    app.store.undo();
    draw(&mut app, ViewTool::Rectangle, [100.0, 100.0], [636.0, 420.0], true);
    assert_eq!(boxes(&app)[0][2], 636);
}

#[test]
fn shapes_dragged_with_selection_catch_with_ctrl_and_keep_what_an_expression_adds() {
    let mut app = two();
    let shape = ids(&app)[0];
    let at = Address::new(Thing::Item(shape), "position");
    let written = |app: &App| app.store.project().value(&at, Frame(0)).unwrap().pair().unwrap();
    let was = written(&app);
    let code = Expression { source: "[value[0] + 50, value[1]]".to_owned(), refs: vec![], enabled: true, seed: None };
    app.expressions = Some(Arc::new(app_expr::Scripts));
    app.store.edit("code", app.place(), |e| e.prop(&at).map(|p| p.expression = Some(code))).unwrap();
    app.pick_shapes([shape]);
    let [x, y, right, _] = boxes(&app)[0];
    assert_eq!([x, right], [150, 350]);
    let comp = app.session.comp.unwrap();
    app.store.edit("guide", app.place(), |e| e.add_ruler_guide(comp, app_project::Axis::X, 400)).unwrap();
    let at_point = |at, ctrl| Pointer { at, pixel: 1.0, pressure: 1.0, held: HeldKeys { ctrl, ..HeldKeys::default() } };
    let Pressed::Drag(mut drag) = app.tool_press(at_point([250.0, 200.0], false), None).unwrap() else { panic!() };
    drag.moved(&mut app, at_point([296.0, 220.0], true)).unwrap();
    drag.end(&mut app).unwrap();
    assert_eq!(boxes(&app)[0], [200, y + 20, 400, 320]);
    assert_eq!(written(&app), [was[0] + 50.0, was[1] + 20.0]);
    change(&mut app, Change::Move([10.0, 0.0], Given::Hand));
    assert_eq!(boxes(&app)[0][0], 210);
}

#[test]
fn the_order_goes_one_step_at_a_time_and_a_deleted_one_leaves_the_next_picked() {
    let mut app = two();
    draw(&mut app, ViewTool::Ellipse, [800.0, 100.0], [900.0, 300.0], false);
    let [a, b, c] = ids(&app)[..] else { panic!("three") };
    app.pick_shapes([a]);
    run(&mut app, "shape.move_down");
    assert_eq!(ids(&app), [b, a, c]);
    app.pick_shapes([a, c]);
    run(&mut app, "shape.move_up");
    assert_eq!(ids(&app), [a, c, b]);
    app.pick_shapes([a]);
    run(&mut app, "shape.delete");
    assert_eq!((ids(&app), picked(&app)), (vec![c, b], vec![c]));
    run(&mut app, "shape.duplicate");
    assert_eq!((ids(&app).len(), picked(&app).contains(&c)), (3, false), "the copy is picked");
}

#[test]
fn trim_repeat_and_offset_are_switched_for_all_picked() {
    for (id, switch) in [("shape.trim", "trim_on"), ("shape.repeat", "repeat_on"), ("shape.offset", "offset_on")] {
        let mut app = two();
        let all = ids(&app);
        let is_on = |app: &App| all.iter().map(|s| value(app, *s, switch) == Value::Bool(true)).collect::<Vec<_>>();
        app.pick_shapes([all[0]]);
        run(&mut app, id);
        assert_eq!(is_on(&app), [true, false], "{id}");
        app.pick_shapes(all.clone());
        run(&mut app, id);
        assert_eq!(is_on(&app), [true, true], "{id}: one was off, so all go on");
        run(&mut app, id);
        assert_eq!(is_on(&app), [false, false], "{id}");
    }
}

#[test]
fn with_no_shape_picked_a_modifier_goes_on_all_shapes_of_the_picked_layers() {
    let mut app = two();
    let first = ids(&app);
    app.pick([]);
    draw(&mut app, ViewTool::Ellipse, [800.0, 100.0], [900.0, 300.0], false);
    let all = [first.clone(), ids(&app)].concat();
    assert_eq!((all.len(), app.comp().unwrap().layers().count()), (3, 2));
    let is_on = |app: &App| all.iter().map(|s| value(app, *s, "trim_on") == Value::Bool(true)).collect::<Vec<_>>();
    app.session.parts.clear();
    run(&mut app, "layer.select_all");
    run(&mut app, "shape.trim");
    assert_eq!(is_on(&app), [true; 3]);
    // One is picked on the one layer: there it is only that one.
    app.session.parts = [first[0]].into();
    run(&mut app, "shape.trim");
    assert_eq!(is_on(&app), [false, true, false]);
}

#[test]
fn forms_become_paths_that_look_the_same_and_can_be_opened_and_turned_around() {
    let mut app = two();
    let was = boxes(&app);
    run(&mut app, "shape.to_path");
    assert_eq!(boxes(&app), was);
    assert!(Registry::default().why_not("shape.to_path", &app).is_some());
    let closed = |app: &App| shapes(app).iter().map(|s| s.values.path.contours[0].closed).collect::<Vec<_>>();
    run(&mut app, "shape.close");
    assert_eq!(closed(&app), [false, false]);
    let first = ids(&app)[0];
    app.pick_shapes([first]);
    run(&mut app, "shape.close");
    let all = ids(&app);
    app.pick_shapes(all);
    run(&mut app, "shape.close");
    assert_eq!(closed(&app), [true, true], "one was open, so all are closed");
    let points = |app: &App| shapes(app)[0].points().map(|(_, at)| at.map(f64::round)).collect::<Vec<_>>();
    let before = points(&app);
    run(&mut app, "shape.reverse");
    let mut after = points(&app);
    assert_ne!(after, before);
    after.reverse();
    let start = after.iter().position(|p| *p == before[0]).unwrap();
    after.rotate_left(start);
    assert_eq!(after, before, "the same points the other way");
}

#[test]
fn picked_points_become_smooth_or_corners_or_go() {
    let mut app = two();
    let first = ids(&app)[0];
    app.pick_shapes([first]);
    app.session.view_tool = ViewTool::Direct;
    app.session.points = [(first, [PointAt { contour: 0, point: 0 }].into())].into();
    let handles = |app: &App| {
        let point = shapes(app)[0].values.path.contours[0].points[0];
        point.before != [0.0; 2] && point.after != [0.0; 2]
    };
    assert!(!handles(&app));
    run(&mut app, "shape.make_smooth");
    assert!(handles(&app));
    run(&mut app, "shape.make_corner");
    assert!(!handles(&app));
    run(&mut app, "shape.delete_points");
    assert_eq!(shapes(&app)[0].points().count(), 3);
}

#[test]
fn each_drawing_tool_is_chosen_by_its_command_and_draws_its_own_form() {
    let forms = [("rect", "rectangle", 4), ("ellipse", "ellipse", 4), ("polygon", "polygon", 5), ("star", "star", 10)];
    for (id, form, points) in forms {
        let mut app = App::default();
        run(&mut app, "comp.new");
        run(&mut app, &format!("tool.{id}"));
        let tool = app.session.view_tool;
        assert!(tool.is_form(), "{id}");
        draw(&mut app, tool, [100.0, 100.0], [300.0, 300.0], false);
        let shape = ids(&app)[0];
        assert_eq!(value(&app, shape, "form"), Value::Choice(form.into()));
        assert_eq!(shapes(&app)[0].points().count(), points, "{id}");
    }
    let mut app = two();
    for (id, tool) in
        [("tool.pen", ViewTool::Pen), ("tool.direct", ViewTool::Direct), ("tool.select", ViewTool::Select)]
    {
        run(&mut app, id);
        assert_eq!(app.session.view_tool, tool);
    }
}

#[test]
fn what_is_picked_in_a_layer_is_framed_and_not_all_of_the_layer() {
    let mut app = two();
    let layer = app.session.active.unwrap();
    let around = |app: &App| {
        let outline = app.picked_outline(layer).unwrap();
        outline.iter().map(|p| p[0].round()).fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)])
    };
    assert_eq!(around(&app), [100.0, 700.0]);
    let last = ids(&app)[1];
    app.pick_shapes([last]);
    assert_eq!(around(&app), [500.0, 700.0]);
    app.pick_shapes([]);
    assert_eq!(around(&app), [100.0, 700.0]);
}
