//! What the commands for nodes do, seen from the outside.

#![cfg(test)]

use app_commands::nodes::What;
use app_commands::{App, Registry};
use app_project::graph::kind;
use app_project::{GraphId, ItemId};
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
    run(&mut app, "nodes.library_save");
    let mut other = start();
    other.library = app.library.clone();
    let (number, _) = app.library.iter().next().unwrap();
    let kept = other.library.get(number).unwrap().clone();
    other.add_to_graph(What::Brought { project: kept.project.clone(), graph: kept.graph }, None).unwrap();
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
