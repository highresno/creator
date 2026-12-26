//! The Nodes panel as he sees it and works in it: hold the pictures up against `reference/pictures/nodes*.png`.

use crate::bench::Bench;
use app_commands::keys::Panel;
use app_commands::nodes::shape::Side;
use app_project::graph::{GraphInput, Socket, kind};
use app_project::{Address, Graph, ItemId, Name, Thing, Value};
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

pub fn panel(bench: &mut Bench) -> Rect {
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
pub fn on_screen(bench: &mut Bench, [x, y]: [f64; 2]) -> [f32; 2] {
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

/// How many points of the picture beside a socket, between two nodes and below the wire that is there, have the color of
/// a wire he pulls. `side` 1 = to the right of it.
fn pulled_beside(bench: &mut Bench, name: &str, [x, y]: [f32; 2], side: f32) -> usize {
    let seen = bench.picture(name);
    // Thin and in dashes, so its color is mixed with the ground; all else there is grey.
    let is_pulled = |x: f32, y: f32| {
        let [_, green, blue] = seen.at(x as u32, y as u32);
        blue > green.saturating_add(25)
    };
    let places = (5..36).flat_map(|i| (4..90).map(move |j| (x + side * i as f32, y + j as f32)));
    places.filter(|(x, y)| is_pulled(*x, *y)).count()
}

#[test]
fn a_wire_is_not_there_until_he_pulls_and_never_makes_a_ring() {
    let mut bench = bench();
    let out = (socket(&mut bench, Side::Out, "gaussian_blur", "out"), 1.0);
    let into = (socket(&mut bench, Side::In, "glow", "radius"), -1.0);
    let before = graph(&mut bench).links;
    for (i, (from, away)) in [out, into].into_iter().enumerate() {
        // Beside the middle of the socket, and a hand that is not quite still.
        for beside in [0.0, 5.0] {
            let press = [from[0] + away * beside, from[1]];
            let at = [press[0] - away * 2.0, press[1] + 1.0];
            bench.carry(press, at);
            assert_eq!(pulled_beside(&mut bench, &format!("nodes_press_{i}"), from, away), 0, "{i}, {beside}");
            bench.let_go(at);
            assert_eq!(bench.find(app_labels::text("effect.invert")), None, "no list opens");
        }
        // To the side the wire does not leave from.
        for [x, y] in [[6.0, 3.0], [12.0, 10.0], [25.0, 40.0]] {
            let at = [from[0] - away * x, from[1] + y];
            bench.carry(from, at);
            assert_eq!(pulled_beside(&mut bench, &format!("nodes_behind_{i}"), from, away), 0, "{i}, {x}");
            bench.key(Modifiers::NONE, Key::Escape);
            bench.let_go(at);
        }
        // Away from it there is a wire.
        let at = [from[0] + away * 30.0, from[1] + 60.0];
        bench.carry(from, at);
        assert!(pulled_beside(&mut bench, &format!("nodes_pulled_{i}"), from, away) > 20, "{i}");
        bench.key(Modifiers::NONE, Key::Escape);
        bench.let_go(at);
    }
    assert_eq!(graph(&mut bench).links, before);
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
    assert!(bench.window().desk.app.store.is_dragging(), "it hangs on the pointer until he clicks");
    bench.press(to[0], to[1]);
    bench.settle();
    assert!(!bench.window().desk.app.store.is_dragging());
    assert!(has(&mut bench, "gaussian_blur", "invert.in"), "{:?}", wires(&mut bench));
}

#[test]
fn a_wire_let_go_shows_each_node_once_and_finds_its_other_sockets_by_name() {
    let mut bench = bench();
    let from = socket(&mut bench, Side::Out, "gaussian_blur", "out");
    let to = [from[0] + 20.0, from[1] + 40.0];
    bench.carry(from, to);
    bench.let_go(to);
    bench.settle();
    let filter = bench.find(app_labels::text("category.filter")).unwrap();
    bench.point(filter.x, filter.y);
    bench.settle();
    let _ = bench.picture("nodes_offers_once");
    assert!(sees(&bench, "effect.pixelate"));
    assert!(!sees(&bench, "param.blades"), "its other sockets are not in the way");
    // The node is also found by this word alone, but that is not all of it.
    let (node, socket) = (app_labels::text("effect.transform"), app_labels::text("param.opacity"));
    bench.write(&format!("{node} {socket}"));
    bench.settle();
    let _ = bench.picture("nodes_offers_socket");
    for key in [Key::ArrowDown, Key::Enter] {
        bench.key(Modifiers::NONE, key);
        bench.settle();
    }
    bench.press(to[0], to[1]);
    bench.settle();
    assert!(has(&mut bench, "gaussian_blur", "transform.opacity"), "{:?}", wires(&mut bench));
}

/// The list of what can be added, opened with its key where nothing lies.
fn add_node(bench: &mut Bench) -> egui::Pos2 {
    let room = panel(bench);
    let at = pos2(room.left() + 60.0, room.bottom() - 30.0);
    bench.point(at.x, at.y);
    bench.settle();
    bench.key(Modifiers::SHIFT, Key::A);
    bench.settle();
    at
}

fn sees(bench: &Bench, label: &str) -> bool {
    bench.find(app_labels::text(label)).is_some()
}

#[test]
fn what_can_be_added_is_sorted_into_categories_he_can_look_through() {
    let mut bench = bench();
    let at = add_node(&mut bench);
    for category in ["input", "color", "filter", "key", "transform", "generate", "math", "utility", "group", "layout"] {
        assert!(sees(&bench, &format!("category.{category}")), "{category}");
    }
    assert!(!sees(&bench, "effect.invert"));
    let color = bench.find(app_labels::text("category.color")).unwrap();
    bench.point(color.x, color.y);
    bench.settle();
    let _ = bench.picture("nodes_add");
    bench.choose("effect.invert");
    bench.settle();
    assert!(!sees(&bench, "category.key"), "it closes");
    assert!(bench.window().desk.app.store.is_dragging(), "it hangs on the pointer until he clicks");
    bench.press(at.x, at.y);
    bench.settle();
    let _ = node(&mut bench, "invert");
}

#[test]
fn the_arrow_keys_go_into_a_category_and_out_again() {
    let mut bench = bench();
    let at = add_node(&mut bench);
    let keys = |bench: &mut Bench, keys: &[Key]| {
        for key in keys {
            bench.key(Modifiers::NONE, *key);
            bench.settle();
        }
    };
    // Into the first, out, two down past Colour to Filter, and there the second.
    keys(&mut bench, &[Key::ArrowDown, Key::ArrowRight, Key::ArrowDown, Key::ArrowLeft]);
    keys(&mut bench, &[Key::ArrowDown, Key::ArrowDown, Key::ArrowRight, Key::ArrowDown]);
    let _ = bench.picture("nodes_add_keys");
    keys(&mut bench, &[Key::Enter]);
    bench.press(at.x, at.y);
    bench.settle();
    let _ = node(&mut bench, "directional_blur");
}

#[test]
fn the_keys_go_on_from_the_row_the_pointer_was_on() {
    let mut bench = bench();
    let at = add_node(&mut bench);
    // A space alone is no search.
    bench.write(" ");
    for category in ["category.filter", "effect.sharpen"] {
        let row = bench.find(app_labels::text(category)).unwrap();
        bench.point(row.x, row.y);
        bench.settle();
    }
    // Out to Filter, down to Keying, and in to the first one there.
    for key in [Key::ArrowLeft, Key::ArrowDown, Key::ArrowRight, Key::Enter] {
        bench.key(Modifiers::NONE, key);
        bench.settle();
    }
    bench.press(at.x, at.y);
    bench.settle();
    let _ = node(&mut bench, "chroma_key");
}

#[test]
fn he_can_also_type_and_the_field_stays_where_it_is() {
    let mut bench = bench();
    let _ = add_node(&mut bench);
    let hint = bench.find(app_labels::text("nodes.add")).unwrap();
    bench.write("sharp");
    bench.settle();
    let _ = bench.picture("nodes_add_typed");
    // The middle of other letters is a little higher or lower.
    assert!((bench.find("sharp").unwrap().y - hint.y).abs() < 4.0);
    assert!(sees(&bench, "effect.sharpen") && sees(&bench, "category.filter") && !sees(&bench, "category.key"));
    for _ in 0..5 {
        bench.key(Modifiers::NONE, Key::Backspace);
    }
    bench.settle();
    assert!(sees(&bench, "category.key") && !sees(&bench, "effect.sharpen"), "all is closed again");
}

#[test]
fn a_node_on_the_pointer_goes_back_when_he_picks_another_layer_or_closes_the_panel() {
    let mut bench = bench();
    let (room, nodes) = (panel(&mut bench), graph(&mut bench).nodes().len());
    for leave in ["layer", "panel"] {
        bench.point(room.left() + 60.0, room.bottom() - 30.0);
        bench.settle();
        bench.window().desk.run("nodes.add_invert");
        bench.settle();
        assert!(bench.window().desk.app.store.is_dragging());
        let layer = bench.window().desk.app.session.active;
        if leave == "layer" {
            bench.window().desk.app.pick([]);
            bench.window().desk.app.session.nodes.last = None;
        } else {
            bench.press(65.0, room.top() + 14.0);
        }
        bench.settle();
        assert!(!bench.window().desk.app.store.is_dragging(), "{leave}");
        bench.window().desk.app.pick(layer);
        bench.settle();
        assert_eq!(graph(&mut bench).nodes().len(), nodes, "{leave}");
    }
}

#[test]
fn a_frame_has_a_menu_and_is_fitted_to_what_lies_in_it() {
    let mut bench = bench();
    pick(&mut bench, "glow");
    bench.window().desk.run("nodes.add_frame");
    let frame = node(&mut bench, kind::FRAME);
    let before = bench.window().desk.app.board().unwrap().size(frame);
    bench.window().desk.app.drag_frame_size(frame, [before[0] + 32.0, before[1] + 60.0]).unwrap();
    bench.window().desk.app.store.end_drag().unwrap();
    bench.settle();
    let [x, y] = place(&mut bench, kind::FRAME);
    let title = on_screen(&mut bench, [x + 60.0, y + 10.0]);
    bench.press_right(title[0], title[1]);
    let _ = bench.picture("nodes_frame_menu");
    bench.window().desk.app.fit_frame(frame).unwrap();
    assert_eq!(bench.window().desk.app.board().unwrap().size(frame), before);
}

#[test]
fn search_over_a_graph_gives_nodes() {
    let mut bench = bench();
    let room = panel(&mut bench);
    bench.point(room.left() + 60.0, room.bottom() - 30.0);
    bench.settle();
    bench.window().desk.run("app.search");
    bench.settle();
    bench.write(app_labels::text("command.nodes.add_sharpen"));
    bench.settle();
    let _ = bench.picture("nodes_search");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    bench.press(room.left() + 60.0, room.bottom() - 30.0);
    bench.settle();
    let _ = node(&mut bench, "sharpen");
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
    bench.until("the node shows its picture and its time", |bench| {
        let seen = bench.window().desk.thumbs.node(&spot);
        seen.is_some_and(|seen| seen.picture.is_some() && seen.milliseconds.is_some())
    });
}

fn inputs(bench: &mut Bench) -> Vec<String> {
    graph(bench).inputs.iter().map(|i| app_labels::name(&i.name, None)).collect()
}

/// The middle of a row in the list of inputs.
fn row(bench: &mut Bench, n: usize) -> [f32; 2] {
    let room = panel(bench);
    [room.right() - 140.0, room.top() + 28.0 + 28.0 + 32.0 + 12.0 + 24.0 * n as f32]
}

#[test]
fn inputs_are_made_ordered_renamed_and_dragged_out_as_nodes_from_the_list() {
    let mut bench = bench();
    let room = panel(&mut bench);
    bench.press_right(room.right() - 60.0, room.bottom() - 30.0);
    let _ = bench.picture("nodes_list_menu");
    for new in [GraphInput::value(Name::Word("port.value".into()), Value::Number(0.5)), {
        GraphInput::value(Name::Word("node.color".into()), Value::Color([1.0, 0.5, 0.0, 1.0]))
    }] {
        bench.window().desk.app.add_input(new).unwrap();
    }
    bench.key(Modifiers::NONE, Key::Escape);
    bench.settle();
    let first = inputs(&mut bench);
    let (a, b) = (row(&mut bench, 0), row(&mut bench, 1));
    bench.carry(a, [b[0], b[1] + 8.0]);
    let _ = bench.picture("nodes_list");
    bench.let_go([b[0], b[1] + 8.0]);
    bench.settle();
    assert_eq!(inputs(&mut bench), [first[1].clone(), first[0].clone()]);
    bench.press_twice(a[0] - 40.0, a[1]);
    bench.write("Mine");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    assert_eq!(inputs(&mut bench)[0], "Mine");
    let nodes = graph(&mut bench).nodes().len();
    let out = [room.left() + 120.0, room.bottom() - 60.0];
    bench.carry(b, out);
    bench.let_go(out);
    bench.settle();
    assert_eq!(graph(&mut bench).nodes().len(), nodes + 1);
    assert_eq!(inputs(&mut bench).len(), 2, "the list stays as it is");
    bench.press_right(b[0], b[1]);
    let _ = bench.picture("nodes_input_menu");
}

#[test]
fn the_list_of_graphs_finds_makes_and_deletes_them() {
    let mut bench = bench();
    bench.window().desk.run("nodes.new_graph");
    bench.settle();
    let many = |bench: &mut Bench| bench.window().desk.app.store.project().graphs().count();
    assert_eq!(many(&mut bench), 2);
    let room = panel(&mut bench);
    let at = [room.center().x - 20.0, room.top() + 42.0];
    bench.press(at[0], at[1]);
    let _ = bench.picture("nodes_graphs");
    let shown = graph(&mut bench).id;
    bench.write("1");
    bench.settle();
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    assert_ne!(graph(&mut bench).id, shown);
}

#[test]
fn a_frame_is_dragged_with_what_is_in_it_and_made_larger_at_its_corner() {
    let mut bench = bench();
    pick(&mut bench, "gaussian_blur");
    bench.window().desk.run("nodes.add_frame");
    bench.window().desk.run("nodes.frame_all");
    bench.settle();
    let (frame, inside) = (place(&mut bench, kind::FRAME), place(&mut bench, "gaussian_blur"));
    let id = node(&mut bench, kind::FRAME);
    let size = bench.window().desk.app.board().unwrap().size(id);
    let at = on_screen(&mut bench, [frame[0] + size[0] - 40.0, frame[1] + 10.0]);
    bench.drag(at, [at[0], at[1] + 30.0]);
    bench.settle();
    let (now, moved) = (place(&mut bench, kind::FRAME), place(&mut bench, "gaussian_blur"));
    assert_eq!(picked(&mut bench), [kind::FRAME], "what lies in it only came along");
    assert!(now[1] > frame[1]);
    assert_eq!(now[1] - frame[1], moved[1] - inside[1]);
    let corner = on_screen(&mut bench, [now[0] + size[0] - 3.0, now[1] + size[1] - 3.0]);
    bench.drag(corner, [corner[0] + 60.0, corner[1]]);
    assert!(bench.window().desk.app.board().unwrap().size(id)[0] > size[0]);
}

#[test]
fn the_wheel_zooms_and_a_node_is_made_wider_at_its_edge() {
    let mut bench = bench();
    let id = node(&mut bench, "glow");
    let (at, wide) = (place(&mut bench, "glow"), bench.window().desk.app.board().unwrap().width(id));
    let edge = on_screen(&mut bench, [at[0] + wide, at[1] + 60.0]);
    bench.drag(edge, [edge[0] + 40.0, edge[1]]);
    assert!(bench.window().desk.app.board().unwrap().width(id) > wide);
    bench.point(edge[0], edge[1]);
    for _ in 0..8 {
        bench.wheel(1.0, Modifiers::NONE);
    }
    bench.settle();
    let _ = bench.picture("nodes_close");
}

#[test]
fn a_section_of_the_inputs_opens_and_closes_in_properties_and_its_switch_greys_it() {
    let mut bench = bench();
    let input = |word: &str, value| GraphInput::value(Name::Word(word.into()), value);
    for new in [input("port.value", Value::Number(0.5)), input("node.color", Value::Color([1.0, 0.5, 0.0, 1.0]))] {
        bench.window().desk.app.add_input(new).unwrap();
    }
    let key = graph(&mut bench).inputs[1].key.clone();
    let app = &mut bench.window().desk.app;
    app.add_section(Some(&key)).unwrap();
    let section = app.open_graph().unwrap().sections[0].key.clone();
    app.switch_section(&section).unwrap();
    bench.settle();
    let color = bench.picture("nodes_section_open").at(1565, 280);
    bench.press(1563.0, 246.0);
    bench.point(10.0, 10.0);
    bench.settle();
    assert_ne!(bench.picture("nodes_section_off").at(1565, 280), color, "what is in it is grey");
    bench.press(1500.0, 246.0);
    bench.settle();
    assert_eq!(bench.window().desk.app.session.turned_sections.len(), 1);
    let _ = bench.picture("nodes_section_closed");
    assert!(!graph(&mut bench).sections[0].closed, "the graph itself is as it was");
}

#[test]
fn every_kind_of_node_is_added_and_seen_and_many_at_once_stay_quick() {
    let mut bench = bench();
    let commands: Vec<String> = bench.window().desk.commands.iter().map(|c| c.id.to_owned()).collect();
    let parts = |kind: &str| match kind {
        "inputs" => vec![kind::IN.to_owned()],
        "layer_input" | "section" => Vec::new(),
        "repeat" => vec![kind::REPEAT_IN.to_owned(), kind::REPEAT_OUT.to_owned()],
        kind => vec![kind.to_owned()],
    };
    let for_films = |command: &str| kind::is_for_files(command.trim_start_matches("nodes.add_"));
    for command in commands.iter().filter(|c| c.starts_with("nodes.add_") && !for_films(c)) {
        let kind = command.trim_start_matches("nodes.add_").to_owned();
        pick(&mut bench, "glow");
        let before = graph(&mut bench);
        bench.window().desk.run(command);
        let after = graph(&mut bench);
        for kind in parts(&kind) {
            let many = |g: &Graph| g.nodes().iter().filter(|n| n.kind.as_str() == kind).count();
            assert!(many(&after) > many(&before) || kind == "frame", "{command}");
        }
    }
    let room = panel(&mut bench);
    bench.point(room.center().x, room.bottom() - 10.0);
    bench.settle();
    for command in ["area.maximize", "nodes.arrange", "nodes.frame_all"] {
        bench.window().desk.run(command);
        bench.settle();
    }
    let kinds: std::collections::BTreeSet<_> = graph(&mut bench).nodes().iter().map(|n| n.kind.clone()).collect();
    assert!(kinds.len() >= 56, "{}", kinds.len());
    let _ = bench.picture("nodes_every_kind");
    // Each time six pictures of the window with a wait in between. The quickest, for others may keep the machine busy.
    let times = (0..10).map(|_| {
        let start = std::time::Instant::now();
        bench.settle();
        start.elapsed().as_secs_f64() / 6.0 - 0.015
    });
    let each = times.fold(f64::MAX, f64::min);
    assert!(each < 0.05, "{each} s for a picture of the window");
    // Too far away to read anything there is next to nothing to draw, but he can still pick a node.
    let shapes = |bench: &mut Bench| {
        bench.settle();
        bench.harness.output().shapes.len()
    };
    let (far, nodes) = (shapes(&mut bench), graph(&mut bench).nodes().len());
    let _ = bench.picture("nodes_far_away");
    assert!(far < nodes * 4, "{far} shapes for {nodes} nodes");
    let at = head(&mut bench, "glow");
    bench.press(at[0], at[1]);
    assert_eq!(picked(&mut bench).len(), 1);
}

#[test]
fn the_graph_stays_when_he_lets_go_of_the_layer() {
    let mut bench = bench();
    let shown = graph(&mut bench).id;
    bench.window().desk.app.pick_one(None, false);
    bench.settle();
    assert_eq!(graph(&mut bench).id, shown);
}

#[test]
fn x_over_the_list_of_inputs_is_for_the_input_and_not_for_the_picked_node() {
    let mut bench = bench();
    bench.window().desk.app.add_input(GraphInput::value(Name::Word("port.value".into()), Value::Number(0.5))).unwrap();
    pick(&mut bench, "gaussian_blur");
    bench.settle();
    let nodes = graph(&mut bench).nodes().len();
    let first = row(&mut bench, 0);
    bench.point(first[0], first[1]);
    bench.settle();
    bench.key(Modifiers::NONE, Key::X);
    assert_eq!((graph(&mut bench).nodes().len(), inputs(&mut bench).len()), (nodes, 0));
}
