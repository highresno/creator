//! Panels moved with the pointer. The room is 1600 x 900: the viewer at the left, Properties at the right, the timeline
//! below.

use crate::bench::Bench;
use egui::{Key, Modifiers, PointerButton, Rect, pos2};

fn places(bench: &mut Bench) -> Vec<(String, Rect)> {
    bench.window().shell.panels().into_iter().map(|(p, r)| (p.code().to_owned(), r)).collect()
}

fn place(bench: &mut Bench, panel: &str) -> Rect {
    places(bench).into_iter().find(|(p, _)| p == panel).unwrap_or_else(|| panic!("{panel} is not shown")).1
}

fn tab_width(bench: &Bench, label: &str) -> f32 {
    let painter = bench.harness.ctx.debug_painter();
    (app_ui_kit::paint::width(&painter, app_labels::text(label), app_ui_kit::tokens::Type::Label) + 64.0).min(180.0)
}

/// The empty part of a head.
fn head(rect: Rect) -> [f32; 2] {
    [rect.right() - 60.0, rect.top() + 4.0]
}

#[test]
fn the_space_between_panels_is_dragged() {
    let mut bench = Bench::open();
    let before = place(&mut bench, "properties");
    let edge = [before.left() - 2.0, before.center().y];
    bench.drag(edge, [edge[0] - 100.0, edge[1]]);
    let after = place(&mut bench, "properties");
    assert!((after.width() - before.width() - 100.0).abs() < 2.0, "{before} {after}");
    bench.window().desk.run("layout.undo");
    bench.settle();
    assert_eq!(place(&mut bench, "properties"), before);
}

#[test]
fn a_panel_is_docked_beside_another() {
    let mut bench = Bench::open();
    let (from, timeline) = (place(&mut bench, "properties"), place(&mut bench, "timeline"));
    let left = [timeline.center().x - 36.0, timeline.center().y];
    bench.carry(head(from), left);
    bench.picture("docking");
    bench.let_go(left);
    let (properties, timeline) = (place(&mut bench, "properties"), place(&mut bench, "timeline"));
    assert!(properties.right() < timeline.left() && properties.top() == timeline.top());
    assert_eq!(place(&mut bench, "viewer").width(), 1592.0);
}

#[test]
fn letting_go_with_nothing_there_changes_nothing() {
    let mut bench = Bench::open();
    let before = places(&mut bench);
    bench.drag(head(before[1].1), [300.0, 300.0]);
    assert_eq!(places(&mut bench), before);
}

#[test]
fn a_corner_pulled_in_cuts_and_pulled_out_joins() {
    let mut bench = Bench::open();
    let viewer = place(&mut bench, "viewer");
    let corner = [viewer.left() + 4.0, viewer.bottom() - 4.0];
    bench.carry(corner, [corner[0] + 400.0, corner[1] - 20.0]);
    bench.picture("cutting");
    bench.let_go([corner[0] + 400.0, corner[1] - 20.0]);
    let nodes = place(&mut bench, "nodes");
    assert!((nodes.width() - 402.0).abs() < 4.0, "{nodes}");
    let viewer = place(&mut bench, "viewer");
    let corner = [viewer.left() + 4.0, viewer.bottom() - 4.0];
    bench.drag(corner, [nodes.center().x, nodes.center().y]);
    assert_eq!(places(&mut bench).len(), 3);
}

#[test]
fn a_window_floats_moves_and_is_docked_again() {
    let mut bench = Bench::open();
    let from = place(&mut bench, "properties");
    bench.held(Modifiers::SHIFT);
    bench.drag(head(from), [700.0, 300.0]);
    bench.held(Modifiers::NONE);
    let floating = place(&mut bench, "properties");
    assert!(floating.top() > 250.0 && floating.left() < 700.0, "{floating}");
    assert_eq!(place(&mut bench, "viewer").width(), 1592.0);
    bench.drag(head(floating), [head(floating)[0] + 100.0, head(floating)[1] + 50.0]);
    assert_eq!(place(&mut bench, "properties").min, floating.min + egui::vec2(100.0, 50.0));
    bench.picture("floating");
    let from = head(place(&mut bench, "properties"));
    bench.drag(from, [1572.0, 470.0]);
    assert_eq!(place(&mut bench, "properties").right(), 1596.0);
}

#[test]
fn tab_gives_a_panel_the_whole_window() {
    let mut bench = Bench::open();
    let before = places(&mut bench);
    bench.point(800.0, 780.0);
    bench.key(Modifiers::NONE, Key::Tab);
    let all = places(&mut bench);
    assert!(all.len() == 1 && all[0].0 == "timeline" && all[0].1.height() > 850.0, "{all:?}");
    bench.key(Modifiers::NONE, Key::Tab);
    assert_eq!(places(&mut bench), before);
}

#[test]
fn escape_puts_a_dragged_edge_back() {
    let mut bench = Bench::open();
    let before = places(&mut bench);
    let edge = [before[1].1.left() - 2.0, 300.0];
    bench.carry(edge, [900.0, 300.0]);
    assert_ne!(places(&mut bench), before);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([900.0, 300.0]);
    assert_eq!(places(&mut bench), before);
}

#[test]
fn a_panel_gets_tabs_and_they_are_dragged_out_again() {
    let mut bench = Bench::open();
    let viewer = place(&mut bench, "viewer");
    let menu = pos2(700.0, viewer.top() + 14.0);
    bench.click(PointerButton::Secondary, menu);
    bench.picture("panel_menu");
    // Five panels, two ways to cut, maximize, float, make tabs, and three lines between.
    bench.press(menu.x + 40.0, menu.y + 4.0 + 9.5 * 28.0 + 3.0 * 9.0);
    let first = tab_width(&bench, "editor.viewer");
    bench.press(viewer.left() + 5.0 + first + 13.0, viewer.top() + 14.0);
    bench.press(viewer.left() + 5.0 + first + 40.0, viewer.top() + 14.0 + 14.0 + 4.0 + 14.0 + 2.0 * 28.0);
    bench.picture("tabs");
    assert_eq!(place(&mut bench, "nodes"), viewer, "Timeline, Properties, Nodes, Media are offered");
    bench.press(viewer.left() + 40.0, viewer.top() + 14.0);
    assert_eq!(place(&mut bench, "viewer"), viewer);
    let tab = [viewer.left() + 5.0 + first + 40.0, viewer.top() + 14.0];
    bench.drag(tab, [viewer.center().x - 36.0, viewer.center().y]);
    let (nodes, viewer) = (place(&mut bench, "nodes"), place(&mut bench, "viewer"));
    assert!((nodes.right() + 4.0 - viewer.left()).abs() < 1.0);
}

#[test]
fn comps_have_tabs() {
    let mut bench = Bench::with(&["comp.new"; 14]);
    bench.picture("comp_tabs");
    let open = bench.window().desk.app.open_comps();
    bench.press(110.0, 20.0);
    assert_eq!(bench.window().desk.app.session.comp, Some(open[0]));
    bench.click(PointerButton::Middle, pos2(110.0, 20.0));
    assert_eq!(bench.window().desk.app.open_comps(), open[1..]);
    bench.click(PointerButton::Secondary, pos2(110.0, 20.0));
    bench.picture("comp_tab_menu");
}
