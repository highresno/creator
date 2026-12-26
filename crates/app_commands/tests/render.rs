//! Render without a window: comps and files in, Output folders, and the line of films.

#![cfg(test)]

use app_commands::assets::SaveAs;
use app_commands::keys::Panel;
use app_commands::nodes::{Offer, OfferOf};
use app_commands::render::{Planned, packing};
use app_commands::{App, ExportProgress, FileRequest, Registry};
use app_media::{FilmColor, FilmKind, Squeeze};
use app_project::graph::{Clock, FilmId, IN, OUT, Socket, kind, of_line};
use app_project::{Address, CompId, ItemId, MediaFacts, MediaKind, Thing, Value};
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};

/// The open comp in Render with an Output folder, that is picked.
fn scene() -> App {
    let mut app = App::default();
    app.export.choice.folder = Some(PathBuf::from("films"));
    for id in ["layer.new_solid", "render.add_comp"] {
        run(&mut app, id);
    }
    app.enter_panel(Some(Panel::Render));
    app
}

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn set(app: &mut App, node: ItemId, key: &str, value: Value) {
    let at = Address::new(Thing::Item(node), key);
    app.store.edit("set", app.place(), |e| e.change_value(&at, Frame(0), &value, false)).unwrap();
}

/// The first node of a kind in the open graph.
fn node(app: &App, kind: &str) -> ItemId {
    app.open_graph().unwrap().nodes().iter().find(|n| n.kind.as_str() == kind).unwrap().id
}

fn films(app: &App) -> Vec<FilmId> {
    app.planned().iter().map(|p| p.film.clone()).collect()
}

fn paths(app: &App) -> Vec<String> {
    app.planned().iter().map(|p| p.path.to_string_lossy().replace('\\', "/")).collect()
}

fn names(app: &App) -> Vec<String> {
    app.films.all().iter().map(app_commands::render::Film::file_name).collect()
}

/// Another comp, called this, as a line in the same source.
fn send_comp(app: &mut App, name: &str) -> CompId {
    run(app, "comp.new");
    let comp = app.session.comp.unwrap();
    app.store.edit("name", app.place(), |e| e.rename(Thing::Comp(comp), name)).unwrap();
    run(app, "render.add_comp");
    app.enter_panel(Some(Panel::Render));
    comp
}

/// A rule at the end of a node, and the key of its line.
fn rule(app: &mut App, node: ItemId, kind: &str, parts: &[(&str, Value)]) -> String {
    app.add_menu_lines(&[node]).unwrap();
    let line = app.open_graph().unwrap().list(node).last().unwrap().key.clone();
    set(app, node, line.as_str(), Value::choice(kind));
    for (part, value) in parts {
        set(app, node, &of_line(&line, part), value.clone());
    }
    line.as_str().to_owned()
}

fn text(words: &str) -> Value {
    Value::Text(words.into())
}

#[test]
fn comps_that_are_sent_become_lines_of_one_source_and_a_film_each() {
    let mut app = scene();
    let first = films(&app);
    assert_eq!((first.len(), app.picked_films()), (1, first.clone()));
    let comp = app.session.comp.unwrap();
    let lead = |app: &App, n: usize| app.planned()[n].facts.as_ref().unwrap().lead.comp().unwrap();
    assert_eq!(lead(&app, 0), comp);
    // Once more it is only shown.
    let before = app.store.project().clone();
    run(&mut app, "render.add_comp");
    assert!(app.store.project().same_content(&before));
    // Two that are picked in Media go in together, in one step.
    let more: Vec<CompId> = (0..2)
        .map(|_| {
            run(&mut app, "comp.new");
            app.session.comp.unwrap()
        })
        .collect();
    app.enter_panel(Some(Panel::Media));
    app.session.media.pick(more.iter().map(|c| Thing::Comp(*c)));
    run(&mut app, "render.add_comp");
    app.enter_panel(Some(Panel::Render));
    let count = |app: &App| app.open_graph().unwrap().nodes().len();
    assert_eq!((films(&app).len(), count(&app)), (3, 3), "the same three nodes");
    assert!(lead(&app, 0) == comp && (1..3).all(|n| more.contains(&lead(&app, n))));
    assert_eq!(app.picked_films().len(), 3, "he picked the source: all that comes from it is meant");
    run(&mut app, "edit.undo");
    assert_eq!(films(&app), first);
}

#[test]
fn a_file_goes_into_a_media_node_and_is_called_what_it_is_called() {
    let mut app = scene();
    let facts = MediaFacts {
        kind: MediaKind::Video,
        size: [1920, 1080],
        fps: Some(Fps::FPS_25),
        seconds: 2.0,
        has_sound: false,
    };
    let media = app.store.edit("file", app.place(), |e| Ok(e.add_media("A001.mov", "D:/A001.mov", facts))).unwrap();
    app.enter_panel(Some(Panel::Media));
    app.session.media.pick([Thing::Media(media)]);
    run(&mut app, "render.add_comp");
    app.enter_panel(Some(Panel::Render));
    let encode = app.open_graph().unwrap().nodes().iter().rfind(|n| n.kind.as_str() == kind::ENCODE).unwrap().id;
    set(&mut app, encode, "film_kind", Value::choice("hevc"));
    assert_eq!(paths(&app)[1], "films/A001.mp4");
    // It is made from a comp with the file in it.
    run(&mut app, "render.start_all");
    let film = &app.films.all()[1];
    let facts = film.to_make().film_facts(&film.id).unwrap();
    assert!(facts.lead.comp().is_some() && film.project.film_facts(&film.id).unwrap().lead.comp().is_none());
    assert_eq!(facts.timing().frames(), 50);
}

#[test]
fn nodes_and_render_do_not_see_each_others_graphs() {
    let mut app = scene();
    let graph = app.shown_graph().unwrap();
    assert!(app.offers(None).iter().any(|o| o.of == OfferOf::Kind(kind::FILE)));
    app.enter_panel(Some(Panel::Nodes));
    assert!(app.shown_graph().is_none(), "a layer without nodes");
    // The first graph for a layer is made as if there were none.
    run(&mut app, "effect.effect_nodes");
    let layers = app.shown_graph().unwrap();
    assert_ne!(layers.graph, graph.graph);
    assert!(layers.effect.is_some());
    let offers = app.offers(None);
    let is_for_files = |o: &Offer| match &o.of {
        OfferOf::Kind(kind) => kind::is_for_files(kind),
        OfferOf::Group(id) => *id == graph.graph,
        _ => false,
    };
    assert!(!offers.iter().any(is_for_files));
    app.enter_panel(Some(Panel::Render));
    assert_eq!(app.shown_graph().unwrap(), graph);
    assert!(!app.offers(None).iter().any(|o| o.of == OfferOf::Kind(kind::IN)));
    // A node goes from one to the other, but not what has no meaning there.
    app.enter_panel(Some(Panel::Nodes));
    run(&mut app, "nodes.add_gaussian_blur");
    run(&mut app, "nodes.select_all");
    run(&mut app, "nodes.copy");
    app.enter_panel(Some(Panel::Render));
    run(&mut app, "nodes.paste");
    let kinds: Vec<_> = app.open_graph().unwrap().nodes().iter().map(|n| n.kind.as_str().to_owned()).collect();
    assert_eq!(kinds, [kind::COMP, kind::ENCODE, kind::FILE, "gaussian_blur"]);
}

#[test]
fn an_older_film_is_never_written_over_unless_the_output_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = scene();
    app.export.choice.folder = Some(folder.path().to_path_buf());
    let output = node(&app, kind::FILE);
    let Planned { path: wanted, replace, .. } = app.planned()[0].clone();
    assert!(!replace && wanted.starts_with(folder.path()));
    std::fs::write(&wanted, "a film").unwrap();
    run(&mut app, "render.start_all");
    let made = app.films.all()[0].path.clone();
    let stem = wanted.file_stem().unwrap().to_string_lossy().into_owned();
    assert_eq!(made, folder.path().join(format!("{stem}_v002.mov")));
    assert!(!app.films.all()[0].replace);
    run(&mut app, "render.cancel");
    set(&mut app, output, "if_file_exists", Value::choice("replace"));
    // Two Output folders with the same name: the second one never takes the film the first one makes.
    app.pick_nodes([output]);
    run(&mut app, "nodes.duplicate");
    let is_twin = |n: &&app_project::Item| n.kind.as_str() == kind::FILE && n.id != output;
    let twin = app.open_graph().unwrap().nodes().iter().find(is_twin).unwrap().id;
    let (graph, from) = (app.shown_graph().unwrap().graph, Socket::new(node(&app, kind::ENCODE), OUT));
    app.store.edit("wire", app.place(), |e| e.link(graph, &from, &Socket::new(twin, IN))).unwrap();
    run(&mut app, "render.start_all");
    let films = app.films.all();
    assert_eq!((films[0].path.clone(), films[0].replace), (wanted, true));
    assert!(films[1].path != films[0].path && !films[1].replace);
}

#[test]
fn a_version_rule_takes_the_lowest_number_that_is_free() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = scene();
    app.export.choice.folder = Some(folder.path().to_path_buf());
    let (output, encode) = (node(&app, kind::FILE), node(&app, kind::ENCODE));
    app.pick_nodes([encode]);
    run(&mut app, "nodes.add_film_name");
    let name = node(&app, kind::NAME);
    rule(&mut app, name, "version", &[("before", text("_v")), ("digits", Value::Number(2.0))]);
    rule(&mut app, output, "version", &[]);
    let shown = |app: &App| app.planned()[0].shown.to_string_lossy().replace('\\', "/");
    let first = shown(&app);
    assert!(first.starts_with("v001/") && first.ends_with("_v01.mov"), "{first}");
    std::fs::create_dir_all(folder.path().join("v001")).unwrap();
    std::fs::write(folder.path().join(&first), "a film").unwrap();
    run(&mut app, "render.start_all");
    let made = app.films.all()[0].path.clone();
    assert_eq!(made, folder.path().join(first.replace("v001", "v002").replace("_v01", "_v02")));
    run(&mut app, "render.cancel");
    // He wants the newest one new.
    set(&mut app, output, "if_file_exists", Value::choice("replace"));
    run(&mut app, "render.start_all");
    let film = &app.films.all()[0];
    assert_eq!((film.path.clone(), film.replace), (folder.path().join(&first), true));
}

#[test]
fn names_and_subfolders_are_worked_out_for_each_film() {
    let mut app = scene();
    app.clock = Clock { year: 2026, month: 12, day: 26, hour: 9, minute: 0 };
    send_comp(&mut app, "Title 2");
    let (output, encode) = (node(&app, kind::FILE), node(&app, kind::ENCODE));
    app.pick_nodes([encode]);
    run(&mut app, "nodes.add_film_name");
    let name = node(&app, kind::NAME);
    rule(&mut app, name, "text", &[("words", text("_final"))]);
    rule(&mut app, output, "date", &[]);
    rule(&mut app, output, "original", &[]);
    let paths = paths(&app);
    assert_eq!(paths[1], "films/2026-12-26/Title 2/Title 2_final.mov");
    assert!(paths[0].starts_with("films/2026-12-26/") && paths[0].ends_with("_final.mov"), "{paths:?}");
    let spot = app.shown_graph().unwrap().spot(name);
    assert!(app.name_at(&spot).unwrap().ends_with("_final"));
    // The second rule goes first.
    let line = app.open_graph().unwrap().list(name)[1].key.clone();
    app.move_line(&app_commands::nodes::Line::Of(name, line), -1).unwrap();
    assert_eq!(app.planned()[1].shown, Path::new("2026-12-26").join("Title 2").join("_finalTitle 2.mov"));
}

#[test]
fn several_outputs_share_a_folder() {
    let mut app = scene();
    let first = node(&app, kind::FILE);
    app.pick_nodes([first]);
    run(&mut app, "nodes.duplicate");
    let all: Vec<ItemId> =
        app.open_graph().unwrap().nodes().iter().filter(|n| n.kind.as_str() == kind::FILE).map(|n| n.id).collect();
    let (graph, from) = (app.shown_graph().unwrap().graph, Socket::new(node(&app, kind::ENCODE), OUT));
    app.store.edit("wire", app.place(), |e| e.link(graph, &from, &Socket::new(all[1], IN))).unwrap();
    app.pick_nodes(all.iter().copied());
    run(&mut app, "render.choose_place");
    assert_eq!(app.file_requests.last(), Some(&FileRequest::ChooseFolder));
    app.put_folder(Path::new("there")).unwrap();
    assert!(app.planned().iter().all(|p| p.path.starts_with("there")));
    app.pick_nodes([all[1]]);
    run(&mut app, "render.choose_place");
    app.put_folder(Path::new("else")).unwrap();
    let starts = |app: &App, words: &str| app.planned().iter().filter(|p| p.path.starts_with(words)).count();
    assert_eq!((starts(&app, "there"), starts(&app, "else")), (1, 1));
    // The folder gets another name on the disk. That is no step, and what he goes back to knows it too.
    app.store.files_moved(|path| path.strip_prefix("there").map(|rest| format!("moved{rest}")));
    assert_eq!(starts(&app, "moved"), 1);
    app.store.undo();
    assert_eq!(starts(&app, "moved"), 2);
}

#[test]
fn what_he_does_after_he_asked_is_not_in_the_film() {
    let mut app = scene();
    run(&mut app, "render.start_picked");
    let asked = app.store.project().clone();
    run(&mut app, "layer.new_solid");
    assert!(app.films.all()[0].project.same_content(&asked));
    // Another project does not end it, and has nothing to do with it.
    let film = films(&app)[0].clone();
    app.take_project(app_project::Store::default());
    assert!(app.films.is_working() && app.films.of(&film).is_none());
}

#[test]
fn a_film_that_waits_is_taken_out_of_the_line() {
    let mut app = scene();
    send_comp(&mut app, "Two");
    run(&mut app, "render.start_all");
    assert_eq!(names(&app).len(), 2);
    assert!(app.is_making_films());
    app.films.begin(0);
    app.stop_film(1);
    assert_eq!(names(&app).len(), 1);
    app.pick_nodes([]);
    run(&mut app, "render.cancel");
    assert_eq!(app.films.all()[0].progress, ExportProgress::Stopping, "the one being made is asked to stop");
    assert!(app.is_making_films(), "until it has");
}

#[test]
fn an_output_that_is_off_or_has_no_comp_is_left_out() {
    let mut app = scene();
    let registry = Registry::default();
    run(&mut app, "nodes.mute");
    assert!(registry.why_not("render.start_all", &app).is_some());
    assert!(registry.why_not("render.start_picked", &app).is_none(), "he asks for just this one");
    app.pick_nodes([]);
    run(&mut app, "nodes.add_file_output");
    assert!(registry.why_not("render.start_picked", &app).is_some(), "nothing comes to it");
    assert!(registry.why_not("render.start_all", &app).is_some());
}

#[test]
fn an_encode_says_how_a_film_is_packed_and_hdr_is_never_chosen_for_him() {
    let mut app = scene();
    let (film, encode) = (films(&app)[0].clone(), node(&app, kind::ENCODE));
    let now = |app: &App| packing(app.store.project(), &film).unwrap().1;
    let first = now(&app);
    assert_eq!(
        (first.kind, first.alpha, first.color, first.sound),
        (FilmKind::Prores422Hq, false, FilmColor::Rec709, true)
    );
    set(&mut app, encode, "film_kind", Value::choice("prores_4444"));
    set(&mut app, encode, "color_profile", Value::choice("rec2100_pq"));
    set(&mut app, encode, "film_sound", Value::Bool(false));
    let then = now(&app);
    assert_eq!(
        (then.kind, then.alpha, then.color, then.sound),
        (FilmKind::Prores4444, true, FilmColor::Rec2100Pq, false)
    );
    set(&mut app, encode, "film_kind", Value::choice("av1"));
    set(&mut app, encode, "film_quality", Value::Number(60.0));
    assert_eq!((now(&app).squeeze, now(&app).deep, now(&app).alpha), (Squeeze::Quality(60), true, false));
    set(&mut app, encode, "bitrate_mode", Value::choice("fixed"));
    set(&mut app, encode, "bitrate", Value::Number(12.0));
    set(&mut app, encode, "film_depth", Value::choice("8"));
    assert_eq!((now(&app).squeeze, now(&app).deep), (Squeeze::Bits(12_000_000), false));
}

#[test]
fn comps_let_go_over_render_become_one_node_and_over_nodes_they_do_nothing() {
    let mut app = scene();
    let comp = Thing::Comp(app.session.comp.unwrap());
    run(&mut app, "comp.new");
    let other = Thing::Comp(app.session.comp.unwrap());
    app.enter_panel(Some(Panel::Render));
    app.pick_nodes([]);
    app.add_media_nodes(&[comp, other], [400.0, 300.0]).unwrap();
    let picked = app.picked_nodes();
    assert_eq!((picked.len(), picked[0].kind.as_str()), (1, kind::COMP));
    let source = picked[0].id;
    let lines = app.open_graph().unwrap().list(source).len();
    assert_eq!(lines, 2);
    app.add_to_source(source, &[comp]).unwrap();
    assert_eq!(app.open_graph().unwrap().list(source).len(), 3);
    app.enter_panel(Some(Panel::Nodes));
    assert!(app.for_nodes(&[comp]).is_empty());
}

/// Into the library, as something new or `over` what it is from.
fn keep(app: &mut App, over: bool) {
    let sources = app.to_save().unwrap();
    app.save_assets(&sources, &SaveAs { over, ..SaveAs::default() }).unwrap();
}

/// The chain after the comps as a group in the library, called "Reels".
fn with_a_workflow() -> App {
    let mut app = scene();
    let (encode, output) = (node(&app, kind::ENCODE), node(&app, kind::FILE));
    app.pick_nodes([encode, output]);
    run(&mut app, "nodes.group");
    keep(&mut app, false);
    app
}

#[test]
fn a_workflow_is_kept_and_used_linked_or_as_his_own() {
    let mut app = with_a_workflow();
    let registry = Registry::default();
    assert_eq!(films(&app).len(), 1, "the film comes out of the group");
    assert_eq!(app.picked_films().len(), 1);
    assert_eq!(app.library.iter().count(), 1);
    keep(&mut app, true);
    assert_eq!(app.library.iter().next().unwrap().1.about.versions.len(), 1, "nothing is new");

    // Another project.
    let library = app.library.clone();
    let mut there = scene();
    there.library = library;
    let offers: Vec<Offer> = there.offers(None).into_iter().filter(|o| matches!(o.of, OfferOf::Library(_))).collect();
    assert_eq!(offers.len(), 1);
    there.pick_nodes([node(&there, kind::COMP)]);
    there.add_to_graph(offers[0].what.clone(), None).unwrap();
    let group = there.picked_nodes()[0].id;
    let graph = there.store.project().graph_of(there.store.project().item(group).unwrap()).unwrap();
    assert!(there.is_locked_graph(graph));
    there.enter_group(group);
    let encode = node(&there, kind::ENCODE);
    there.pick_nodes([encode]);
    assert!(registry.why_not("nodes.delete", &there).is_some(), "it is as the library has it");
    there.leave_group(0);

    // What he changes in the first project is marked in the other, and comes when he asks.
    let encode = {
        let group = app.picked_nodes()[0].id;
        app.enter_group(group);
        node(&app, kind::ENCODE)
    };
    set(&mut app, encode, "film_kind", Value::choice("hevc"));
    keep(&mut app, true);
    there.library = app.library.clone();
    assert_eq!(there.outdated(), [Thing::Graph(graph)]);
    let kind = |app: &App| packing(app.store.project(), &app.films_of(group)[0].film).unwrap().1.kind;
    assert_eq!(kind(&there), FilmKind::Prores422Hq);
    run(&mut there, "asset.update_all");
    assert_eq!(kind(&there), FilmKind::Hevc);
    assert!(there.outdated().is_empty());
    run(&mut there, "edit.undo");
    assert_eq!((kind(&there), there.outdated().len()), (FilmKind::Prores422Hq, 1));

    // As his own it can be changed, and is kept as something new.
    there.pick_nodes([group]);
    run(&mut there, "asset.make_own");
    assert!(!there.is_locked_graph(graph) && there.outdated().is_empty());
    let spot = there.films_of(group)[0].facts.clone().unwrap().encode;
    set(&mut there, spot.node, "film_kind", Value::choice("av1"));
    keep(&mut there, false);
    assert_eq!(there.library.iter().count(), 2);
}

#[test]
fn a_workflow_can_ask_for_its_main_folder_and_has_one_to_begin_with() {
    let mut app = with_a_workflow();
    let group = app.picked_nodes()[0].id;
    app.enter_group(group);
    let output = node(&app, kind::FILE);
    app.session.pointed.value = Some(Address::new(Thing::Item(output), "file_folder"));
    run(&mut app, "nodes.expose");
    let input = app.open_graph().unwrap().inputs.last().unwrap().key.clone();
    app.choose_default_folder(input.clone());
    app.put_folder(Path::new("usual")).unwrap();
    app.leave_group(0);
    // Somebody who takes it from now on begins there, and chooses another as he does on an Output folder.
    let graph = app.store.project().graph_of(app.store.project().item(group).unwrap()).unwrap();
    let new = app.store.edit("add", app.place(), |e| {
        let home = e.project().graphs().find(|g| g.node(group).is_some()).unwrap().id;
        e.add_group_node(home, graph, [0.0, 600.0])
    });
    let value = |app: &App, node: ItemId| {
        let at = Address::new(Thing::Item(node), input.as_str());
        let value = app.store.project().value(&at, Frame(0));
        if let Some(Value::Text(folder)) = value { folder.to_string() } else { panic!("{value:?}") }
    };
    assert_eq!(value(&app, new.unwrap()), "usual");
    app.pick_nodes([group]);
    run(&mut app, "render.choose_place");
    app.put_folder(Path::new("mine")).unwrap();
    assert_eq!(value(&app, group), "mine");
    assert!(app.planned().iter().any(|p| p.path.starts_with("mine")), "{:?}", paths(&app));
    // It is still the same folder when it gets another name on the disk.
    app.store.files_moved(|path| ["mine", "usual"].contains(&path).then(|| format!("on_{path}")));
    assert_eq!(value(&app, group), "on_mine");
    assert_eq!(
        app.store.project().graph(graph).unwrap().inputs.last().unwrap().default,
        Value::Text("on_usual".into())
    );
}
