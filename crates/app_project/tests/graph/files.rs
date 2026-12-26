//! Graphs that make files: comps and files in, through nodes that decide how each film is, and into a folder.

use crate::scene::Scene;
use app_project::graph::{
    AssetLink, Clock, FRAME_AT, FRAMED, FilmFacts, FilmId, Flat, IN, Lead, NameFacts, OUT, Socket, kind, of_line,
};
use app_project::{CompId, EditError, GraphId, ItemId, MediaFacts, MediaKind, Name, ParamKey, Span, Thing, Value};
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

/// A source with these on its lines.
fn source(s: &mut Scene, kind: &str, shows: &[Thing]) -> ItemId {
    let (node, graph) = (s.add(kind), s.graph);
    for _ in 1..shows.len() {
        s.edit(|e| e.add_line(graph, node, app_project::graph::Flow::Any, None));
    }
    for (line, thing) in lines(s, node).iter().zip(shows) {
        s.set(node, line.as_str(), Value::Ref(Some(*thing)));
    }
    node
}

fn lines(s: &Scene, node: ItemId) -> Vec<ParamKey> {
    let project = s.store.project();
    let Some(Thing::Graph(graph)) = project.holder(node) else { panic!("it is in no graph") };
    project.graph(graph).unwrap().list(node).iter().map(|l| l.key.clone()).collect()
}

/// These nodes in a row, from the source to the Output folder.
fn chain(s: &mut Scene, nodes: &[ItemId]) {
    for pair in nodes.windows(2) {
        s.wire((pair[0], OUT), (pair[1], IN));
    }
}

fn films(s: &Scene) -> Vec<FilmId> {
    s.store.project().films(s.graph)
}

fn facts(s: &Scene) -> Vec<FilmFacts> {
    films(s).iter().map(|f| s.store.project().film_facts(f).unwrap()).collect()
}

/// Rules on a Name or an Output folder, in the place of those that are there: the kind, and its values.
fn rules(s: &mut Scene, node: ItemId, all: &[(&str, &[(&str, &str)])]) {
    let graph = s.graph;
    for old in lines(s, node) {
        s.edit(|e| e.remove_line(graph, node, old.as_str()));
    }
    for (rule, values) in all {
        let line = s.edit(|e| e.add_line(graph, node, app_project::graph::Flow::Any, None));
        s.set(node, line.as_str(), Value::choice(rule));
        for (key, value) in *values {
            let key = of_line(&line, key);
            let is_choice = matches!(
                s.store.project().params(Thing::Item(node)).unwrap().get(&key).unwrap().base,
                Value::Choice(_)
            );
            s.set(node, &key, if is_choice { Value::choice(value) } else { Value::Text((*value).into()) });
        }
    }
}

/// What each film is called, with its folders in front.
fn names(s: &Scene, version: u32) -> Vec<String> {
    let project = s.store.project();
    let name = |film: &FilmId| {
        let (flat, facts) = (Flat::of_film(project, film).unwrap(), project.film_facts(film).unwrap());
        let original = match facts.lead {
            Lead::Comp(id) => project.comp(id).unwrap().name.clone(),
            Lead::Media(id) => project.media_item(id).unwrap().name.clone(),
        };
        let Name::Own(original) = original else { panic!() };
        let clock = Clock { year: 2026, month: 12, day: 26, hour: 8, minute: 37 };
        let about = NameFacts { film: &facts, original: &original, workflow: "Social", clock, version };
        let name = flat.name_after(&facts.way, &about);
        let folders = flat.folders_of(&film.output, &about, &name);
        folders.into_iter().chain([name]).collect::<Vec<_>>().join("/")
    };
    project.films(s.graph).iter().map(name).collect()
}

fn own(s: &mut Scene, node: ItemId, key: &str) {
    s.set(node, key, Value::choice("own"));
}

#[test]
fn only_a_graph_that_makes_files_has_comps_and_outputs() {
    let (mut s, _, layers) = scene();
    let files = s.graph;
    for kind in [kind::COMP, kind::MEDIA, kind::RESIZE, kind::CROP, kind::ENCODE, kind::NAME, kind::FILE] {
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
    let (from, encode, folder) =
        (source(&mut s, kind::COMP, &[Thing::Comp(main)]), s.add(kind::ENCODE), s.add(kind::FILE));
    assert!(films(&s).is_empty(), "nothing is wired to it");
    assert!(s.try_wire((from, OUT), (folder, IN)).is_err(), "it is not packed yet");
    let blur = s.add("gaussian_blur");
    chain(&mut s, &[from, blur, encode, folder]);
    assert!(s.try_wire((encode, OUT), (blur, IN)).is_err(), "a packed film is no picture");
    let was = facts(&s).remove(0);
    assert_eq!((was.lead, was.size, was.fps), (Lead::Comp(main), [1920, 1080], Fps::FPS_25));
    assert_eq!(was.range, Span { start: Frame(0), end: Frame(100) });
    // Its own values begin as they were, so nothing jumps.
    own(&mut s, encode, "film_range");
    assert_eq!(facts(&s), [was]);
    s.number(encode, "range_first", 10.0);
    s.number(encode, "range_last", 19.0);
    s.set(encode, "film_rate", Value::choice("50"));
    let now = facts(&s).remove(0);
    assert_eq!(now.timing().frames(), 20);
    assert_eq!([0, 1, 19].map(|n| now.timing().lead_frame(n)), [10.0, 10.5, 19.5]);
    s.edit(|e| {
        e.item(encode)?.enabled = false;
        Ok(())
    });
    assert!(s.store.project().film_facts(&films(&s)[0]).is_none(), "nothing packs it");
}

#[test]
fn every_line_of_a_source_is_a_film_for_every_folder() {
    let (mut s, main, _) = scene();
    let small = s.edit(|e| Ok(e.add_comp(Name::own("Small"), [500, 401], Fps::new(24, 1).unwrap(), Frame(48))));
    let from = source(&mut s, kind::COMP, &[Thing::Comp(main), Thing::Comp(small)]);
    let [web, master] = ["h264", "prores_422"].map(|kind| {
        let (encode, folder) = (s.add(kind::ENCODE), s.add(kind::FILE));
        s.set(encode, "film_kind", Value::choice(kind));
        chain(&mut s, &[from, encode, folder]);
        folder
    });
    let graph = s.graph;
    s.edit(|e| Ok(e.graph(graph)?.places.insert(master, [900.0, 900.0])));
    let all = facts(&s);
    let sizes: Vec<_> = all.iter().map(|f| (&*f.kind, f.size, f.lead)).collect();
    let [main, small] = [main, small].map(Lead::Comp);
    let expected = [
        ("h264", [1920, 1080], main),
        ("h264", [500, 400], small), // Such a film has only even sizes.
        ("prores_422", [1920, 1080], main),
        ("prores_422", [500, 401], small),
    ];
    assert_eq!(sizes, expected);
    assert_eq!(films(&s)[0].output.node, web);
    // An empty line is no film.
    let line = s.edit(|e| e.add_line(graph, from, app_project::graph::Flow::Any, None));
    assert_eq!(films(&s).len(), 4);
    s.edit(|e| e.remove_line(graph, from, line.as_str()));
    let first = lines(&s, from)[0].clone();
    s.edit(|e| e.remove_line(graph, from, first.as_str()));
    assert_eq!(facts(&s).iter().map(|f| f.lead).collect::<Vec<_>>(), [small, small]);
    s.edit(|e| e.remove(&[small.thing()], Frame(0)));
    assert!(films(&s).is_empty());
}

#[test]
fn resize_and_crop_decide_the_size_one_after_the_other() {
    let (mut s, main, _) = scene();
    let from = source(&mut s, kind::COMP, &[Thing::Comp(main), Thing::Comp(main)]);
    let (crop, resize) = (s.add(kind::CROP), s.add(kind::RESIZE));
    let (encode, folder) = (s.add(kind::ENCODE), s.add(kind::FILE));
    chain(&mut s, &[from, crop, resize, encode, folder]);
    s.set(resize, "canvas_size", Value::Pair([1080.0, 1920.0]));
    assert_eq!(facts(&s)[0].size, [1080, 1920]);
    s.edit(|e| {
        e.item(resize)?.enabled = false;
        Ok(())
    });
    assert_eq!(facts(&s)[0].size, [608, 1080], "muted, it changes nothing");
    let frame = |s: &Scene, n: usize| {
        let (project, film) = (s.store.project(), films(s).remove(n));
        let spot = project.film_facts(&film).unwrap().way.into_iter().find(|n| n.node == crop).unwrap();
        Flat::of_film(project, &film).unwrap().crop_frame(&spot).unwrap()
    };
    assert_eq!(frame(&s, 0), ([656.0, 0.0], [608, 1080]));
    s.set(crop, "crop_at", Value::Pair([0.0, 50.0]));
    assert_eq!([0, 1].map(|n| frame(&s, n).0), [[0.0, 0.0]; 2], "one frame for all");
    let second = lines(&s, from)[1].clone();
    s.set(from, &of_line(&second, FRAMED), Value::Bool(true));
    s.set(from, &of_line(&second, FRAME_AT), Value::Pair([100.0, 50.0]));
    assert_eq!([0, 1].map(|n| frame(&s, n).0), [[0.0, 0.0], [1312.0, 0.0]], "and one that he has moved");
    // On the comp itself, also when a Resize lies between.
    let framing = |s: &Scene, n: usize| {
        let (project, film) = (s.store.project(), films(s).remove(n));
        let spot = project.film_facts(&film).unwrap().way.into_iter().find(|n| n.node == crop).unwrap();
        Flat::of_film(project, &film).unwrap().framing(&spot).unwrap()
    };
    let seen = framing(&s, 1);
    assert_eq!((seen.picture, seen.frame), ([0.0, 0.0, 1920.0, 1080.0], [1312.0, 0.0, 1920.0, 1080.0]));
    assert_eq!((seen.is_own, framing(&s, 0).is_own), (true, false));
    assert_eq!(seen.share_at([656.0, 200.0]), Some([50.0, 50.0]), "there is no room up and down");
    assert_eq!(seen.share_at([-900.0, 0.0]), Some([0.0, 50.0]), "it stays on the picture");
    // A size of his own begins as the shape that was there, and is never larger than the picture.
    own(&mut s, crop, "crop_shape");
    assert_eq!(facts(&s)[0].size, [608, 1080]);
    s.set(crop, "canvas_size", Value::Pair([5000.0, 100.0]));
    assert_eq!(facts(&s)[0].size, [1920, 100]);
}

#[test]
fn a_file_is_a_source_too_and_is_made_as_a_comp() {
    let (mut s, _, _) = scene();
    let about = MediaFacts {
        kind: MediaKind::Video,
        size: [3840, 2160],
        fps: Some(Fps::FPS_25),
        seconds: 4.0,
        has_sound: true,
    };
    let file = s.edit(|e| Ok(e.add_media("clip.mp4", "/clip.mp4", about)));
    let from = source(&mut s, kind::MEDIA, &[Thing::Media(file)]);
    let (encode, folder) = (s.add(kind::ENCODE), s.add(kind::FILE));
    chain(&mut s, &[from, encode, folder]);
    let now = facts(&s).remove(0);
    assert_eq!((now.lead, now.size, now.timing().frames()), (Lead::Media(file), [3840, 2160], 100));
    let project = s.store.project();
    let ready = project.with_files_as_comps().unwrap();
    let there = ready.film_facts(&films(&s)[0]).unwrap();
    let comp = ready.comp(there.lead.comp().unwrap()).unwrap();
    assert_eq!((there.size, there.timing().frames(), comp.layers().count()), (now.size, 100, 1));
    let again = project.with_files_as_comps().unwrap().film_facts(&films(&s)[0]).unwrap();
    assert_eq!(again, there, "the same numbers every time");
    assert!(scene().0.store.project().with_files_as_comps().is_none());
}

#[test]
fn a_name_is_made_by_rules_from_the_top_and_goes_on_from_the_one_before() {
    let (mut s, main, _) = scene();
    let from = source(&mut s, kind::COMP, &[Thing::Comp(main)]);
    let [first, second] = [s.add(kind::NAME), s.add(kind::NAME)];
    let (crop, encode, folder) = (s.add(kind::CROP), s.add(kind::ENCODE), s.add(kind::FILE));
    chain(&mut s, &[from, encode, folder]);
    assert_eq!(names(&s, 1), ["Main"]);
    rules(&mut s, first, &[("original", &[]), ("tag", &[("tag", "size")]), ("delimiter", &[])]);
    chain(&mut s, &[from, first, crop, encode, second, folder]);
    assert_eq!(
        names(&s, 1),
        ["Main_608x1080"],
        "a tag is about the film as it ends, and a new Name goes on from the first"
    );
    rules(&mut s, second, &[("previous", &[]), ("text", &[("words", "web")]), ("delimiter", &[]), ("version", &[])]);
    assert_eq!(names(&s, 7), ["Main_608x1080_webv007"]);
    rules(
        &mut s,
        second,
        &[
            ("previous", &[]),
            ("replace", &[("find", "x"), ("with", " by ")]),
            ("remove", &[("remove", "first")]),
            ("case", &[("case", "upper")]),
            ("text", &[("words", "!")]),
            ("tag", &[("tag", "shape")]),
            ("delimiter", &[("between", "-")]),
        ],
    );
    assert_eq!(names(&s, 1), ["AIN_608 BY 1080-!-9x16"]);
    rules(
        &mut s,
        folder,
        &[
            ("date", &[]),
            ("tag", &[("tag", "format")]),
            ("tag", &[("tag", "workflow")]),
            ("case", &[("case", "lower")]),
        ],
    );
    rules(&mut s, second, &[]);
    assert_eq!(names(&s, 1), ["2026-12-26/prores422hq/social/"], "each its own folder, and no rules give no name");
    s.edit(|e| {
        e.item(second)?.enabled = false;
        Ok(())
    });
    assert_eq!(names(&s, 1), ["2026-12-26/prores422hq/social/Main_608x1080"]);
    let project = s.store.project();
    let film = &films(&s)[0];
    let way = project.film_facts(film).unwrap().way;
    assert!(!Flat::of_film(project, film).unwrap().counts_versions(&film.output, &way));
}

/// A Comps node, and a group with the rest of the chain in it.
fn workflow(s: &mut Scene, comp: CompId) -> (ItemId, ItemId, GraphId, [ItemId; 3]) {
    let from = source(s, kind::COMP, &[Thing::Comp(comp)]);
    let (name, encode, folder) = (s.add(kind::NAME), s.add(kind::ENCODE), s.add(kind::FILE));
    chain(s, &[from, name, encode, folder]);
    let files = s.graph;
    let group = s.edit(|e| e.make_group(files, &[name, encode, folder].into(), Name::own("Social"), &|_| 188.0));
    let inner = s.store.project().graph_of(s.store.project().item(group).unwrap()).unwrap();
    (from, group, inner, [name, encode, folder])
}

#[test]
fn a_whole_chain_can_be_a_group_that_shows_its_own_values() {
    let (mut s, main, layers) = scene();
    let (from, group, inner, [name, encode, folder]) = workflow(&mut s, main);
    let project = s.store.project();
    let home = project.graph(inner).unwrap();
    assert!(home.makes_files && home.is_group() && home.outputs.as_ref().unwrap().is_empty());
    let film = films(&s).remove(0);
    assert_eq!((film.output.node, &*film.output.path), (folder, &[group][..]));
    assert_eq!(facts(&s)[0].lead, Lead::Comp(main));
    assert!(s.try_edit(|e| e.add_group_node(layers, inner, [0.0; 2])).is_err(), "not on a layer");

    // How it is packed, where it goes and a word of its name are set from outside.
    let start =
        s.store.project().graph(inner).unwrap().nodes().iter().find(|n| n.kind.as_str() == kind::IN).unwrap().id;
    let expose = |s: &mut Scene, node: ItemId, key: &str| {
        let to = Socket::new(node, key);
        s.edit(|e| {
            let input = e.input_for(inner, &to)?;
            e.link(inner, &Socket::new(start, input.as_str()), &to)?;
            Ok(input)
        })
    };
    let (kind, place) = (expose(&mut s, encode, "film_kind"), expose(&mut s, folder, "file_folder"));
    let word = s.edit(|e| {
        let line = e.add_line(inner, name, app_project::graph::Flow::Any, None)?;
        Ok(of_line(&line, "words"))
    });
    let word = expose(&mut s, name, &word);
    s.set(group, kind.as_str(), Value::choice("av1"));
    s.set(group, word.as_str(), Value::Text("_client".into()));
    s.set(group, place.as_str(), Value::Text("D:/Films".into()));
    assert_eq!(&*facts(&s)[0].kind, "av1");
    assert_eq!(names(&s, 1), ["Main_client"]);
    let project = s.store.project();
    let film = films(&s).remove(0);
    assert_eq!(
        Flat::of_film(project, &film).unwrap().setting(&film.output, "file_folder"),
        Some(Value::Text("D:/Films".into()))
    );
    let spec = project.spec(&app_project::Address::new(Thing::Item(group), place.as_str())).unwrap();
    assert_eq!(spec.control(), app_project::schema::Control::Folder);
    // Only what is such a value itself can set one, and it has no keys.
    let number = s.edit(|e| e.add_node(inner, "value", [0.0; 2]));
    let to = Socket::new(encode, "film_quality");
    assert!(s.try_edit(|e| e.link(inner, &Socket::new(number, OUT), &to)).is_err());
    assert!(!s.store.project().spec(&app_project::Address::new(Thing::Item(group), kind.as_str())).unwrap().keyable);

    // The same workflow once more, with other values.
    let files = s.graph;
    let other = s.edit(|e| e.add_group_node(files, inner, [0.0, 400.0]));
    let port = s.store.project().graph(inner).unwrap().inputs[0].key.clone();
    s.wire((from, OUT), (other, port.as_str()));
    let kinds: Vec<_> = facts(&s).iter().map(|f| f.kind.to_string()).collect();
    assert_eq!(kinds, ["av1", "prores_422_hq"], "from the top of the canvas down");
    s.edit(|e| e.item(other).map(|i| i.enabled = false));
    let is_on: Vec<_> = films(&s).iter().map(|f| s.store.project().is_output_on(&f.output)).collect();
    assert_eq!(is_on, [true, false]);

    // Taken apart, what was set outside is what the nodes have themselves.
    s.edit(|e| e.remove(&[Thing::Item(other)], Frame(0)));
    s.edit(|e| e.ungroup(files, group));
    assert_eq!((&*facts(&s)[0].kind, names(&s, 1)), ("av1", vec!["Main_client".to_owned()]));
}

#[test]
fn an_ordinary_group_becomes_one_for_files_when_it_is_only_used_there() {
    let (mut s, _, layers) = scene();
    let (blur, files) = (s.add("gaussian_blur"), s.graph);
    let group = s.edit(|e| e.make_group(files, &[blur].into(), Name::own("Soft"), &|_| 188.0));
    let inner = s.store.project().graph_of(s.store.project().item(group).unwrap()).unwrap();
    assert!(!s.store.project().graph(inner).unwrap().makes_files, "it can be used on layers too");
    let on_layer = s.edit(|e| e.add_group_node(layers, inner, [0.0; 2]));
    assert!(s.try_edit(|e| e.add_node(inner, kind::CROP, [0.0; 2])).is_err());
    s.edit(|e| e.remove(&[Thing::Item(on_layer)], Frame(0)));
    s.edit(|e| e.add_node(inner, kind::CROP, [0.0; 2]));
    assert!(s.store.project().graph(inner).unwrap().makes_files);
}

#[test]
fn what_is_linked_is_locked_until_it_is_his_own_and_a_new_version_keeps_his_values() {
    let (mut s, main, _) = scene();
    let (_, group, inner, [_, encode, _]) = workflow(&mut s, main);
    let start =
        s.store.project().graph(inner).unwrap().nodes().iter().find(|n| n.kind.as_str() == kind::IN).unwrap().id;
    let kind = s.edit(|e| {
        let to = Socket::new(encode, "film_kind");
        let input = e.input_for(inner, &to)?;
        e.link(inner, &Socket::new(start, input.as_str()), &to)?;
        Ok(input)
    });
    let kept = s.store.project().clone();
    let link = |version: &str| AssetLink { number: "a".into(), linked: true, version: version.into() };
    // In another project, or this one: a copy that follows the library.
    let files = s.graph;
    let Thing::Graph(linked) = s.edit(|e| e.bring_asset(&kept, Thing::Graph(inner), link("1"))) else {
        panic!("a graph")
    };
    let user = s.edit(|e| {
        e.remove(&[Thing::Item(group)], Frame(0))?;
        e.add_group_node(files, linked, [0.0; 2])
    });
    s.set(user, kind.as_str(), Value::choice("hevc"));
    let node = s.store.project().graph(linked).unwrap().nodes()[0].id;
    assert_eq!(s.try_edit(|e| e.item(node).map(|i| i.enabled = false)), Err(EditError::Linked));
    assert_eq!(s.try_edit(|e| e.add_node(linked, "blend", [0.0; 2])), Err(EditError::Linked));

    // The original gets another node, and is kept again.
    s.edit(|e| e.add_node(inner, "gaussian_blur", [0.0; 2]));
    let newer = s.store.project().clone();
    s.edit(|e| e.update_asset(Thing::Graph(linked), &newer, Thing::Graph(inner), link("2")));
    let project = s.store.project();
    let home = project.graph(linked).unwrap();
    assert!(home.nodes().iter().any(|n| n.kind.as_str() == "gaussian_blur"));
    assert_eq!(home.asset, Some(link("2")));
    assert_eq!(project.params(Thing::Item(user)).unwrap().get(kind.as_str()).unwrap().base, Value::choice("hevc"));
    let node = home.nodes()[0].id;
    s.edit(|e| e.link_asset(Thing::Graph(linked), false));
    s.edit(|e| e.item(node).map(|i| i.enabled = false));
    s.store.undo();
    s.store.undo();
    assert!(s.store.project().graph(linked).unwrap().asset.as_ref().unwrap().linked);
}

#[test]
fn a_graph_that_stands_alone_asks_for_nothing() {
    let (mut s, _, _) = scene();
    let (value, encode, resize) = (s.add("value"), s.add(kind::ENCODE), s.add(kind::RESIZE));
    own(&mut s, encode, "film_range");
    assert!(s.try_wire((value, OUT), (encode, "range_first")).is_err());
    assert!(s.try_wire((value, OUT), (resize, "canvas_size")).is_err());
    let files = s.graph;
    let input = app_project::graph::GraphInput::picture(Name::own("In"));
    assert!(s.try_edit(|e| e.add_input(files, input)).is_err());
}

#[test]
fn a_copy_of_the_graph_makes_files_too() {
    let (mut s, main, _) = scene();
    let from = source(&mut s, kind::COMP, &[Thing::Comp(main)]);
    let (encode, folder) = (s.add(kind::ENCODE), s.add(kind::FILE));
    chain(&mut s, &[from, encode, folder]);
    let files = s.graph;
    s.graph = s.edit(|e| {
        let from = e.project().clone();
        e.copy_graph(&from, files, Name::own("Again"))
    });
    assert!(s.home().makes_files);
    assert_eq!(facts(&s)[0].lead, Lead::Comp(main));
}

#[test]
fn a_frame_behind_a_resize_is_found_on_the_comp() {
    let (mut s, main, _) = scene();
    let from = source(&mut s, kind::COMP, &[Thing::Comp(main)]);
    let (resize, crop) = (s.add(kind::RESIZE), s.add(kind::CROP));
    let (encode, folder) = (s.add(kind::ENCODE), s.add(kind::FILE));
    chain(&mut s, &[from, resize, crop, encode, folder]);
    // Half the size, on a canvas with room above and below it.
    s.set(resize, "canvas_size", Value::Pair([960.0, 960.0]));
    own(&mut s, crop, "crop_shape");
    s.set(crop, "canvas_size", Value::Pair([480.0, 960.0]));
    let (project, film) = (s.store.project(), films(&s).remove(0));
    let spot = project.film_facts(&film).unwrap().way.into_iter().find(|n| n.node == crop).unwrap();
    let seen = Flat::of_film(project, &film).unwrap().framing(&spot).unwrap();
    assert_eq!(seen.picture, [0.0, -420.0, 1920.0, 1500.0]);
    assert_eq!(seen.frame, [480.0, -420.0, 1440.0, 1500.0]);
}
