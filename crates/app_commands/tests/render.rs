//! Render without a window: comps in, Outputs, and the line of films.

#![cfg(test)]

use app_commands::keys::Panel;
use app_commands::render::packing;
use app_commands::{App, ExportProgress, FileRequest, Registry};
use app_media::{FilmColor, FilmKind};
use app_project::graph::kind;
use app_project::{Address, CompId, ItemId, Thing, Value};
use app_time::Frame;
use std::path::{Path, PathBuf};

/// The open comp in Render with an Output, that is picked.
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

fn names(app: &App) -> Vec<String> {
    app.films.all().iter().map(app_commands::render::Film::file_name).collect()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_comp_that_is_sent_gets_an_output_of_its_own() {
    let mut app = scene();
    let first = app.outputs();
    assert_eq!(first.len(), 1);
    assert_eq!(app.picked_outputs(), first);
    let comp = app.session.comp.unwrap();
    assert_eq!(app.store.project().film_facts(first[0]).unwrap().lead, comp);
    // Once more it is only shown.
    let before = app.store.project().clone();
    run(&mut app, "render.add_comp");
    assert!(app.store.project().same_content(&before));
    // Two that are picked in Media go in together, below, in one step.
    let more: Vec<CompId> = (0..2)
        .map(|_| {
            run(&mut app, "comp.new");
            app.session.comp.unwrap()
        })
        .collect();
    app.enter_panel(Some(Panel::Media));
    app.session.media.pick(more.iter().map(|c| Thing::Comp(*c)));
    run(&mut app, "render.add_comp");
    assert_eq!((app.outputs().len(), app.picked_outputs().len()), (3, 2));
    let leads: Vec<_> = app.outputs().iter().map(|o| app.store.project().film_facts(*o).unwrap().lead).collect();
    assert!(leads[0] == comp && more.iter().all(|c| leads.contains(c)));
    run(&mut app, "edit.undo");
    assert_eq!(app.outputs(), first);
}

#[test]
fn nodes_and_render_do_not_see_each_others_graphs() {
    let mut app = scene();
    let films = app.shown_graph().unwrap();
    assert!(app.offers(None).iter().any(|o| o.of == app_commands::nodes::OfferOf::Kind(kind::FILE)));
    app.enter_panel(Some(Panel::Nodes));
    assert!(app.shown_graph().is_none(), "a layer without nodes");
    // The first graph for a layer is made as if there were none.
    run(&mut app, "effect.effect_nodes");
    let layers = app.shown_graph().unwrap();
    assert_ne!(layers.graph, films.graph);
    assert!(layers.effect.is_some());
    let offers = app.offers(None);
    let is_for_files = |o: &app_commands::nodes::Offer| match &o.of {
        app_commands::nodes::OfferOf::Kind(kind) => kind::is_for_files(kind),
        app_commands::nodes::OfferOf::Group(graph) => *graph == films.graph,
        _ => false,
    };
    assert!(!offers.iter().any(is_for_files));
    app.enter_panel(Some(Panel::Render));
    assert_eq!(app.shown_graph().unwrap(), films);
    assert!(!app.offers(None).iter().any(|o| o.of == app_commands::nodes::OfferOf::Kind(kind::IN)));
    // A node goes from one to the other, but not what has no meaning there.
    app.enter_panel(Some(Panel::Nodes));
    run(&mut app, "nodes.add_gaussian_blur");
    run(&mut app, "nodes.select_all");
    run(&mut app, "nodes.copy");
    app.enter_panel(Some(Panel::Render));
    run(&mut app, "nodes.paste");
    let kinds: Vec<_> = app.open_graph().unwrap().nodes().iter().map(|n| n.kind.as_str().to_owned()).collect();
    assert_eq!(kinds, [kind::COMP, kind::FILE, "gaussian_blur"]);
}

#[test]
fn an_older_film_is_never_written_over_unless_the_output_says_so() {
    let folder = folder("render_versions");
    let mut app = scene();
    app.export.choice.folder = Some(folder.clone());
    let output = app.outputs()[0];
    let (wanted, replace) = app.film_place(output).unwrap();
    assert!(!replace && wanted.starts_with(&folder));
    std::fs::write(&wanted, "a film").unwrap();
    run(&mut app, "render.start_all");
    let made = app.films.all()[0].path.clone();
    let stem = wanted.file_stem().unwrap().to_string_lossy().into_owned();
    assert_eq!(made, folder.join(format!("{stem}_v002.mov")));
    assert!(!app.films.all()[0].replace);
    run(&mut app, "render.cancel");
    set(&mut app, output, "if_file_exists", Value::choice("replace"));
    // Two Outputs with the same name: the second one never takes the film the first one makes.
    run(&mut app, "nodes.duplicate");
    let twin = *app.outputs().iter().find(|o| **o != output).unwrap();
    let source = app.open_graph().unwrap().links[0].from.clone();
    let graph = app.shown_graph().unwrap().graph;
    app.store
        .edit("wire", app.place(), |e| e.link(graph, &source, &app_project::graph::Socket::new(twin, "in")))
        .unwrap();
    run(&mut app, "render.start_all");
    let films = app.films.all();
    assert_eq!((films[0].path.clone(), films[0].replace), (wanted, true));
    assert!(films[1].path != films[0].path && !films[1].replace);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn several_outputs_share_a_folder_and_not_a_name() {
    let mut app = scene();
    run(&mut app, "comp.new");
    run(&mut app, "render.add_comp");
    let all = app.outputs();
    app.pick_nodes(all.iter().copied());
    run(&mut app, "render.choose_place");
    assert_eq!(app.file_requests.last(), Some(&FileRequest::ChooseFilmPlace(all[0])));
    let before: Vec<_> = all.iter().map(|o| app.film_place(*o).unwrap().0).collect();
    app.put_film_in(all[0], Path::new("there/New.mov")).unwrap();
    let now: Vec<_> = all.iter().map(|o| app.film_place(*o).unwrap().0).collect();
    assert!(now.iter().zip(&before).all(|(n, b)| n.starts_with("there") && n.file_name() == b.file_name()));
    app.pick_nodes([all[1]]);
    app.put_film_in(all[1], Path::new("there/New.mov")).unwrap();
    assert_eq!(app.film_place(all[1]).unwrap().0, Path::new("there/New.mov"));
    assert_eq!(app.film_place(all[0]).unwrap().0, now[0]);
    // The folder gets another name on the disk. That is no step, and what he goes back to knows it too.
    app.store.files_moved(|path| path.strip_prefix("there").map(|rest| format!("moved{rest}")));
    assert_eq!(app.film_place(all[1]).unwrap().0, Path::new("moved/New.mov"));
    app.store.undo();
    assert!(app.film_place(all[1]).unwrap().0.starts_with("moved"));
}

#[test]
fn what_he_does_after_he_asked_is_not_in_the_film() {
    let mut app = scene();
    run(&mut app, "render.start_picked");
    let asked = app.store.project().clone();
    run(&mut app, "layer.new_solid");
    assert!(app.films.all()[0].project.same_content(&asked));
    // Another project does not end it, and has nothing to do with it.
    let output = app.outputs()[0];
    app.take_project(app_project::Store::default());
    assert!(app.films.is_working() && app.films.of(output).is_none());
}

#[test]
fn a_film_that_waits_is_taken_out_of_the_line() {
    let mut app = scene();
    run(&mut app, "comp.new");
    run(&mut app, "render.add_comp");
    run(&mut app, "render.start_all");
    assert_eq!(names(&app).len(), 2);
    assert!(app.is_making_films());
    app.films.begin(0);
    // The second one is the picked one.
    run(&mut app, "render.cancel");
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
    assert_eq!(app.outputs().len(), 2);
    assert!(registry.why_not("render.start_all", &app).is_some());
}

#[test]
fn an_output_says_how_its_film_is_packed_and_hdr_is_never_chosen_for_him() {
    let mut app = scene();
    let output = app.outputs()[0];
    let now = |app: &App| packing(app.store.project(), output).unwrap();
    let first = now(&app);
    assert_eq!(
        (first.kind, first.alpha, first.color, first.sound),
        (FilmKind::Prores422Hq, false, FilmColor::Rec709, true)
    );
    set(&mut app, output, "film_kind", Value::choice("prores_4444"));
    set(&mut app, output, "color_profile", Value::choice("rec2100_pq"));
    set(&mut app, output, "film_sound", Value::Bool(false));
    let then = now(&app);
    assert_eq!(
        (then.kind, then.alpha, then.color, then.sound),
        (FilmKind::Prores4444, true, FilmColor::Rec2100Pq, false)
    );
}

#[test]
fn comps_let_go_over_render_become_nodes_and_over_nodes_they_do_nothing() {
    let mut app = scene();
    let comp = Thing::Comp(app.session.comp.unwrap());
    app.add_media_nodes(&[comp], [400.0, 300.0]).unwrap();
    let picked: Vec<_> = app.session.parts.iter().copied().collect();
    let project = app.store.project();
    let node = project.item(picked[0]).unwrap();
    assert_eq!((picked.len(), node.kind.as_str()), (1, kind::COMP));
    assert_eq!(node.params.get("comp").unwrap().base, Value::Ref(Some(comp)));
    app.enter_panel(Some(Panel::Nodes));
    assert!(app.for_nodes(&[comp]).is_empty());
}
