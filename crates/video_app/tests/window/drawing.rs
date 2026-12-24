//! Drawing in the viewer, with the pointer.

use crate::bench::Bench;
use app_commands::{App, ViewTool};
use app_project::{Family, LayerKind};
use egui::{Key, Modifiers};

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
