//! Graphs that make files: comps in, an Output for each film.

use crate::scene::Scene;
use app_project::graph::{IN, OUT, kind};
use app_project::{CompId, EditError, GraphId, ItemId, Name, Span, Thing, Value};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;

/// The scene's comp is `Main`, 1920 x 1080, 100 frames of 25. The graph is an empty one that makes files.
fn scene() -> (Scene, CompId, GraphId) {
    let mut s = Scene::new();
    let layers = s.graph;
    s.graph = s.edit(|e| e.new_file_graph(Name::own("Films"), Fps::FPS_25));
    let main = s.store.project().comps().next().unwrap().id;
    (s, main, layers)
}

fn comp_node(s: &mut Scene, comp: CompId) -> ItemId {
    let node = s.add(kind::COMP);
    s.set(node, "comp", Value::Ref(Some(Thing::Comp(comp))));
    node
}

fn own(s: &mut Scene, node: ItemId, key: &str) {
    s.set(node, key, Value::choice("own"));
}

#[test]
fn only_a_graph_that_makes_files_has_comps_and_outputs() {
    let (mut s, _, layers) = scene();
    let files = s.graph;
    for kind in [kind::COMP, kind::RESIZE, kind::FILE] {
        assert!(matches!(s.try_edit(|e| e.add_node(layers, kind, [0.0; 2])), Err(EditError::BadValue(_))), "{kind}");
        s.add(kind);
    }
    for kind in [kind::IN, kind::OUT] {
        assert!(s.try_edit(|e| e.add_node(files, kind, [0.0; 2])).is_err(), "{kind}");
    }
    assert!(s.try_edit(|e| e.add_group_node(layers, files, [0.0; 2])).is_err(), "it is no group");
    let effect = s.effect;
    let graph = app_project::Address::new(Thing::Item(effect), "graph");
    let onto_a_layer = s.try_edit(|e| e.change_value(&graph, Frame(0), &Value::Ref(Some(Thing::Graph(files))), false));
    assert!(onto_a_layer.is_err(), "and no effect");
    // Copied over, only what fits comes along.
    let all: BTreeSet<_> = s.home().nodes().iter().map(|n| n.id).collect();
    assert!(
        s.edit(|e| {
            let from = e.project().clone();
            e.copy_nodes(&from, files, &all, layers, [0.0; 2])
        })
        .is_empty()
    );
}

#[test]
fn a_film_is_as_its_comp_until_he_says_something_else() {
    let (mut s, main, _) = scene();
    let (source, film) = (comp_node(&mut s, main), s.add(kind::FILE));
    assert_eq!(s.store.project().film_facts(film), None, "nothing is wired to it");
    let blur = s.add("gaussian_blur");
    s.wire((source, OUT), (blur, IN));
    s.wire((blur, OUT), (film, IN));
    let facts = s.store.project().film_facts(film).unwrap();
    assert_eq!((facts.lead, facts.size, facts.fps), (main, [1920, 1080], Fps::FPS_25));
    assert_eq!(facts.range, Span { start: Frame(0), end: Frame(100) });
    // Its own values begin as they were, so nothing jumps.
    own(&mut s, film, "film_size");
    own(&mut s, film, "film_range");
    assert_eq!(s.store.project().film_facts(film), Some(facts));
    s.set(film, "canvas_size", Value::Pair([640.0, 360.0]));
    s.number(film, "range_first", 10.0);
    s.number(film, "range_last", 19.0);
    s.set(film, "film_rate", Value::choice("50"));
    let project = s.store.project();
    let (facts, comp) = (project.film_facts(film).unwrap(), project.comp(main).unwrap());
    assert_eq!((facts.size, facts.frames(comp)), ([640, 360], 20));
    assert_eq!([0, 1, 19].map(|n| facts.comp_frame(comp, n)), [10.0, 10.5, 19.5]);
}

#[test]
fn a_resize_decides_the_size_and_the_first_comp_the_time() {
    let (mut s, main, _) = scene();
    let small = s.edit(|e| Ok(e.add_comp(Name::own("Small"), [500, 400], Fps::new(24, 1).unwrap(), Frame(48))));
    let (a, b) = (comp_node(&mut s, small), comp_node(&mut s, main));
    let (blend, resize, film) = (s.add("blend"), s.add(kind::RESIZE), s.add(kind::FILE));
    let keeps = s.store.project().params(Thing::Item(blend)).unwrap().get("keep_shape").unwrap().base.clone();
    assert_eq!(keeps, Value::Bool(false), "no layer, no shape to keep");
    s.wire((a, OUT), (blend, "a"));
    s.wire((b, OUT), (blend, "b"));
    s.wire((blend, OUT), (film, IN));
    let facts = |s: &Scene| s.store.project().film_facts(film).unwrap();
    assert_eq!((facts(&s).lead, facts(&s).size), (small, [500, 400]));
    s.set(resize, "canvas_size", Value::Pair([1080.0, 1920.0]));
    s.wire((blend, OUT), (resize, IN));
    s.wire((resize, OUT), (film, IN));
    assert_eq!((facts(&s).lead, facts(&s).size), (small, [1080, 1920]));
    s.edit(|e| {
        e.item(resize)?.enabled = false;
        Ok(())
    });
    assert_eq!(facts(&s).size, [500, 400], "muted, it changes nothing");
}

#[test]
fn a_comp_is_found_through_a_group() {
    let (mut s, main, _) = scene();
    let (source, blur, film) = (comp_node(&mut s, main), s.add("gaussian_blur"), s.add(kind::FILE));
    s.wire((source, OUT), (blur, IN));
    s.wire((blur, OUT), (film, IN));
    let (files, all) = (s.graph, BTreeSet::from([source, blur, film]));
    let group = s.edit(|e| e.make_group(files, &all, Name::own("Soft"), &|_| 188.0));
    assert!(s.home().node(source).is_some() && s.home().node(film).is_some(), "they stay outside");
    assert_eq!(s.store.project().film_facts(film).unwrap().lead, main);
    // A group that uses its picture is looked into, and what comes from outside is found again.
    s.edit(|e| e.ungroup(files, group));
    assert_eq!(s.store.project().film_facts(film).unwrap().lead, main);
}

#[test]
fn a_deleted_comp_leaves_an_empty_node() {
    let (mut s, _, _) = scene();
    let other = s.edit(|e| Ok(e.add_comp(Name::own("Other"), [100, 100], Fps::FPS_25, Frame(10))));
    let (source, film) = (comp_node(&mut s, other), s.add(kind::FILE));
    s.wire((source, OUT), (film, IN));
    s.edit(|e| e.remove(&[Thing::Comp(other)], Frame(0)));
    assert_eq!(s.store.project().film_facts(film), None);
}

#[test]
fn settings_of_a_film_take_no_wire_and_the_graph_asks_for_nothing() {
    let (mut s, _, _) = scene();
    let (value, film, resize) = (s.add("value"), s.add(kind::FILE), s.add(kind::RESIZE));
    own(&mut s, film, "film_range");
    assert!(s.try_wire((value, OUT), (film, "range_first")).is_err());
    assert!(s.try_wire((value, OUT), (resize, "canvas_size")).is_err());
    let files = s.graph;
    let input = app_project::graph::GraphInput::picture(Name::own("In"));
    assert!(s.try_edit(|e| e.add_input(files, input)).is_err());
}

#[test]
fn a_copy_of_the_graph_makes_files_too() {
    let (mut s, main, _) = scene();
    let (source, film) = (comp_node(&mut s, main), s.add(kind::FILE));
    s.wire((source, OUT), (film, IN));
    let files = s.graph;
    let copy = s.edit(|e| {
        let from = e.project().clone();
        e.copy_graph(&from, files, Name::own("Again"))
    });
    let project = s.store.project();
    let films = project.film_outputs(copy);
    assert!(project.graph(copy).unwrap().makes_files);
    assert_eq!(project.film_facts(films[0]).unwrap().lead, main);
}
