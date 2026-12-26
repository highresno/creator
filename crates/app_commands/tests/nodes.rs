//! What the commands for nodes do, seen from the outside.

#![cfg(test)]

use app_commands::nodes::{Line, Offer, OfferFrom, OfferOf, Pulled, What, may_join, shape};
use app_commands::{App, Registry};
use app_project::graph::{GraphInput, kind};
use app_project::schema::Tie;
use app_project::{Address, EditError, Family, GraphId, ItemId, Name, Socket, Thing, Value};
use std::collections::BTreeSet;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

/// A solid with a Nodes effect.
fn start() -> App {
    let mut app = App::default();
    ["comp.new", "layer.new_solid", "effect.effect_nodes"].iter().for_each(|id| run(&mut app, id));
    app
}

fn node(app: &App, kind: &str) -> ItemId {
    app.open_graph().unwrap().nodes().iter().find(|n| n.kind.as_str() == kind).unwrap().id
}

/// From node to node, as kinds.
fn wires(app: &App) -> BTreeSet<(String, String)> {
    let graph = app.open_graph().unwrap();
    let kind = |id| graph.node(id).unwrap().kind.as_str().to_owned();
    graph.links.iter().map(|l| (kind(l.from.node), kind(l.to.node))).collect()
}

fn chain(kinds: &[&str]) -> BTreeSet<(String, String)> {
    kinds.windows(2).map(|p| (p[0].to_owned(), p[1].to_owned())).collect()
}

fn users(app: &App, graph: GraphId) -> usize {
    app.store.project().users(graph).len()
}

#[test]
fn a_new_effect_has_a_graph_that_lets_the_picture_through() {
    let app = start();
    assert_eq!(wires(&app), chain(&[kind::IN, kind::OUT]));
}

#[test]
fn a_new_node_goes_after_the_picked_one_and_stays_in_the_chain() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    run(&mut app, "nodes.add_sharpen");
    assert_eq!(wires(&app), chain(&[kind::IN, "gaussian_blur", "sharpen", kind::OUT]));
    let graph = app.open_graph().unwrap();
    let xs = [kind::IN, "gaussian_blur", "sharpen", kind::OUT].map(|k| graph.place(node(&app, k))[0]);
    assert!(xs.is_sorted(), "{xs:?}");
    run(&mut app, "nodes.delete");
    assert_eq!(wires(&app), chain(&[kind::IN, "gaussian_blur", kind::OUT]), "the chain is joined");
}

#[test]
fn copies_lie_beside_and_keep_the_wires_between_them() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    run(&mut app, "nodes.add_sharpen");
    let picked = [node(&app, "gaussian_blur"), node(&app, "sharpen")];
    app.pick_nodes(picked);
    run(&mut app, "nodes.duplicate");
    let new: Vec<_> = app.picked_nodes().iter().map(|n| n.id).collect();
    assert!(new.len() == 2 && new.iter().all(|n| !picked.contains(n)));
    let graph = app.open_graph().unwrap();
    assert!(graph.links.iter().any(|l| l.from.node == new[0] && l.to.node == new[1]));
    assert!(graph.links.iter().all(|l| new.contains(&l.from.node) == new.contains(&l.to.node)));
    assert_ne!(graph.place(new[0]), graph.place(picked[0]));
}

#[test]
fn a_new_graph_goes_to_every_picked_layer_and_a_copy_too() {
    let mut app = App::default();
    ["comp.new", "layer.new_solid", "layer.new_solid", "layer.select_all"].iter().for_each(|id| run(&mut app, id));
    run(&mut app, "nodes.new_graph");
    let first = app.shown_graph().unwrap().graph;
    assert_eq!(users(&app, first), 2);
    run(&mut app, "nodes.duplicate_graph");
    let copy = app.shown_graph().unwrap().graph;
    assert_eq!((users(&app, first), users(&app, copy)), (0, 2));
}

#[test]
fn in_and_out_of_a_group() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    let outside = app.shown_graph().unwrap().graph;
    run(&mut app, "nodes.group");
    assert_eq!(wires(&app), chain(&[kind::IN, kind::GROUP, kind::OUT]));
    run(&mut app, "nodes.enter");
    let inside = app.shown_graph().unwrap();
    assert!(inside.is_inside() && inside.graph != outside);
    assert_eq!(wires(&app), chain(&[kind::IN, "gaussian_blur", kind::OUT]));
    app.pick_nodes([]);
    run(&mut app, "nodes.enter");
    assert_eq!(app.shown_graph().unwrap().graph, outside);
    run(&mut app, "nodes.ungroup");
    assert_eq!(wires(&app), chain(&[kind::IN, "gaussian_blur", kind::OUT]));
}

#[test]
fn undo_opens_the_graph_it_happened_in() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    run(&mut app, "nodes.group");
    run(&mut app, "nodes.enter");
    let inside = app.shown_graph().unwrap().graph;
    app.pick_nodes([node(&app, "gaussian_blur")]);
    run(&mut app, "nodes.fold");
    app.leave_group(0);
    app.pick([]);
    run(&mut app, "edit.undo");
    assert_eq!(app.shown_graph().map(|s| s.graph), Some(inside));
}

#[test]
fn a_group_from_the_library_comes_into_another_project() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    run(&mut app, "nodes.group");
    app.enter_panel(Some(app_commands::keys::Panel::Nodes));
    let kept = app.to_save().unwrap();
    app.save_assets(&kept, &Default::default()).unwrap();
    let mut other = start();
    other.library = app.library.clone();
    let (number, _) = app.library.iter().next().unwrap();
    let kept = other.library.get(number).unwrap().clone();
    let link = kept.link(number, false);
    let app_project::Thing::Graph(graph) = kept.thing else { panic!("{:?}", kept.thing) };
    other.add_to_graph(What::Brought { project: kept.project.clone(), graph, link }, None).unwrap();
    let inner = other.store.project().graph_of(other.picked_nodes()[0]).unwrap();
    let inner = other.store.project().graph(inner).unwrap();
    assert!(inner.nodes().iter().any(|n| n.kind.as_str() == "gaussian_blur"));
    other.store.undo().unwrap();
    assert_eq!(other.store.project().graphs().count(), 1);
}

#[test]
fn a_node_on_the_pointer_goes_into_the_wire_under_it() {
    let mut app = start();
    let board = app.board().unwrap();
    let wire = board.wires().into_iter().next().unwrap();
    let (a, b) = (wire.line[0], *wire.line.last().unwrap());
    let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    app.session.nodes.pointer = Some(middle);
    run(&mut app, "nodes.add_gaussian_blur");
    let placing = app.session.nodes.placing.take().unwrap();
    app.begin_placing(placing).unwrap();
    let hand = app_commands::nodes::Hand { at: middle, zoom: 1.0, inserts: true, rewires: false };
    let hanging = app.hang(hand).unwrap();
    assert!(hanging.on.is_some());
    app.put_down(hand).unwrap();
    assert_eq!(wires(&app), chain(&[kind::IN, "gaussian_blur", kind::OUT]));
    app.store.undo().unwrap();
    assert_eq!(wires(&app), chain(&[kind::IN, kind::OUT]), "one step");
}

#[test]
fn the_same_value_goes_to_all_picked_nodes_of_that_kind() {
    let mut app = start();
    run(&mut app, "nodes.add_sharpen");
    app.pick_nodes([]);
    run(&mut app, "nodes.add_sharpen");
    let nodes: Vec<_> = app.open_graph().unwrap().nodes().iter().filter(|n| n.kind.as_str() == "sharpen").collect();
    let nodes: Vec<_> = nodes.into_iter().map(|n| n.id).collect();
    app.pick_nodes(nodes.clone());
    let at = app_project::Address::new(app_project::Thing::Item(nodes[0]), "amount");
    assert_eq!(app.same_value(&at).len(), 2);
}

#[test]
fn a_node_shown_in_the_viewer_goes_through_its_outputs_and_off() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_separate_color");
    let node = app.picked_nodes()[0].id;
    let outs = app.board().unwrap().wiring.ports_out(node).len();
    for _ in 0..outs {
        run(&mut app, "nodes.show");
        assert!(app.looked_at().is_some_and(|(_, spot, _)| spot.node == node));
    }
    run(&mut app, "nodes.show");
    assert_eq!(app.looked_at(), None);
}

fn socket(app: &App, kind: &str, key: &str) -> Socket {
    Socket::new(node(app, kind), key)
}

#[test]
fn a_wire_from_the_empty_socket_makes_an_input_like_the_value_it_goes_to() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    let (from, to) = (socket(&app, kind::IN, shape::NEW), socket(&app, "gaussian_blur", "radius"));
    assert!(may_join(&app.board().unwrap().wiring, &from, &to));
    app.join(&from, &to, None).unwrap();
    let graph = app.open_graph().unwrap().clone();
    assert_eq!(graph.inputs.len(), 1);
    let key = graph.inputs[0].key.clone();
    assert_eq!(graph.link_to(&to).unwrap().key, key);

    // A name of his, and back to the one it had.
    let line = Line::Input(key.clone());
    let first = graph.inputs[0].name.clone();
    app.rename_line(graph.id, &line, "Softness").unwrap();
    assert_ne!(app.open_graph().unwrap().inputs[0].name, first);
    app.rename_line(graph.id, &line, "").unwrap();
    assert_eq!(app.open_graph().unwrap().inputs[0].name, first);

    app.add_section(Some(&key)).unwrap();
    let section = app.open_graph().unwrap().sections[0].key.clone();
    assert_eq!(app.open_graph().unwrap().inputs[0].section.as_ref(), Some(&section));
    app.order_inputs(&[key, section]).unwrap();
    assert_eq!(app.open_graph().unwrap().inputs[0].section, None, "it stands before the section now");

    app.delete_line(&line).unwrap();
    let graph = app.open_graph().unwrap();
    assert!(graph.inputs.is_empty() && graph.link_to(&to).is_none());
}

#[test]
fn a_ring_can_not_be_made_by_hand() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    ["nodes.add_gaussian_blur", "nodes.add_sharpen"].iter().for_each(|id| run(&mut app, id));
    let (from, to) = (socket(&app, "sharpen", "out"), socket(&app, "gaussian_blur", "in"));
    assert!(!may_join(&app.board().unwrap().wiring, &from, &to));
    assert!(app.join(&from, &to, None).is_err());
}

#[test]
fn the_knife_cuts_every_wire_it_crosses_and_reroutes_go_on_them() {
    let mut app = start();
    let between = |app: &App| {
        let line = app.board().unwrap().wires()[0].line.clone();
        let (a, b) = (line[0], *line.last().unwrap());
        let x = f64::midpoint(a[0], b[0]);
        [[x, a[1].min(b[1]) - 50.0], [x, a[1].max(b[1]) + 50.0]]
    };
    let cut = between(&app);
    app.add_reroutes(cut, 1.0).unwrap();
    assert_eq!(wires(&app), chain(&[kind::IN, kind::REROUTE, kind::OUT]));
    let first = app.board().unwrap().wires()[0].line.clone();
    assert!((first[0][1] - first.last().unwrap()[1]).abs() < 0.01, "it lies level with the end that is near");
    let cut = between(&app);
    app.cut_wires(cut).unwrap();
    assert_eq!(wires(&app).len(), 1);
    app.cut_wires([[9000.0, 0.0], [9001.0, 0.0]]).unwrap();
    app.store.undo();
    assert_eq!(wires(&app).len(), 2, "a cut through nothing is no step");
}

#[test]
fn a_node_keeps_to_the_grid_and_its_limits_when_he_drags_its_edge() {
    let mut app = start();
    app.pick_nodes([node(&app, kind::IN)]);
    run(&mut app, "nodes.add_gaussian_blur");
    let blur = node(&app, "gaussian_blur");
    let width = |app: &App| app.open_graph().unwrap().look(blur).width;
    app.drag_node_width(&[blur], 251.0).unwrap();
    app.drag_node_width(&[blur], 20.0).unwrap();
    app.store.end_drag().unwrap();
    assert_eq!(width(&app), Some(120.0));
    app.store.undo();
    assert_eq!(width(&app), None, "one step");
}

/// The graph each solid uses, the first layer first.
fn used(app: &App) -> Vec<Option<GraphId>> {
    let project = app.store.project();
    let nodes = |l: &app_project::Layer| l.items.of(Family::Effect).iter().map(|e| project.graph_of(e)).collect();
    let all: Vec<Vec<_>> = app.comp().unwrap().layers().map(|l| nodes(l)).collect();
    all.into_iter().map(|of| of.into_iter().next().flatten()).collect()
}

#[test]
fn a_graph_chosen_for_an_effect_goes_to_every_picked_layer_and_leaves_the_open_panel_alone() {
    let mut app = start();
    let first = app.shown_graph().unwrap();
    run(&mut app, "layer.new_solid");
    run(&mut app, "nodes.new_graph");
    let (second, effect) = (app.shown_graph().unwrap(), app.nodes_effect().unwrap().id);
    run(&mut app, "layer.new_solid");
    let all: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
    app.pick(all);
    app.session.nodes.pinned = Some(first.graph);
    app.choose_graph(second.graph, Some(effect)).unwrap();
    assert_eq!(used(&app), [Some(second.graph); 3], "the one without Nodes too");
    assert_eq!(app.shown_graph().unwrap().graph, first.graph, "it is kept open");
    app.new_graph_on(effect).unwrap();
    let new = used(&app)[0].unwrap();
    assert!(new != second.graph && used(&app) == [Some(new); 3], "in the place of the old one");
    run(&mut app, "edit.undo");
    app.copy_graph_of(Some(effect)).unwrap();
    assert!(!used(&app).contains(&Some(second.graph)));
}

#[test]
fn a_layer_on_a_locked_track_loses_nothing_when_a_graph_is_changed() {
    let mut app = start();
    app.add_input(GraphInput::value(Name::Word("port.value".into()), Value::Number(0.5))).unwrap();
    let graph = app.open_graph().unwrap();
    let (key, id, effect) = (graph.inputs[0].key.clone(), graph.id, app.nodes_effect().unwrap().id);
    let track = app.comp().unwrap().layers().next().unwrap().track;
    let place = app.place();
    app.store.edit("set", place, |e| e.track(track).map(|t| t.locked = true)).unwrap();
    let before = app.store.project().clone();
    assert_eq!(app.delete_line(&Line::Input(key.clone())), Err(EditError::Locked));
    assert_eq!(app.change_input(&key, |i| i.range.max = Some(0.1)), Err(EditError::Locked));
    assert_eq!(app.copy_graph_of(Some(effect)), Err(EditError::Locked));
    assert_eq!(*app.store.project(), before);
    app.change_input(&key, |i| i.hidden = true).unwrap();
    assert!(app.store.project().graph(id).unwrap().inputs[0].hidden, "that changes no layer");
}

#[test]
fn an_input_that_a_locked_layer_uses_says_so_before_he_presses() {
    let mut app = start();
    app.add_input(GraphInput::value(Name::Word("port.value".into()), Value::Number(0.5))).unwrap();
    let line = Line::Input(app.open_graph().unwrap().inputs[0].key.clone());
    assert!(app.can_delete_line(&line).is_ok());
    let track = app.comp().unwrap().layers().next().unwrap().track;
    app.store.edit("set", app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert!(app.can_delete_line(&line).is_err());
}

#[test]
fn a_number_with_a_wire_is_not_taken_along_by_the_one_beside_it() {
    let mut app = start();
    run(&mut app, "nodes.add_mirror_tile");
    run(&mut app, "nodes.add_value");
    let (tile, value) = (node(&app, "mirror_tile"), node(&app, "value"));
    let tiles = Address::new(Thing::Item(tile), "tiles");
    assert_eq!(app.link_to_change(&tiles), Some(Tie::SameFactor));
    let graph = app.open_graph().unwrap().id;
    let from = app.store.project().wiring(graph).unwrap().ports_out(value)[0].key.clone();
    let (from, to) = (Socket::new(value, from.as_str()), Socket::part(tile, "tiles", 0));
    app.store.edit("wire", app.place(), |e| e.link(graph, &from, &to)).unwrap();
    assert_eq!(app.link_to_change(&tiles), None);
}

/// For each kind the socket a wire is most likely meant for; `None` for a kind that is not offered.
fn natural(app: &App, from: &OfferFrom, kind: &str) -> Option<String> {
    let offers = app.offers(Some(from));
    let of_kind: Vec<&Offer> = offers.iter().filter(|o| matches!(o.of, OfferOf::Kind(k) if k == kind)).collect();
    let mut natural = of_kind.iter().filter(|o| o.is_natural);
    let one = natural.next();
    assert_eq!(natural.count(), 0, "{kind} is there once");
    assert_eq!(one.is_some(), !of_kind.is_empty(), "{kind} is there");
    match one?.pulled.as_ref()? {
        Pulled::From(_, way) | Pulled::To(_, way) => way.as_ref().map(|(key, _)| key.as_str().to_owned()),
    }
}

#[test]
fn a_wire_is_offered_each_node_once_on_the_socket_it_is_most_likely_meant_for() {
    let mut app = start();
    for kind in ["value", "color", "gaussian_blur", "reroute"] {
        app.pick_nodes([]);
        run(&mut app, &format!("nodes.add_{kind}"));
    }
    let out = |kind: &str| {
        let wiring = app.store.project().wiring(app.open_graph().unwrap().id).unwrap();
        let node = node(&app, kind);
        OfferFrom::Output(Socket::new(node, wiring.ports_out(node)[0].key.as_str()))
    };
    let (picture, number, color) = (out("gaussian_blur"), out("value"), out("color"));
    let of = |from: &OfferFrom, kind: &str| natural(&app, from, kind).unwrap_or_else(|| panic!("{kind} fits"));
    assert_eq!(["gaussian_blur", "displace", "math"].map(|k| of(&picture, k)), ["in", "in", "in"]);
    assert_eq!(of(&picture, "blend"), "a");
    // Before the choice of what to do, which stands first in it.
    assert_eq!(of(&picture, "compare"), of(&number, "compare"));
    assert_eq!(of(&out("reroute"), "compare"), of(&number, "compare"));
    assert_eq!(["gaussian_blur", "lens_blur"].map(|k| of(&number, k)), ["radius", "radius"]);
    assert_eq!(of(&number, "switch"), "when_off");
    assert_eq!(of(&color, "glow"), "glow_color");
    let into = OfferFrom::Input(Socket::new(node(&app, "gaussian_blur"), "radius"));
    let _ = of(&into, "separate_color");
    // The others can still be found.
    let others = app.offers(Some(&number));
    let others = others.iter().filter(|o| o.of == OfferOf::Kind("gaussian_blur") && !o.is_natural);
    assert!(others.clone().count() > 1 && others.clone().all(|o| o.socket.is_some()));
}
