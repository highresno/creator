//! Drawing in the viewer, with the pointer.

use crate::bench::Bench;
use app_commands::{App, ViewTool};
use app_project::{Address, Family, LayerKind, Thing, Value};
use egui::{Key, Modifiers, PointerButton, pos2};

const POINT_AT: [f32; 2] = [620.0, 330.0];

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn shapes(bench: &mut Bench) -> usize {
    app(bench).selected().first().map_or(0, |l| l.items.of(Family::Shape).len())
}

#[test]
fn a_dragged_rectangle_becomes_a_vector_layer_and_the_next_one_lands_in_it() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(POINT_AT[0], POINT_AT[1]);
    app(&mut bench).session.view_tool = ViewTool::Rectangle;
    bench.drag([400.0, 200.0], [600.0, 350.0]);
    assert_eq!(app(&mut bench).selected()[0].kind, LayerKind::Vector);
    app(&mut bench).session.view_tool = ViewTool::Star;
    bench.drag([700.0, 200.0], [850.0, 350.0]);
    assert_eq!(shapes(&mut bench), 2);
    bench.key(Modifiers::NONE, Key::A);
    assert_eq!(app(&mut bench).session.view_tool, ViewTool::Direct);
    bench.press(500.0, 200.0);
    bench.press(400.0, 200.0);
    assert_eq!(app(&mut bench).session.points.len(), 1);
    bench.picture("shapes");
}

#[test]
fn the_pen_draws_a_line_that_esc_ends_and_then_esc_goes_back_to_selection() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(POINT_AT[0], POINT_AT[1]);
    bench.key(Modifiers::NONE, Key::P);
    bench.press(400.0, 400.0);
    bench.drag([550.0, 250.0], [620.0, 250.0]);
    bench.press(750.0, 400.0);
    bench.point(820.0, 250.0);
    bench.picture("pen");
    let line = app(&mut bench).growing().unwrap();
    assert_eq!(line.points().count(), 3);
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(app(&mut bench).growing().is_none());
    assert_eq!(app(&mut bench).session.view_tool, ViewTool::Pen);
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(app(&mut bench).session.view_tool, ViewTool::Select);
    assert_eq!(app(&mut bench).selected().len(), 1, "Esc does one thing at a time");
}

#[test]
fn x_over_the_viewer_takes_the_picked_point_then_the_shape_then_the_layer() {
    let mut bench = Bench::with(&["comp.new"]);
    app(&mut bench).session.view_tool = ViewTool::Rectangle;
    bench.drag([400.0, 200.0], [600.0, 350.0]);
    bench.key(Modifiers::NONE, Key::A);
    bench.press(400.0, 200.0);
    bench.key(Modifiers::NONE, Key::X);
    let shape = *app(&mut bench).session.parts.last().unwrap();
    assert_eq!(app(&mut bench).tool_shape(shape).unwrap().points().count(), 3);
    bench.key(Modifiers::NONE, Key::X);
    assert_eq!(shapes(&mut bench), 0);
    assert_eq!(app(&mut bench).selected().len(), 1);
    bench.key(Modifiers::NONE, Key::X);
    assert!(app(&mut bench).selected().is_empty());
}

#[test]
fn he_paints_erases_and_sets_the_brush_with_the_pointer() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(POINT_AT[0], POINT_AT[1]);
    bench.key(Modifiers::NONE, Key::B);
    app(&mut bench).shelf.brushes.color = [1.0, 0.5, 0.0, 1.0];
    // Alt and the right button: larger to the right. No menu comes of it.
    bench.held(Modifiers::ALT);
    let before = app(&mut bench).brush().size;
    let (from, to) = (pos2(600.0, 300.0), pos2(640.0, 300.0));
    bench.button(PointerButton::Secondary, from, true);
    bench.point(to.x, to.y);
    let seen = bench.picture("brush_size");
    // 380 pixels across at the size the comp has here: the line is this far left of where the drag began.
    assert!((552..562).any(|x| seen.at(x, 300)[0] > 150), "no ring");
    bench.button(PointerButton::Secondary, to, false);
    let size = app(&mut bench).brush().size;
    assert!(size > before + 60.0, "{size}");
    bench.held(Modifiers::CTRL);
    bench.button(PointerButton::Secondary, to, true);
    bench.point(from.x, from.y);
    bench.button(PointerButton::Secondary, from, false);
    bench.held(Modifiers::NONE);
    let hardness = app(&mut bench).brush().hardness;
    assert!((80.0..95.0).contains(&hardness), "{hardness}");
    bench.drag([500.0, 250.0], [700.0, 350.0]);
    assert_eq!(app(&mut bench).selected()[0].kind, LayerKind::Paint);
    assert!(app(&mut bench).session.at_work.is_none());
    // The menu with how it is set.
    bench.press_right(560.0, 280.0);
    bench.picture("brush");
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(app(&mut bench).session.view_tool, ViewTool::Brush, "Esc closed the menu and no more");
    // Alt and a press takes the colour that is there.
    app(&mut bench).shelf.brushes.color = [1.0; 4];
    bench.held(Modifiers::ALT);
    bench.press(600.0, 300.0);
    bench.until("the colour is taken", |b| b.window().desk.app.shelf.brushes.color != [1.0; 4]);
    bench.held(Modifiers::NONE);
    let [r, g, b, _] = app(&mut bench).shelf.brushes.color;
    assert!(r > 0.9 && (g - 0.5).abs() < 0.1 && b < 0.1, "{r} {g} {b}");
    bench.key(Modifiers::NONE, Key::E);
    let step = app(&mut bench).store.revision();
    bench.drag([600.0, 200.0], [600.0, 400.0]);
    assert!(app(&mut bench).store.revision() > step);
    bench.point(720.0, 250.0);
    bench.picture("eraser");
}

#[test]
fn the_drawings_before_and_after_are_seen_faintly() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(POINT_AT[0], POINT_AT[1]);
    bench.key(Modifiers::NONE, Key::B);
    app(&mut bench).session.auto_key = true;
    for (frame, x) in [(0, 500.0), (10, 600.0), (20, 700.0)] {
        app(&mut bench).go_to(app_time::Frame(frame));
        bench.settle();
        bench.drag([x, 250.0], [x, 350.0]);
    }
    app(&mut bench).go_to(app_time::Frame(10));
    let without = bench.picture("onion_off");
    bench.window().desk.run("paint.onion");
    let with = bench.picture("onion");
    assert_eq!(with.at(600, 300), without.at(600, 300));
    // Warm before, cold after.
    for (x, color) in [(500, 0), (700, 2)] {
        assert!(with.at(x, 300)[color] > without.at(x, 300)[color] + 30, "{x}");
        assert!(with.at(x, 300)[color] > with.at(x, 300)[2 - color] + 15, "{x}");
    }
}

#[test]
fn the_handles_are_on_picked_shapes_and_on_picked_points() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.point(POINT_AT[0], POINT_AT[1]);
    for (from, to) in [([300.0, 200.0], [400.0, 300.0]), ([600.0, 250.0], [750.0, 400.0])] {
        app(&mut bench).session.view_tool = ViewTool::Rectangle;
        bench.drag(from, to);
    }
    app(&mut bench).session.view_tool = ViewTool::Select;
    // The right side of the last one, which is picked.
    bench.drag([750.0, 325.0], [825.0, 325.0]);
    let grown = app(&mut bench).held().unwrap().scale;
    assert!((grown[0] - 200.0).abs() < 2.0 && grown[1] == 100.0, "{grown:?}");
    bench.picture("shape_handles");
    bench.key(Modifiers::NONE, Key::A);
    bench.drag([480.0, 220.0], [860.0, 330.0]);
    assert_eq!(app(&mut bench).session.points.values().map(|p| p.len()).sum::<usize>(), 2);
    assert!(app(&mut bench).has_handles());
    bench.point(700.0, 260.0);
    bench.picture("point_handles");
}

#[test]
fn the_line_around_a_picked_shape_is_one_pixel_and_gone_while_he_pulls_at_the_stroke() {
    let mut bench = Bench::open_as(None, 1.5);
    bench.window().desk.run("comp.new");
    bench.settle();
    app(&mut bench).session.view_tool = ViewTool::Rectangle;
    bench.drag([400.0, 150.0], [600.0, 300.0]);
    app(&mut bench).session.view_tool = ViewTool::Select;
    let app = app(&mut bench);
    let shape = app.picked_shapes(app.holder().unwrap())[0];
    let at = |param: &str| Address::new(Thing::Item(shape), param);
    app.set_value(&at("fill_color"), |_| Value::Color([0.0, 0.0, 0.0, 1.0])).unwrap();
    app.set_value(&at("stroke"), |_| Value::Choice("color".into())).unwrap();
    app.set_value(&at("stroke_color"), |_| Value::Color([1.0, 0.0, 0.0, 1.0])).unwrap();
    app.set_value(&at("stroke_width"), |_| Value::Number(40.0)).unwrap();
    bench.point(1500.0, 860.0);
    // Down through the bottom side, between a corner and the mark in the middle.
    let blue = |seen: &crate::bench::Seen| (430..470).filter(|y| seen.at(675, *y)[2] > 60).count();
    assert_eq!(blue(&bench.picture("thin_line")), 1);
    bench.window().desk.app.drag_value(&at("stroke_width"), |_| Value::Number(41.0)).unwrap();
    assert_eq!(blue(&bench.picture("thin_line_pulled")), 0);
    bench.window().desk.app.store.end_drag().unwrap();
    assert_eq!(blue(&bench.picture("thin_line_after")), 1);
}

#[test]
fn a_shape_alone_is_dragged_with_its_layer_and_scaled_around_the_anchor() {
    let mut bench = Bench::with(&["comp.new"]);
    app(&mut bench).session.view_tool = ViewTool::Rectangle;
    bench.drag([400.0, 200.0], [600.0, 350.0]);
    app(&mut bench).session.view_tool = ViewTool::Select;
    bench.settle();
    let layer = app(&mut bench).selected()[0].id;
    let of_layer = |b: &mut Bench, param| app(b).value_now(&Address::layer(layer, param)).unwrap().pair().unwrap();
    let was = of_layer(&mut bench, "position");
    bench.carry([500.0, 300.0], [600.0, 350.0]);
    bench.picture("shape_layer_moving");
    bench.let_go([600.0, 350.0]);
    let (anchor, now) = (of_layer(&mut bench, "anchor"), of_layer(&mut bench, "position"));
    assert!((now[0] - was[0] - 444.0).abs() < 4.0 && (now[1] - was[1] - 222.0).abs() < 4.0, "{was:?} {now:?}");
    assert_eq!(anchor, was);
    // The anchor lies in the middle, at 600, 325. With Alt it goes to the left side.
    bench.held(Modifiers::ALT);
    bench.carry([600.0, 325.0], [500.0, 325.0]);
    bench.picture("shape_layer_anchor");
    bench.let_go([500.0, 325.0]);
    bench.held(Modifiers::NONE);
    let pivot = of_layer(&mut bench, "position");
    assert!((pivot[0] - now[0] + 444.0).abs() < 4.0, "{pivot:?}");
    bench.drag([700.0, 350.0], [800.0, 350.0]);
    bench.picture("shape_layer_scaled");
    assert_eq!((of_layer(&mut bench, "scale"), of_layer(&mut bench, "position")), ([100.0; 2], pivot));
    let held = app(&mut bench).held().unwrap();
    assert!((held.scale[0] - 150.0).abs() < 2.0 && held.scale[1] == 100.0, "{:?}", held.scale);
    let corner = held.corners()[0][0];
    assert!((corner - pivot[0]).abs() < 4.0, "the side with the anchor stands still: {corner} {pivot:?}");
}
