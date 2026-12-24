//! The Nodes panel as he sees it and works in it: hold the pictures up against `reference/pictures/nodes*.png`.

use crate::bench::Bench;
use app_commands::keys::Panel;
use app_commands::nodes::shape::Side;
use app_project::graph::{Socket, kind};
use app_project::{Address, Graph, ItemId, Thing, Value};
use egui::{Key, Modifiers, PointerButton, Rect, pos2};

/// A solid with a graph on it: a blur and a glow in the chain, the panel under the viewer.
fn bench() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid", "effect.effect_nodes", "nodes.open_panel"]);
    bench.settle();
    pick(&mut bench, kind::IN);
    for command in ["nodes.add_gaussian_blur", "nodes.add_glow", "nodes.arrange", "nodes.frame_all"] {
        bench.window().desk.run(command);
        bench.settle();
    }
    bench
}

fn graph(bench: &mut Bench) -> Graph {
    bench.window().desk.app.open_graph().map(|g| Graph::clone(g)).unwrap()
}

fn node(bench: &mut Bench, kind: &str) -> ItemId {
    graph(bench).nodes().iter().find(|n| n.kind.as_str() == kind).map(|n| n.id).unwrap()
}

fn pick(bench: &mut Bench, kind: &str) {
    let node = node(bench, kind);
    bench.window().desk.app.pick_nodes([node]);
}

fn panel(bench: &mut Bench) -> Rect {
    let panels = bench.window().shell.panels();
    panels.into_iter().find(|(p, _)| *p == Panel::Nodes).map(|(_, r)| r).unwrap()
}

#[test]
fn a_graph_is_shown_whole_with_its_nodes_wires_and_inputs() {
    let mut bench = bench();
    let room = panel(&mut bench);
    assert!(room.width() > 300.0, "{room:?}");
    let _ = bench.picture("nodes");
    bench.window().desk.run("nodes.frame_selected");
    bench.point(700.0, 780.0);
    bench.settle();
    let _ = bench.picture("nodes_near");
}

/// Where a place on the canvas is on the screen.
fn on_screen(bench: &mut Bench, [x, y]: [f64; 2]) -> [f32; 2] {
    let room = panel(bench);
    let probe = |bench: &mut Bench, x: f32, y: f32| {
        bench.point(x, y);
        bench.settle();
        bench.window().desk.app.session.nodes.pointer.unwrap()
    };
    let (a, b) = ([room.left() + 20.0, room.bottom() - 20.0], [room.left() + 120.0, room.bottom() - 20.0]);
    let (from, to) = (probe(bench, a[0], a[1]), probe(bench, b[0], b[1]));
    let zoom = 100.0 / (to[0] - from[0]);
    [a[0] + ((x - from[0]) * zoom) as f32, a[1] + ((y - from[1]) * zoom) as f32]
}

fn place(bench: &mut Bench, kind: &str) -> [f64; 2] {
    let id = node(bench, kind);
    graph(bench).place(id)
}

/// The middle of the header of a node.
fn head(bench: &mut Bench, kind: &str) -> [f32; 2] {
    let id = node(bench, kind);
    let width = bench.window().desk.app.board().unwrap().width(id);
    let [x, y] = place(bench, kind);
    on_screen(bench, [x + width * 0.75, y + 12.0])
}

fn socket(bench: &mut Bench, side: Side, kind: &str, key: &str) -> [f32; 2] {
    let socket = Socket::new(node(bench, kind), key);
    let at = bench.window().desk.app.board().unwrap().socket_at(side, &socket);
    on_screen(bench, at)
}

fn wires(bench: &mut Bench) -> Vec<(String, String)> {
    let graph = graph(bench);
    let kind = |id: ItemId| graph.node(id).unwrap().kind.as_str().to_owned();
    graph.links.iter().map(|l| (kind(l.from.node), format!("{}.{}", kind(l.to.node), l.to.key.as_str()))).collect()
}

fn has(bench: &mut Bench, from: &str, to: &str) -> bool {
    wires(bench).contains(&(from.to_owned(), to.to_owned()))
}

fn picked(bench: &mut Bench) -> Vec<String> {
    bench.window().desk.app.picked_nodes().iter().map(|n| n.kind.as_str().to_owned()).collect()
}

fn undo(bench: &mut Bench) {
    bench.key(Modifiers::COMMAND, Key::Z);
    bench.settle();
}

#[test]
fn a_node_is_picked_by_a_press_and_moved_by_a_drag_as_one_step() {
    let mut bench = bench();
    let (at, was) = (head(&mut bench, "gaussian_blur"), place(&mut bench, "gaussian_blur"));
    bench.press(at[0], at[1]);
    assert_eq!(picked(&mut bench), ["gaussian_blur"]);
    bench.carry(at, [at[0], at[1] + 60.0]);
    let _ = bench.picture("nodes_moving");
    bench.let_go([at[0], at[1] + 60.0]);
    bench.settle();
    assert!(place(&mut bench, "gaussian_blur")[1] > was[1] + 40.0);
    undo(&mut bench);
    assert_eq!(place(&mut bench, "gaussian_blur"), was);
    // Esc puts it back.
    bench.carry(at, [at[0], at[1] + 60.0]);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([at[0], at[1] + 60.0]);
    bench.settle();
    assert_eq!(place(&mut bench, "gaussian_blur"), was);
}

#[test]
fn a_box_picks_every_node_it_touches() {
    let mut bench = bench();
    let (a, b) = (head(&mut bench, "gaussian_blur"), head(&mut bench, "glow"));
    let (from, to) = ([a[0] - 100.0, a[1] - 25.0], [b[0], b[1]]);
    bench.carry(from, to);
    let _ = bench.picture("nodes_box");
    bench.let_go(to);
    bench.settle();
    assert_eq!(picked(&mut bench), ["gaussian_blur", "glow"]);
}

#[test]
fn a_wire_is_pulled_from_socket_to_socket_and_out_again() {
    let mut bench = bench();
    let from = socket(&mut bench, Side::Out, kind::IN, "out");
    let to = socket(&mut bench, Side::In, "glow", "in");
    bench.carry(from, to);
    let _ = bench.picture("nodes_wire");
    bench.let_go(to);
    bench.settle();
    assert!(has(&mut bench, kind::IN, "glow.in"), "{:?}", wires(&mut bench));
    // Taken by its end and let go over nothing.
    let nothing = [to[0], to[1] + 170.0];
    let nothing = [nothing[0] - 35.0, nothing[1]];
    bench.carry(to, nothing);
    bench.let_go(nothing);
    bench.settle();
    assert!(!has(&mut bench, kind::IN, "glow.in"), "{:?}", wires(&mut bench));
}

#[test]
fn a_wire_let_go_over_nothing_offers_what_fits_on_it() {
    let mut bench = bench();
    let from = socket(&mut bench, Side::Out, "gaussian_blur", "out");
    let to = [from[0] + 20.0, from[1] + 40.0];
    bench.carry(from, to);
    bench.let_go(to);
    bench.settle();
    let _ = bench.picture("nodes_offers");
    bench.write(app_labels::text("effect.invert"));
    bench.settle();
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    assert!(has(&mut bench, "gaussian_blur", "invert.in"), "{:?}", wires(&mut bench));
}

#[test]
fn the_right_button_cuts_wires_with_ctrl_and_puts_dots_on_them_with_shift() {
    let mut bench = bench();
    let a = socket(&mut bench, Side::Out, "gaussian_blur", "out");
    let (from, to) = (pos2(a[0] + 20.0, a[1] - 20.0), pos2(a[0] + 20.0, a[1] + 20.0));
    let before = wires(&mut bench).len();
    for (modifiers, more) in [(Modifiers::SHIFT, true), (Modifiers::COMMAND, false)] {
        bench.held(modifiers);
        bench.button(PointerButton::Secondary, from, true);
        bench.point(to.x, to.y);
        bench.settle();
        if !more {
            let _ = bench.picture("nodes_knife");
        }
        bench.button(PointerButton::Secondary, to, false);
        bench.held(Modifiers::NONE);
        bench.settle();
        let now = wires(&mut bench).len();
        assert_eq!(now > before, more, "{:?}", wires(&mut bench));
        undo(&mut bench);
        assert_eq!(wires(&mut bench).len(), before);
    }
}

#[test]
fn a_new_node_follows_the_pointer_and_goes_on_the_wire_he_clicks_on() {
    let mut bench = bench();
    let from = socket(&mut bench, Side::Out, "gaussian_blur", "out");
    bench.point(from[0], from[1] + 100.0);
    bench.settle();
    bench.window().desk.run("nodes.add_sharpen");
    bench.settle();
    bench.point(from[0] + 10.0, from[1] + 2.0);
    bench.settle();
    let _ = bench.picture("nodes_placing");
    bench.press(from[0] + 10.0, from[1] + 2.0);
    assert!(has(&mut bench, "gaussian_blur", "sharpen.in"), "{:?}", wires(&mut bench));
    assert!(has(&mut bench, "sharpen", "glow.in"), "{:?}", wires(&mut bench));
}

#[test]
fn a_group_is_opened_by_two_presses_and_left_by_two_beside_it() {
    let mut bench = bench();
    pick(&mut bench, "glow");
    bench.window().desk.run("nodes.group");
    bench.settle();
    let outer = graph(&mut bench).id;
    bench.window().desk.run("nodes.frame_all");
    bench.settle();
    let _ = bench.picture("nodes_group");
    let id = node(&mut bench, kind::GROUP);
    let [x, y] = graph(&mut bench).place(id);
    let at = on_screen(&mut bench, [x + 12.0, y + 12.0]);
    bench.press_twice(at[0], at[1]);
    assert_ne!(graph(&mut bench).id, outer);
    bench.settle();
    let _ = bench.picture("nodes_inside");
    let room = panel(&mut bench);
    bench.press_twice(room.left() + 40.0, room.bottom() - 20.0);
    assert_eq!(graph(&mut bench).id, outer);
}

#[test]
fn a_value_on_a_node_is_dragged_like_any_other_and_can_become_an_input() {
    let mut bench = bench();
    let from = socket(&mut bench, Side::In, "glow", "radius");
    bench.press_right(from[0] + 12.0, from[1]);
    let _ = bench.picture("nodes_value_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    let glow = node(&mut bench, "glow");
    let field = [from[0] + 75.0, from[1]];
    bench.drag(field, [field[0] + 40.0, field[1]]);
    let radius = bench.window().desk.app.value_now(&Address::new(Thing::Item(glow), "radius"));
    assert_ne!(radius, Some(Value::Number(80.0)));
}

/// A graph with most of what there can be on one, in a panel as large as the window.
#[test]
fn a_large_graph_with_frames_repeats_and_inputs() {
    let mut bench = bench();
    let room = panel(&mut bench);
    bench.point(room.center().x, room.bottom() - 10.0);
    bench.settle();
    bench.window().desk.run("area.maximize");
    bench.settle();
    bench.point(10.0, 10.0);
    bench.settle();
    pick(&mut bench, "glow");
    for command in ["nodes.add_repeat", "nodes.add_math", "nodes.add_curves", "nodes.add_layer_input"] {
        bench.window().desk.run(command);
        bench.settle();
    }
    bench.window().desk.run("nodes.add_section");
    pick(&mut bench, "gaussian_blur");
    for command in ["nodes.mute", "nodes.picture", "nodes.time"] {
        bench.window().desk.run(command);
    }
    let desk = &mut bench.window().desk;
    desk.app.color_nodes(Some(app_ui_kit::tokens::LABELS[2].0)).unwrap();
    bench.window().desk.run("nodes.add_frame");
    bench.window().desk.run("nodes.frame_all");
    bench.settle();
    let _ = bench.picture("nodes_large");
    let spot = {
        let blur = node(&mut bench, "gaussian_blur");
        bench.window().desk.app.shown_graph().unwrap().spot(blur)
    };
    let seen = bench.window().desk.thumbs.node(&spot).unwrap();
    assert!(seen.picture.is_some() && seen.milliseconds.is_some());
}
