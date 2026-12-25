use crate::scene::Scene;
use app_project::graph::{Flow, IN, OUT, Socket};
use app_project::{EditError, SwapTo, Thing, Value};
use std::collections::BTreeSet;

fn set<const N: usize>(nodes: [app_project::ItemId; N]) -> BTreeSet<app_project::ItemId> {
    nodes.into_iter().collect()
}

#[test]
fn wires_never_go_in_a_ring_and_an_input_has_one() {
    let mut s = Scene::new();
    let (a, b) = (s.add("gaussian_blur"), s.add("gaussian_blur"));
    s.wire((a, OUT), (b, IN));
    assert!(matches!(s.try_wire((b, OUT), (a, IN)), Err(EditError::BadValue(_))));
    assert!(s.try_wire((a, OUT), (a, IN)).is_err());
    let start = s.start;
    s.wire((start, OUT), (b, IN));
    assert_eq!(s.home().links_into(b).count(), 1);
}

#[test]
fn a_curve_only_goes_into_a_curve() {
    let mut s = Scene::new();
    let (value, curve) = (s.add("value"), s.add("number_curve"));
    assert!(s.try_wire((value, OUT), (curve, "number_curve")).is_err());
    s.wire((value, OUT), (curve, "curve_value"));
}

#[test]
fn a_node_on_a_wire_goes_in_between_and_out_again() {
    let mut s = Scene::new();
    let (blur, graph, start, end) = (s.add("gaussian_blur"), s.graph, s.start, s.end);
    let into = Socket::new(end, IN);
    s.edit(|e| e.insert_on(graph, blur, &into));
    assert_eq!(s.home().link_to(&into), Some(&Socket::new(blur, OUT)));
    assert_eq!(s.home().link_to(&Socket::new(blur, IN)), Some(&Socket::new(start, OUT)));
    s.edit(|e| e.delete_nodes(graph, &set([blur])));
    assert_eq!(s.home().link_to(&into), Some(&Socket::new(start, OUT)));
    assert!(s.home().node(blur).is_none() && !s.home().places.contains_key(&blur));
}

#[test]
fn a_number_goes_through_the_main_number_of_a_node() {
    let mut s = Scene::new();
    let (value, blur, math, graph) = (s.add("value"), s.add("gaussian_blur"), s.add("math"), s.graph);
    s.wire((value, OUT), (blur, "radius"));
    let to = Socket::new(blur, "radius");
    s.edit(|e| e.insert_on(graph, math, &to));
    assert_eq!(s.home().link_to(&Socket::new(math, "math_a")), Some(&Socket::new(value, OUT)));
    s.edit(|e| e.delete_nodes(graph, &set([math])));
    assert_eq!(s.home().link_to(&to), Some(&Socket::new(value, OUT)));
}

#[test]
fn the_output_and_the_last_inputs_node_can_not_be_deleted() {
    let mut s = Scene::new();
    let (graph, start, end) = (s.graph, s.start, s.end);
    s.edit(|e| e.delete_nodes(graph, &set([start, end])));
    assert_eq!(s.home().nodes().len(), 2);
    assert!(s.picture_goes_through());
    let second = s.add("in");
    s.edit(|e| e.delete_nodes(graph, &set([start])));
    assert!(s.home().node(start).is_none() && s.home().node(second).is_some());
}

#[test]
fn a_deleted_repeat_leaves_what_was_between_it_once() {
    let mut s = Scene::new();
    let (graph, start, end) = (s.graph, s.start, s.end);
    let [first, last] = s.edit(|e| e.add_repeat(graph, Flow::Picture, [0.0; 2]));
    let line = s.home().list(last)[0].key.as_str().to_owned();
    let blur = s.add("gaussian_blur");
    s.wire((start, OUT), (first, &line));
    s.wire((first, &line), (blur, IN));
    s.wire((blur, OUT), (last, &line));
    s.wire((last, &line), (end, IN));
    assert_eq!(s.home().repeated(first), set([blur]));
    s.edit(|e| e.delete_nodes(graph, &set([last])));
    assert_eq!(s.home().link_to(&Socket::new(blur, IN)), Some(&Socket::new(start, OUT)));
    assert_eq!(s.home().link_to(&Socket::new(end, IN)), Some(&Socket::new(blur, OUT)));
    assert!(s.home().repeats.is_empty() && s.home().lists.is_empty() && s.home().node(first).is_none());
}

#[test]
fn copies_keep_the_wires_between_them_and_lose_the_rest() {
    let mut s = Scene::new();
    let (a, b, graph, start) = (s.add("gaussian_blur"), s.add("gaussian_blur"), s.graph, s.start);
    s.wire((start, OUT), (a, IN));
    s.wire((a, OUT), (b, IN));
    s.number(a, "radius", 33.0);
    let from = s.store.project().clone();
    let new = s.edit(|e| e.copy_nodes(&from, graph, &set([a, b]), graph, [10.0, 20.0]));
    let (a2, b2) = (new[&a], new[&b]);
    assert_eq!(s.home().link_to(&Socket::new(b2, IN)), Some(&Socket::new(a2, OUT)));
    assert_eq!(s.home().link_to(&Socket::new(a2, IN)), None);
    assert_eq!(s.home().place(a2), [110.0, 70.0]);
    assert_eq!(s.arrives(a2, "radius"), Some(Value::Number(33.0)));
}

#[test]
fn another_kind_in_the_same_place_keeps_what_fits() {
    let mut s = Scene::new();
    let (blur, value, graph, end) = (s.add("gaussian_blur"), s.add("value"), s.graph, s.end);
    let into = Socket::new(end, IN);
    s.edit(|e| e.insert_on(graph, blur, &into));
    s.wire((value, OUT), (blur, "amount"));
    s.number(blur, "amount", 20.0);
    s.edit(|e| e.swap_node(graph, blur, &SwapTo::Kind("blend".into())));
    assert_eq!(s.home().link_to(&into), Some(&Socket::new(blur, OUT)));
    assert!(s.home().link_to(&Socket::new(blur, "a")).is_some());
    assert_eq!(s.home().link_to(&Socket::new(blur, "amount")), Some(&Socket::new(value, OUT)));
    let params = s.store.project().params(Thing::Item(blur)).unwrap();
    assert_eq!(params.get("amount").unwrap().base, Value::Number(20.0));
    assert_eq!(params.get("keep_shape").unwrap().base, Value::Bool(true), "a new one on a layer stays in its shape");
    assert!(params.get("radius").is_none());
}

#[test]
fn a_line_that_goes_takes_its_wires_and_values_with_it() {
    let mut s = Scene::new();
    let (menu, value, graph) = (s.add("menu_switch"), s.add("value"), s.graph);
    let keys: Vec<String> = s.home().list(menu).iter().map(|l| l.key.as_str().to_owned()).collect();
    s.set(menu, "menu_item", Value::choice(&keys[1]));
    s.wire((value, OUT), (menu, &keys[1]));
    s.edit(|e| e.remove_line(graph, menu, &keys[1]));
    assert_eq!(s.home().links_into(menu).count(), 0);
    let params = s.store.project().params(Thing::Item(menu)).unwrap();
    assert!(params.get(&keys[1]).is_none());
    assert_eq!(params.get("menu_item").unwrap().base, Value::choice(&keys[0]));
    assert!(s.try_edit(|e| e.remove_line(graph, menu, &keys[0])).is_err());
}

#[test]
fn undo_and_a_saved_file_bring_everything_back() {
    let mut s = Scene::new();
    let graph = s.graph;
    let before = s.store.project().clone();
    s.edit(|e| {
        e.add_node(graph, "menu_switch", [5.0, 5.0])?;
        e.add_repeat(graph, Flow::Color, [0.0; 2])?;
        e.add_section(graph, None)
    });
    let text = serde_json::to_string(&**s.store.project()).unwrap();
    let opened = app_project::Store::open(serde_json::from_str(&text).unwrap()).unwrap();
    assert!(opened.repaired().is_empty());
    assert_eq!(opened.project().graph(graph), s.store.project().graph(graph));
    s.store.undo();
    assert_eq!(s.store.project().graph(graph), before.graph(graph));
}
