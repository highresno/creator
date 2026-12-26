use crate::scene::Scene;
use app_project::graph::{IN, OUT, Socket};
use app_project::{Address, Driver, GraphId, ItemId, Name, SwapTo, Thing, Value};
use app_time::Fps;
use std::collections::BTreeSet;

const WIDTH: &dyn Fn(ItemId) -> f64 = &|_| 188.0;

fn set<const N: usize>(nodes: [ItemId; N]) -> BTreeSet<ItemId> {
    nodes.into_iter().collect()
}

/// value → (a: ×2) → (b: +1) → last: maximum of b and value. Gives 2·0.5 + 1 = 2.
struct Chain {
    s: Scene,
    value: ItemId,
    a: ItemId,
    b: ItemId,
    last: ItemId,
}

fn chain() -> Chain {
    let mut s = Scene::new();
    let [value, a, b, last] = ["value", "math", "math", "math"].map(|k| s.add(k));
    s.set(a, "math_operation", Value::choice("multiply"));
    s.number(a, "math_b", 2.0);
    s.number(b, "math_b", 1.0);
    s.set(last, "math_operation", Value::choice("maximum"));
    s.wire((value, OUT), (a, "math_a"));
    s.wire((a, OUT), (b, "math_a"));
    s.wire((b, OUT), (last, "math_a"));
    s.wire((value, OUT), (last, "math_b"));
    assert_eq!(s.out(last), 2.0);
    Chain { s, value, a, b, last }
}

fn inner(s: &Scene, group: ItemId) -> GraphId {
    s.store.project().graph_of(s.store.project().item(group).unwrap()).unwrap()
}

fn group(s: &mut Scene, nodes: BTreeSet<ItemId>) -> ItemId {
    let graph = s.graph;
    s.edit(|e| e.make_group(graph, &nodes, Name::next("node_group", std::iter::empty()), WIDTH))
}

#[test]
fn grouping_and_ungrouping_keep_the_result() {
    let mut c = chain();
    let node = group(&mut c.s, set([c.a, c.b]));
    assert_eq!(c.s.out(c.last), 2.0);
    let project = c.s.store.project();
    let home = project.graph(inner(&c.s, node)).unwrap();
    assert_eq!((home.inputs.len(), home.outputs.as_ref().unwrap().len(), home.nodes().len()), (1, 1, 4));
    let graph = c.s.graph;
    let out = c.s.edit(|e| e.ungroup(graph, node));
    assert_eq!((out.len(), c.s.out(c.last)), (2, 2.0));
}

#[test]
fn nodes_between_the_chosen_ones_must_come_along() {
    let mut c = chain();
    let graph = c.s.graph;
    let refused = c.s.try_edit(|e| e.make_group(graph, &set([c.a, c.last]), Name::own("x"), WIDTH));
    assert!(refused.is_err());
}

#[test]
fn a_group_node_has_its_own_values_and_gives_them_back() {
    let mut c = chain();
    let node = group(&mut c.s, set([c.a]));
    let home = inner(&c.s, node);
    let start = c.s.store.project().graph(home).unwrap().nodes().iter().find(|n| n.kind.as_str() == IN).unwrap().id;
    let a = c.a;
    let input = c.s.edit(|e| {
        let to = Socket::new(a, "math_b");
        let key = e.input_for(home, &to)?;
        e.link(home, &Socket::new(start, key.as_str()), &to)?;
        Ok(key)
    });
    c.s.number(node, input.as_str(), 5.0);
    assert_eq!(c.s.out(c.last), 3.5);
    let graph = c.s.graph;
    c.s.edit(|e| e.ungroup(graph, node));
    assert_eq!(c.s.out(c.last), 3.5);
}

#[test]
fn a_group_can_not_hold_itself() {
    let mut c = chain();
    let node = group(&mut c.s, set([c.a]));
    let (home, graph) = (inner(&c.s, node), c.s.graph);
    assert!(c.s.try_edit(|e| e.add_group_node(home, graph, [0.0; 2])).is_err());
    let a = c.a;
    assert!(c.s.try_edit(|e| e.swap_node(home, a, &SwapTo::Group(home))).is_err());
}

#[test]
fn what_follows_a_value_still_does_when_the_node_goes_into_a_group() {
    let mut c = chain();
    let (value, at) = (c.value, Address::new(Thing::Item(c.value), "value"));
    let layer = Address::layer(c.s.layer, "rotation");
    c.s.edit(|e| {
        e.prop(&layer)?.drivers.push(Driver { component: None, source: at.clone(), source_component: None });
        Ok(())
    });
    let node = group(&mut c.s, set([value]));
    assert_eq!(c.s.out(c.last), 2.0);
    assert_eq!(c.s.store.project().prop(&layer).unwrap().drivers[0].source, at);
    assert!(c.s.store.project().graph(inner(&c.s, node)).unwrap().node(value).is_some());
}

#[test]
fn nodes_go_into_a_group_and_come_out_in_every_place() {
    let mut c = chain();
    let graph = c.s.graph;
    let node = group(&mut c.s, set([c.a]));
    let home = inner(&c.s, node);
    let b = c.b;
    c.s.edit(|e| e.insert_into_group(graph, node, &set([b]), WIDTH));
    assert_eq!(c.s.out(c.last), 2.0);
    let g = c.s.store.project().graph(home).unwrap();
    assert_eq!((g.inputs.len(), g.outputs.as_ref().unwrap().len()), (1, 1), "what is not used any more is gone");
    // The one before the group too: then nothing goes into it.
    let value = c.value;
    c.s.edit(|e| e.insert_into_group(graph, node, &set([value]), WIDTH));
    assert_eq!(c.s.out(c.last), 2.0);
    // Used twice: both places get the node beside them.
    let second = c.s.edit(|e| e.add_group_node(graph, home, [900.0, 0.0]));
    let outs = c.s.edit(|e| e.separate(home, &set([b]), WIDTH));
    assert_eq!(outs.len(), 2);
    assert_eq!(c.s.out(c.last), 2.0);
    assert_eq!(outs[&second].len(), 1);
    assert!(c.s.home().node(b).is_some());
}

#[test]
fn a_muted_group_passes_on_its_first_picture() {
    let mut s = Scene::new();
    let (blur, end, graph) = (s.add("gaussian_blur"), s.end, s.graph);
    s.edit(|e| e.insert_on(graph, blur, &Socket::new(end, IN)));
    let node = group(&mut s, set([blur]));
    let result =
        |s: &Scene| app_project::graph::Flat::new(s.store.project(), s.effect, &Default::default()).unwrap().result();
    assert!(matches!(result(&s), Some(app_project::graph::Source::Node(spot, _)) if spot.path[..] == [node]));
    s.edit(|e| {
        e.item(node)?.enabled = false;
        Ok(())
    });
    assert_eq!(result(&s), Some(app_project::graph::Source::Incoming));
}

#[test]
fn a_copy_is_for_one_user_and_a_deleted_group_is_unpacked() {
    let mut c = chain();
    let node = group(&mut c.s, set([c.a, c.b]));
    let (home, graph) = (inner(&c.s, node), c.s.graph);
    let from = c.s.store.project().clone();
    let copy = c.s.edit(|e| {
        let copy = e.copy_graph(&from, home, Name::own("Copy"))?;
        e.swap_node(graph, node, &SwapTo::Group(copy))?;
        Ok(copy)
    });
    assert_eq!(c.s.out(c.last), 2.0);
    c.s.edit(|e| e.delete_graph(copy));
    assert_eq!(c.s.out(c.last), 2.0);
    assert!(c.s.store.project().graph(copy).is_none() && c.s.store.project().graph(home).is_some());
}

#[test]
fn deleting_the_graph_of_an_effect_takes_the_effect_away() {
    let mut s = Scene::new();
    let graph = s.graph;
    s.edit(|e| e.delete_graph(graph));
    assert!(s.store.project().item(s.effect).is_none());
}

#[test]
fn a_graph_goes_to_another_project_with_the_groups_inside_it() {
    let mut s = Scene::new();
    let blur = s.add("gaussian_blur");
    let (graph, start) = (s.graph, s.start);
    s.wire((start, OUT), (blur, IN));
    s.number(blur, "radius", 77.0);
    let name = |n: u32| Name::Numbered { kind: "node_group".into(), number: n };
    let outer = s.edit(|e| {
        let inner = e.make_group(graph, &[blur].into(), name(1), &|_| 100.0)?;
        e.make_group(graph, &[inner].into(), name(2), &|_| 100.0)
    });
    let outer = s.store.project().graph_of(s.home().node(outer).unwrap()).unwrap();
    // The other project has its own things under the same numbers, and a group with the same name.
    let mut other = Scene::new();
    let taken = other.edit(|e| e.new_group(name(1), Fps::FPS_25));
    let from = s.store.project().clone();
    let Thing::Graph(came) = other.edit(|e| e.bring(&from, Thing::Graph(outer))) else { panic!("a graph") };
    let project = other.store.project();
    let held = |g: GraphId| project.graph(g).unwrap().nodes().iter().find_map(|n| project.graph_of(n));
    let inner = held(came).unwrap();
    assert!(inner != taken && held(inner).is_none());
    assert_eq!([came, inner].map(|g| project.graph(g).unwrap().name.clone()), [name(2), name(3)]);
    let nodes = project.graph(inner).unwrap().nodes();
    let blur = nodes.iter().find(|n| n.kind.as_str() == "gaussian_blur").unwrap();
    assert_eq!(blur.params.get("radius").unwrap().base, Value::Number(77.0));
}
