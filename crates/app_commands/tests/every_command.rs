//! Runs EVERY command in several projects. One that can run must change something; a grey one must change nothing.
//! A new command is covered by itself. A new kind of state (a mask open, nodes picked) gets a scene here.

#![cfg(test)]

use app_commands::keys::Panel;
use app_commands::{ActsOn, App, LayoutFacts, MediaPlace, Refused, Registry, Typed};
use app_path::{Form, NewShape, add_shape};
use app_project::content::{Contour, Font, Path, PathPoint};
use app_project::{Address, Edit, Family, MediaKind, Name, Project, Thing, Value};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

#[path = "every_command/alone.rs"]
mod alone;
#[path = "every_command/files.rs"]
mod files;
#[path = "every_command/paint.rs"]
mod paint;
use files::{
    add_cutout, add_cutouts, add_cutouts_ahead, add_files, add_film, add_films, add_locked_cutouts, add_nudged_corner,
    add_scenes, add_sounds, add_these, add_timed, add_traces, handed_out, lock_first, pick_time_points,
    point_at_the_jump,
};
use paint::{add_paint, with_paintings};

fn scene(registry: &Registry, commands: &[&str], then: impl Fn(&mut App)) -> App {
    let mut app = App::default();
    for id in commands {
        registry.run(id, &mut app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        // One he writes nothing in goes away again.
        if app.typing().is_some() {
            app.type_in(Typed::Write("Words".to_owned())).unwrap();
            app.end_typing().unwrap();
        }
    }
    then(&mut app);
    app
}

/// Three keys with a fast start; the first two are picked, or only the middle one.
fn ease_keys(app: &mut App, only_one: bool) {
    let at = app.target_values("position")[0].clone();
    let far = Value::Pair([50.0, 90.0]);
    for frame in [10, 30] {
        app.store
            .edit("setup", app.place(), |e| e.set_key(&at, Frame(frame), &far.map(|_, n| n + frame as f64)))
            .unwrap();
    }
    let keys: Vec<_> = app.store.project().prop(&at).unwrap().keys.iter().map(|k| k.id).collect();
    app.session.keys = keys[..2].iter().copied().collect();
    app.give_ease(&[app_project::Ease::Curve([0.1, 0.8, 0.2, 1.0])], false).unwrap();
    run(app, "ease.copy");
    app.session.keys.retain(|k| !only_one || *k == keys[1]);
}

type Scene = (&'static str, &'static [&'static str], fn(&mut App));

const THREE: &[&str] =
    &["layer.new_solid", "effect.gaussian_blur", "layer.new_empty", "layer.new_adjustment", "layer.select_all"];

const TEN: &[&str] = &["comp.new"; 10];

const SCENES: &[Scene] = &[
    ("nothing", &[], |_| {}),
    ("empty comp", &["comp.new"], |_| {}),
    ("in Edit", &["mode.edit"], |_| {}),
    ("several comps", TEN, |_| {}),
    ("several comps, first open", TEN, |a| {
        let first = a.open_comps()[0];
        a.open_comp(first);
    }),
    ("a layout he has changed", &[], |a| {
        a.layout =
            LayoutFacts { can_undo: true, can_redo: true, changed: true, others: true, areas: 3, ..Default::default() };
        a.layout.away = [true; Panel::ALL.len()];
    }),
    ("not picked", &["layer.new_solid", "layer.new_empty", "edit.deselect"], |a| a.go_to(Frame(15))),
    ("one picked", &["layer.new_solid"], |a| a.go_to(Frame(15))),
    ("three picked", THREE, |a| a.go_to(Frame(15))),
    ("undone", &["layer.new_solid", "layer.new_empty", "edit.undo"], |_| {}),
    ("a gap marked", &["layer.new_solid"], |a| {
        let (layer, track) = a.selected().first().map(|l| (l.id, l.track)).unwrap();
        a.store.edit("later", a.place(), |e| e.move_layer(layer, Frame(20))).unwrap();
        let gap = a.gap_at(track, Frame(5)).unwrap();
        a.pick_gap(gap, false);
    }),
    (
        "keyed",
        &["layer.new_solid", "key.position", "key.scale", "key.rotation", "key.opacity", "time.next_frame"],
        |_| {},
    ),
    ("keyed here", &["layer.new_solid", "key.position", "key.opacity"], |_| {}),
    ("anchor keyed", &["layer.new_solid"], |a| {
        let values = a.target_values("anchor");
        a.store.edit("key", a.place(), |e| values.iter().try_for_each(|v| e.add_key(v, Frame(0)))).unwrap();
    }),
    ("three on a crooked line", &["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"], |a| {
        for (layer, at) in a.targets().into_iter().zip([[0.0, 0.0], [100.0, 500.0], [900.0, 700.0]]) {
            let to = Address::layer(layer, "position");
            a.store.edit("place", a.place(), |e| e.change_value(&to, Frame(0), &Value::Pair(at), false)).unwrap();
        }
    }),
    ("moved, scaled and turned", &["layer.new_solid"], move_about),
    ("a guide over the comp", &["comp.new", "guide.thirds"], |_| {}),
    ("a ruler guide picked", &["comp.new", "rguide.add_vertical"], |a| a.panel = Some(Panel::Viewer)),
    ("the pen in use", &["comp.new", "tool.pen"], |_| {}),
    ("in Media", &["layer.new_solid"], |a| a.panel = Some(Panel::Media)),
    ("at the end", &["layer.new_solid", "time.end"], |_| {}),
    ("one of three locked", &["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"], |a| {
        a.go_to(Frame(15));
        lock_first(a);
    }),
    ("locked", &["layer.new_solid"], lock_first),
    ("sound and a solid", &["layer.new_solid"], |a| {
        add_sounds(a, 1);
        pick_all(a);
    }),
    ("text", &["text.new"], |a| a.go_to(Frame(15))),
    ("animator picked", &["text.new", "text.animate_op"], |a| a.go_to(Frame(15))),
    ("text in a font without axes", &["text.new"], |a| {
        let font = Font { family: "A".into(), style: "B".into(), key: "A-B".into(), axes: Vec::new() };
        set(a, "font", &Value::Font(Arc::new(font)));
    }),
    ("text in a font with all axes", &["text.new"], with_all_axes),
    ("text locked", &["text.new"], lock_first),
    ("shapes not picked", &["layer.new_vector"], |a| {
        add_shapes(a);
        a.session.parts.clear();
    }),
    ("shapes picked", &["layer.new_vector"], add_shapes),
    ("path picked", &["layer.new_vector"], |a| {
        add_shapes(a);
        let last = a.session.parts.last().copied();
        a.session.parts = last.into_iter().collect();
    }),
    ("lowest shape picked", &["layer.new_vector"], add_and_pick_the_lowest),
    ("points picked", &["layer.new_vector", "tool.direct"], |a| {
        add_shapes(a);
        let all: Vec<_> = a.session.parts.iter().map(|s| a.tool_shape(*s).unwrap()).collect();
        a.session.points = all.iter().map(|s| (s.id(), s.points().map(|(at, _)| at).collect())).collect();
    }),
    ("smooth points picked", &["layer.new_vector", "tool.direct"], |a| {
        let layer = Thing::Layer(a.session.active.unwrap());
        let look = Vec::new();
        let round = NewShape { form: Form::Ellipse, position: [0.0; 2], path: Path::default(), size: [90.0; 2], look };
        let made = a.store.edit("shape", a.place(), |e| add_shape(e, layer, round)).unwrap();
        a.session.parts.insert(made);
        let shape = a.tool_shape(made).unwrap();
        a.session.points = [(made, shape.points().map(|(at, _)| at).collect())].into();
    }),
    ("shapes of a layer that is not picked", &["layer.new_vector"], |a| {
        add_shapes(a);
        a.pick([]);
    }),
    ("strokes in a mask picked", &["comp.new"], |a| {
        let comp = a.session.comp.unwrap();
        let made = a.store.edit("mask", a.place(), |e| {
            let mask = e.add_mask(comp, Name::next("mask", std::iter::empty()), None)?;
            e.add_item(Thing::Mask(mask), Family::Shape, "strokes")
        });
        a.session.parts.insert(made.unwrap());
    }),
    ("renamed name under the pointer", &["layer.new_solid", "layer.new_empty", "layer.select_all"], |a| {
        let own = Thing::Layer(a.session.active.unwrap());
        a.rename(own, "Sky").unwrap();
        a.session.pointed.name = Some(own);
    }),
    ("effect picked", &["layer.new_solid", "effect.gaussian_blur"], |_| {}),
    (
        "the second of two effects picked",
        &["layer.new_solid", "effect.gaussian_blur", "effect.gaussian_blur"],
        change_effects,
    ),
    ("the first of two effects picked", &["layer.new_solid", "effect.gaussian_blur", "effect.gaussian_blur"], |a| {
        a.session.parts = [a.selected()[0].items.of(Family::Effect)[0].id].into();
    }),
    ("an effect copied", &["layer.new_solid", "effect.gaussian_blur", "part.copy", "part.delete"], |_| {}),
    ("two clips in a row", &["layer.new_solid", "fade.in"], |a| a.razor(&a.targets(), Frame(50)).unwrap()),
    ("value under the pointer", THREE, |a| point_at(a, "rotation")),
    ("value copied", THREE, |a| {
        point_at(a, "opacity");
        Registry::default().run("value.copy_value", a).unwrap();
        point_at(a, "rotation");
    }),
    ("the copied value under the pointer", THREE, |a| {
        point_at(a, "rotation");
        Registry::default().run("value.copy_value", a).unwrap();
    }),
    ("following another value", THREE, |a| {
        follow_opacity(a);
        a.pick_one(a.session.active, false);
    }),
    ("with an expression", THREE, |a| write_code(a, "time * 10")),
    ("with an expression that is off", THREE, |a| {
        write_code(a, "time * 10");
        Registry::default().run("value.expression_toggle", a).unwrap();
    }),
    ("with copied code", THREE, |a| {
        a.session.copied_code = Some("time * 10".to_owned());
        point_at(a, "opacity");
    }),
    ("in space, with a camera", &["layer.new_solid", "layer.new_solid", "layer.new_camera", "layer.select_all"], |a| {
        a.go_to(Frame(15));
    }),
    ("seen from outside", &["layer.new_solid", "layer.new_camera"], |a| a.look_freely(false)),
    ("tied to a parent", &["layer.new_empty", "layer.new_solid"], tie_to_first),
    ("a file picked", &["comp.new"], |a| {
        let files = add_files(a);
        a.session.media.pick([files[0]]);
    }),
    ("files and a comp picked", &["comp.new"], |a| {
        let comp = Thing::Comp(a.session.comp.unwrap());
        let files = add_files(a);
        a.session.media.pick(files.into_iter().chain([comp]));
        a.session.media.view.list = true;
    }),
    ("numbered pictures picked", &["comp.new"], |a| {
        let pictures = add_these(a, &["1.png", "2.png"].map(|n| (n, MediaKind::Image)));
        a.session.media.pick(pictures);
    }),
    ("a file with a locked layer picked", &["comp.new"], |a| {
        add_sounds(a, 1);
        lock_first(a);
        let file = a.store.project().media().next().map(|m| Thing::Media(m.id));
        a.session.media.pick(file);
    }),
    ("another file for the picked layer", &["comp.new"], |a| {
        add_sounds(a, 1);
        pick_all(a);
        let files = add_files(a);
        a.session.media.pick([files[1]]);
    }),
    ("bins picked", &["media.new_bin", "media.new_bin"], |a| {
        let bins: Vec<_> = a.store.project().bins().map(|b| b.id).collect();
        add_files(a);
        bins.into_iter().for_each(|b| a.pick_place(MediaPlace::Bin(b), true));
        a.pick_place(MediaPlace::All, true);
    }),
    ("searching", &["media.new_bin"], |a| {
        let bin = a.store.project().bins().next().unwrap().id;
        a.pick_place(MediaPlace::Bin(bin), false);
        a.session.media.rule.words = "sea".into();
        a.session.media.view.turn_sides();
    }),
    ("searching in places that do not fit", &[], |a| {
        a.pick_place(MediaPlace::Recent, false);
        a.pick_place(MediaPlace::Unused, true);
        a.session.media.rule.words = "sea".into();
    }),
    ("nodes open, none picked", NODES, |_| {}),
    ("nodes, all picked", NODES, |a| pick_nodes(a, |_| true)),
    ("nodes, all picked, pointer over them", NODES, |a| {
        pick_nodes(a, |_| true);
        a.session.nodes.pointer = Some([100.0, 100.0]);
    }),
    ("nodes, one picked", NODES, |a| pick_nodes(a, |k| k == "math")),
    ("nodes, the ends picked", NODES, |a| pick_nodes(a, |k| k == "in" || k == "out")),
    ("nodes, over a value", NODES, |a| {
        pick_nodes(a, |k| k == "math");
        point_at_node(a, "math_a");
    }),
    ("nodes, over a linked value", NODES, |a| {
        pick_nodes(a, |k| k == "math");
        point_at_node(a, "math_a");
        run(a, "nodes.expose");
    }),
    ("nodes, two loose ones and a wide one", NODES, |a| {
        for kind in ["value", "math", "menu_switch"] {
            pick_nodes(a, |_| false);
            run(a, &format!("nodes.add_{kind}"));
        }
        pick_nodes(a, |k| k != "in" && k != "out");
        a.set_node_width(Some(300.0)).unwrap();
        run(a, "nodes.copy");
        pick_nodes(a, |k| k != "in" && k != "out" && k != "value");
    }),
    ("nodes, a group picked with others", NODES, |a| {
        make_group(a);
        run(a, "nodes.add_math");
        pick_nodes(a, |k| k == "group" || k == "math");
        keep(a);
    }),
    ("in a group", NODES, |a| {
        make_group(a);
        run(a, "nodes.enter");
        pick_nodes(a, |k| k == "math");
    }),
    ("a group picked that is kept in the library", NODES, |a| {
        make_group(a);
        a.enter_panel(Some(Panel::Nodes));
        keep(a);
    }),
    ("an effect picked in Assets", &["layer.new_solid", "nodes.new_graph"], |a| {
        a.enter_panel(Some(Panel::Nodes));
        keep(a);
        pick_in_library(a);
        a.delete_assets(&a.picked_assets());
        run(a, "asset.restore");
        a.delete_assets(&[]);
    }),
    ("the library after he deleted something", &["layer.new_solid", "nodes.new_graph"], |a| {
        a.enter_panel(Some(Panel::Nodes));
        keep(a);
        pick_in_library(a);
        a.delete_assets(&a.picked_assets());
    }),
    ("a layer that shows a linked comp", &["layer.new_solid"], |a| {
        keep(a);
        run(a, "comp.new");
        let kept: Vec<_> = a.library.iter().map(|(n, _)| Arc::clone(n)).collect();
        a.insert_assets(&kept).unwrap();
    }),
    ("nodes pinned, no layer picked", NODES, |a| {
        run(a, "nodes.pin");
        a.pick([]);
        a.session.nodes.copied = None;
    }),
    ("a comp that lets its layers' values be set, seen from inside", &["layer.new_solid"], |a| {
        point_at(a, "opacity");
        run(a, "value.expose");
    }),
    ("a clip with a file that is exposed", &["comp.new"], |a| {
        add_films(a, 1);
        pick_all(a);
        run(a, "layer.expose_file");
    }),
    ("a layer with its own values for the comp it shows", &["layer.new_solid"], |a| {
        run(a, "layer.precompose");
        let (outer, inner) = (a.session.comp.unwrap(), a.selected()[0].shown_comp().unwrap());
        a.open_comp(inner);
        pick_all(a);
        point_at(a, "opacity");
        run(a, "value.expose");
        a.open_comp(outer);
        pick_all(a);
        let key = a.store.project().comp_specs(a.selected()[0])[0].key.to_string();
        set(a, &key, &Value::Number(40.0));
    }),
    ("nodes on a locked layer", NODES, |a| {
        pick_nodes(a, |k| k == "math");
        lock_first(a);
    }),
    ("Render, empty", &["render.new_setup"], in_render),
    ("Render, an Output picked", FILMS, in_render),
    ("Render, an Output picked in Nodes", FILMS, |_| {}),
    ("Render, a workflow linked to an older version", FILMS, |a| {
        keep_workflow(a);
        let graph = a.store.project().graph_of(a.picked_nodes()[0]).unwrap();
        a.store
            .edit("link", a.place(), |e| {
                let asset = e.graph(graph)?.asset.as_mut().unwrap();
                (asset.linked, asset.version) = (true, "older".into());
                Ok(())
            })
            .unwrap();
    }),
    ("Render, a workflow of his own that he has changed", FILMS, |a| {
        keep_workflow(a);
        let graph = a.store.project().graph_of(a.picked_nodes()[0]).unwrap();
        a.store.edit("name", a.place(), |e| e.rename(app_project::Thing::Graph(graph), "Reels")).unwrap();
    }),
    ("Render, all picked", FILMS, |a| {
        in_render(a);
        pick_nodes(a, |_| true);
        a.session.nodes.pointer = Some([100.0, 100.0]);
        a.session.nodes.copied = None;
    }),
    ("Render, a crop he has moved for this comp", FILMS, |a| {
        in_render(a);
        pick_nodes(a, |k| k == "comp_source");
        a.session.nodes.pointer = None;
        run(a, "nodes.add_crop_frame");
        let seen = a.crop_seen().unwrap();
        a.store.begin_drag("render.move_frame", a.place()).unwrap();
        a.move_crop(&seen, [0.0, 0.0]).unwrap();
        a.store.end_drag().unwrap();
    }),
    ("Render, films wait", FILMS, |a| {
        in_render(a);
        run(a, "render.start_all");
    }),
    ("Render, a film is done", FILMS, |a| {
        in_render(a);
        run(a, "render.start_all");
        a.films.begin(0);
        a.films.making().unwrap().progress = app_commands::ExportProgress::Done("a.mov".into());
    }),
    ("Render, a group open", FILMS, |a| {
        in_render(a);
        run(a, "nodes.add_gaussian_blur");
        run(a, "nodes.group");
        run(a, "nodes.enter");
    }),
    ("empty paint layer", &["comp.new"], |a| add_paint(a, 0, 0)),
    ("painted", &["comp.new"], |a| add_paint(a, 1, 15)),
    ("paint, later", &["comp.new"], |a| add_paint(a, 0, 15)),
    ("clip on the second track", &["layer.new_solid", "layer.track_up"], |a| a.go_to(Frame(15))),
    ("copied", &["layer.new_solid", "layer.copy", "edit.deselect"], |a| a.go_to(Frame(400))),
    ("keys picked", &["layer.new_solid", "key.position", "key.scale"], pick_keys_of_position),
    ("keys copied", &["layer.new_solid", "key.position"], |a| {
        pick_keys_of_position(a);
        run(a, "key.copy");
        a.go_to(Frame(15));
    }),
    ("a way between two keys", &["layer.new_solid", "key.position"], |a| {
        ease_keys(a, false);
        run(a, "ease.reverse");
        a.shelf.eases.delete(0);
    }),
    ("a key between two", &["layer.new_solid", "key.position"], |a| ease_keys(a, true)),
    ("marker on a clip", &["layer.new_solid", "time.next_frame", "km.marker", "time.next_frame"], |_| {}),
    ("marker on the comp, later", &["comp.new", "time.next_frame", "km.marker", "time.start"], |_| {}),
    ("marker not picked", &["comp.new", "km.marker", "edit.deselect", "time.next_frame"], |_| {}),
    ("marker with a length", &["comp.new", "km.marker"], |a| {
        let marker = a.picked_markers()[0].id;
        a.stretch_markers(&[marker], Frame(20)).unwrap();
        a.store.end_drag().unwrap();
    }),
    ("group", &["layer.new_solid", "layer.group_new", "edit.deselect"], |_| {}),
    ("group without the picked one", &["layer.new_solid", "layer.group_new", "layer.new_solid"], |_| {}),
    ("group with the picked one", &["layer.new_solid", "layer.group_new"], |_| {}),
    ("solo", &["layer.new_solid", "layer.solo"], |a| a.go_to(Frame(15))),
    ("rows open", &["layer.new_solid", "key.position", "km.show_keyed"], |_| {}),
    ("has played", &["layer.new_solid", "time.play", "time.play", "time.next_frame"], |_| {}),
    ("range", &["layer.new_solid", "time.set_end"], |a| a.go_to(Frame(15))),
    ("paint, playhead outside", &["comp.new"], |a| add_paint(a, 1, 400)),
    ("a mask is open", &["layer.new_solid", "mask.new"], |_| {}),
    ("a painting is open", &["layer.new_solid", "paint.new"], |_| {}),
    ("a painting nobody uses", &["layer.new_solid", "paint.new", "part.delete"], |_| {}),
    ("a mask nobody uses", &["layer.new_solid", "mask.new", "part.delete"], |_| {}),
    ("a comp in a comp", &["layer.new_solid", "layer.precompose"], |_| {}),
    ("a program that updates itself", &[], handed_out),
    ("3D scenes", &["comp.new"], add_scenes),
    ("a film", &["comp.new"], add_film),
    ("films with another time", &["comp.new"], |a| add_timed(a, 2)),
    ("a point in the time picked", &["comp.new"], |a| {
        add_timed(a, 2);
        pick_time_points(a, false);
    }),
    ("the film jumps", &["comp.new"], |a| {
        add_timed(a, 2);
        run(a, "speed.jump");
        point_at_the_jump(a);
    }),
    ("a cutout that could not be made", &["comp.new"], add_cutout),
    ("after where he painted on a film", &["comp.new"], |a| add_cutouts(a, 2)),
    ("before where he painted on a film", &["comp.new"], add_cutouts_ahead),
    ("locked cutouts", &["comp.new"], add_locked_cutouts),
    ("a new track", &["comp.new"], |a| add_traces(a, 1, false)),
    ("tracks that are followed", &["comp.new"], |a| add_traces(a, 2, true)),
    ("a corner of a track he moves with the keys", &["comp.new"], add_nudged_corner),
    ("3D scenes, no program can be reached", &["comp.new"], |a| {
        add_scenes(a);
        a.scenes = Default::default();
    }),
];

fn pick_keys_of_position(app: &mut App) {
    let (project, values) = (app.store.project(), app.target_values("position"));
    app.session.keys = values.iter().flat_map(|v| &project.prop(v).unwrap().keys).map(|k| k.id).collect();
}

/// A comp that goes to a film in Render, the Output picked.
const FILMS: &[&str] = &["layer.new_solid", "render.add_comp"];

fn in_render(app: &mut App) {
    app.requests.clear();
    app.enter_panel(Some(Panel::Render));
}

/// A blur and a math node on a graph.
const NODES: &[&str] = &["layer.new_solid", "effect.effect_nodes", "nodes.add_gaussian_blur", "nodes.add_math"];

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn pick_nodes(app: &mut App, wanted: fn(&str) -> bool) {
    let nodes = app.open_graph().unwrap().nodes().iter().filter(|n| wanted(n.kind.as_str()));
    let nodes: Vec<_> = nodes.map(|n| n.id).collect();
    app.pick_nodes(nodes);
}

fn point_at_node(app: &mut App, param: &str) {
    let node = app.picked_nodes()[0].id;
    app.session.pointed.value = Some(Address::new(Thing::Item(node), param));
}

/// The end of the chain as a group in the library, picked.
fn keep_workflow(a: &mut App) {
    in_render(a);
    pick_nodes(a, |k| k == "encode" || k == "file_output");
    run(a, "nodes.group");
    keep(a);
}

/// What he is on goes into the library.
fn keep(a: &mut App) {
    let sources = a.to_save().unwrap();
    a.save_assets(&sources, &app_commands::assets::SaveAs::default()).unwrap();
}

fn pick_in_library(a: &mut App) {
    a.enter_panel(Some(Panel::Assets));
    a.session.assets.picked = a.library.iter().map(|(n, _)| Arc::clone(n)).collect();
}

fn make_group(app: &mut App) {
    pick_nodes(app, |k| k == "math" || k == "gaussian_blur");
    run(app, "nodes.group");
}

/// The pointer is on this value of the active layer.
fn point_at(app: &mut App, param: &str) {
    app.session.pointed.value = app.session.active.map(|l| Address::layer(l, param));
}

fn follow_opacity(app: &mut App) {
    point_at(app, "opacity");
    Registry::default().run("value.copy_value", app).unwrap();
    point_at(app, "rotation");
    Registry::default().run("value.paste_driver", app).unwrap();
}

fn write_code(app: &mut App, code: &str) {
    app.expressions = Some(Arc::new(app_expr::Scripts));
    point_at(app, "rotation");
    app.write_code(&app.session.pointed.value.clone().unwrap(), code).unwrap();
}

/// The picked effects get another radius.
fn change_effects(app: &mut App) {
    let all: Vec<_> = app.session.parts.iter().map(|id| Address::new(Thing::Item(*id), "radius")).collect();
    let change =
        |e: &mut Edit<'_>| all.iter().try_for_each(|at| e.change_value(at, Frame(0), &Value::Number(7.0), false));
    app.store.edit("set", app.place(), change).unwrap();
}

/// Every picked layer hangs on the lowest one.
fn pick_first_effects(app: &mut App) {
    app.session.parts = app.selected().iter().map(|l| l.items.of(Family::Effect)[0].id).collect();
}

fn tie_to_first(app: &mut App) {
    let first = app.comp().unwrap().draw_order()[0].id;
    app.set_parent(Some(first)).unwrap();
}

fn set(app: &mut App, param: &str, value: &Value) {
    let values = app.target_values(param);
    let change = |e: &mut Edit<'_>| values.iter().try_for_each(|at| e.change_value(at, Frame(0), value, false));
    app.store.edit("set", app.place(), change).unwrap();
}

/// Nothing is where it was when it was made.
fn move_about(app: &mut App) {
    for param in ["position", "scale", "anchor"] {
        set(app, param, &Value::Pair([30.0, 40.0]));
    }
    set(app, "rotation", &Value::Number(50.0));
}

/// A rectangle and an open line on every picked layer, all of them picked.
fn add_shapes(app: &mut App) {
    let points = [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0]].map(|at| PathPoint { at, ..PathPoint::default() });
    let line = Path { contours: vec![Contour { closed: false, points: points.to_vec() }] };
    let shape = |form, path: &Path| NewShape {
        form,
        position: [0.0; 2],
        path: path.clone(),
        size: [100.0; 2],
        look: Vec::new(),
    };
    for layer in app.targets().into_iter().map(Thing::Layer) {
        for new in [shape(Form::Rectangle, &Path::default()), shape(Form::Path, &line)] {
            let made = app.store.edit("shape", app.place(), |e| add_shape(e, layer, new)).unwrap();
            app.session.parts.insert(made);
        }
    }
}

fn add_and_pick_the_lowest(app: &mut App) {
    add_shapes(app);
    app.session.parts = app.selected().iter().map(|l| l.items.of(Family::Shape)[0].id).collect();
}

fn pick_all(app: &mut App) {
    app.pick(app.comp().unwrap().layers().map(|l| l.id).collect::<Vec<_>>());
}

/// The font a new text begins with can not be made wide or slanted.
fn with_all_axes(app: &mut App) {
    set(app, "font", &Value::Font(Arc::new(Font::built_in())));
}

/// The last two: what else the app keeps, copied clips, saved searches and films on their way, and his own groups of nodes.
type Seen = (Arc<Project>, app_commands::Session, [String; 5], app_commands::Library);

fn look(app: &App) -> Seen {
    let kept = [
        format!(
            "{} {} {}",
            app.requests.len() + app.file_requests.len() + app.notices.len(),
            app.scenes.asked() + app.cutouts.asked(),
            app.selected().iter().filter(|l| app.traces.is_busy(l.id)).count()
        ),
        format!("{:?} {:?}", app.copied_clips, app.copied_effects),
        format!("{:?} {:?} {:?}", app.copied_keys, app.copied_eases, app.shelf.eases),
        format!("{:?}", app.searches),
        format!("{:?}", app.films.all().iter().map(|f| (&f.path, &f.progress)).collect::<Vec<_>>()),
    ];
    (Arc::clone(app.store.project()), app.session.clone(), kept, app.library.clone())
}

fn same((p1, s1, r1, l1): &Seen, (p2, s2, r2, l2): &Seen) -> bool {
    p1.same_content(p2) && s1 == s2 && r1 == r2 && l1 == l2
}

#[test]
fn white_does_something_and_grey_does_nothing() {
    let registry = Registry::default();
    let mut ran = BTreeSet::new();
    let mut wrong = Vec::new();
    for (name, setup, then) in SCENES {
        for command in registry.iter() {
            let mut app = scene(&registry, setup, then);
            // The tool he has can be picked once more: a choice is never grey for being made already.
            if app.session.view_tool.command() == command.id {
                continue;
            }
            let before = look(&app);
            let (why, revision) = (registry.why_not(&command.id, &app), app.store.revision());
            let result = registry.run(&command.id, &mut app);
            // Files are looked into on the side; without a window the answer is there at once.
            app.look_after_files();
            let made_a_step = app.store.revision() != revision;
            if let Some(step) = app.store.next_undo().filter(|_| made_a_step && !command.id.starts_with("edit.")) {
                let words = app_labels::step(step.name);
                assert!(words != step.name, "the step {} has no words: add step.{0} to labels.txt", step.name);
            }
            let changed = !same(&before, &look(&app));
            match (why, &result) {
                (None, Ok(())) if changed => _ = ran.insert(command.id.clone()),
                (Some(_), Err(Refused::Grey(reason))) if !changed => {
                    let key = format!("reason.{}", reason.0);
                    assert!(app_labels::get(&key).is_some(), "add to labels.txt: {key}");
                }
                _ => wrong.push(format!("{} in '{name}': grey {why:?}, {result:?}, changed {changed}", command.id)),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let never: Vec<_> = registry.iter().filter(|c| !ran.contains(&c.id)).map(|c| &c.id).collect();
    assert!(never.is_empty(), "no scene lets these run, add one: {never:?}");
}

/// Commands and code that make four layers, then commands and code for the three that are picked.
type Setup<'a> = (&'a [&'a str], fn(&mut App), &'a [&'a str], fn(&mut App));

#[test]
fn all_picked_layers_follow_in_one_step_and_the_others_are_left_alone() {
    let registry = Registry::default();
    let key_anchor = |a: &mut App| {
        let values = a.target_values("anchor");
        a.store.edit("a", a.place(), |e| values.iter().try_for_each(|v| e.add_key(v, Frame(0)))).unwrap();
    };
    let nothing = |_: &mut App| {};
    let four = |id| [id; 4];
    let another_file = |a: &mut App| {
        let files = add_files(a);
        a.session.media.pick([files[0]]);
    };
    let setups: [Setup; _] = [
        (&four("layer.new_solid"), nothing, &["nodes.new_graph"], nothing),
        (&four("layer.new_solid"), nothing, &["effect.gaussian_blur", "effect.gaussian_blur"], change_effects),
        (&four("layer.new_solid"), nothing, &["effect.gaussian_blur", "effect.gaussian_blur"], pick_first_effects),
        (&four("layer.new_solid"), nothing, &["effect.gaussian_blur"], |a| {
            tie_to_first(a);
            let own = Thing::Layer(a.session.active.unwrap());
            a.rename(own, "Sky").unwrap();
            a.session.pointed.name = Some(own);
        }),
        (&four("layer.new_solid"), nothing, &[], |a| {
            point_at(a, "opacity");
            Registry::default().run("value.copy_value", a).unwrap();
            a.session.copied_code = Some("time * 10".to_owned());
            point_at(a, "rotation");
        }),
        (&four("layer.new_solid"), nothing, &[], |a| {
            // From a layer that is not picked, so all three can follow it.
            let first = a.comp().unwrap().draw_order()[0].id;
            let from = Address::layer(first, "opacity");
            a.session.copied = Some(app_commands::Copied { value: Value::Number(100.0), from, component: None });
            point_at(a, "rotation");
            Registry::default().run("value.paste_driver", a).unwrap();
        }),
        (&four("layer.new_solid"), nothing, &[], |a| write_code(a, "time * 10")),
        (&four("layer.new_solid"), nothing, &["nodes.new_graph"], |a| {
            a.enter_panel(Some(Panel::Nodes));
            keep(a);
            pick_in_library(a);
        }),
        (&four("layer.new_solid"), nothing, &["time.next_frame", "fade.in"], nothing),
        (&four("layer.new_solid"), nothing, &["key.position"], |a| {
            pick_keys_of_position(a);
            run(a, "key.copy");
            a.go_to(Frame(15));
        }),
        (&["comp.new"], |a| add_sounds(a, 4), &[], another_file),
        (&["comp.new"], |a| add_films(a, 4), &[], nothing),
        (&["comp.new"], |a| add_timed(a, 4), &[], nothing),
        (&["comp.new"], |a| add_cutouts(a, 4), &[], nothing),
        (&["comp.new"], |a| add_cutouts(a, 4), &["cutout.lock"], nothing),
        (&["comp.new"], |a| add_traces(a, 3, true), &[], nothing),
        (&["comp.new"], |a| add_timed(a, 4), &["speed.jump"], point_at_the_jump),
        (&four("layer.new_solid"), nothing, &["effect.gaussian_blur", "part.copy"], nothing),
        (
            &four("layer.new_solid"),
            nothing,
            &["key.position", "key.scale", "key.rotation", "key.opacity", "time.next_frame"],
            key_anchor,
        ),
        (&four("layer.new_solid"), nothing, &[], move_about),
        (&["comp.new"], |a| add_sounds(a, 4), &["layer.track_up"], nothing),
        (&four("text.new"), nothing, &[], nothing),
        (&four("text.new"), nothing, &[], with_all_axes),
        (&four("layer.new_vector"), nothing, &[], add_shapes),
        (&four("layer.new_vector"), nothing, &[], add_and_pick_the_lowest),
        (&four("layer.new_vector"), nothing, &[], |a| {
            add_and_pick_the_lowest(a);
            a.session.parts = a.selected().iter().map(|l| l.items.of(Family::Shape)[1].id).collect();
        }),
        (&["comp.new"], |a| (0..4).for_each(|_| add_paint(a, 1, 0)), &["time.next_frame"], nothing),
    ];
    for command in registry.iter().filter(|c| c.acts_on == ActsOn::AllSelected) {
        let mut tried = false;
        for (first, make, extra, then) in setups {
            let mut app = scene(&registry, first, make);
            let layers: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
            let (left_alone, picked) = layers.split_first().unwrap();
            app.pick(picked.iter().copied());
            for id in extra {
                registry.run(id, &mut app).unwrap();
            }
            then(&mut app);
            if registry.why_not(&command.id, &app).is_some() {
                continue;
            }
            tried = true;
            let before = Arc::clone(app.store.project());
            registry.run(&command.id, &mut app).unwrap();
            let after = Arc::clone(app.store.project());
            let (old, new) = (|layer| with_paintings(&before, layer), |layer| with_paintings(&after, layer));
            for layer in picked {
                assert_ne!(old(*layer), new(*layer), "{} skipped a picked layer", command.id);
            }
            assert_eq!(old(*left_alone), new(*left_alone), "{} touched another layer", command.id);
            app.store.undo().unwrap();
            assert!(app.store.project().same_content(&before), "{} is more than one step", command.id);
        }
        assert!(tried, "{} could not run with three picked layers: extend this test", command.id);
    }
}

/// A command that says it is not about picked layers must not change some of them and forget the rest.
#[test]
fn a_command_that_is_not_for_all_picked_changes_none_or_says_it_is_for_one() {
    let registry = Registry::default();
    let other = |a: ActsOn| !matches!(a, ActsOn::AllSelected | ActsOn::Picked(_));
    for command in registry.iter().filter(|c| other(c.acts_on)) {
        for (name, setup, then) in SCENES {
            let mut app = scene(&registry, setup, then);
            let before = Arc::clone(app.store.project());
            let not_here = matches!(command.acts_on, ActsOn::AllUsers | ActsOn::WholeComp);
            if registry.run(&command.id, &mut app).is_err()
                || not_here
                || command.id == "edit.undo"
                || command.id == "edit.redo"
            {
                continue;
            }
            let layers = before.comps().flat_map(|c| c.layers().cloned().collect::<Vec<_>>());
            let changed = layers.filter(|l| app.store.project().layer(l.id) != Some(l)).count();
            let allowed = usize::from(matches!(command.acts_on, ActsOn::One(_)));
            assert!(changed <= allowed, "{} changed {changed} layers in '{name}'", command.id);
        }
    }
}

#[test]
fn in_the_middle_of_a_drag_everything_is_grey() {
    let registry = Registry::default();
    let mut app = scene(&registry, THREE, |_| {});
    app.store.begin_drag("value", app.place()).unwrap();
    for command in registry.iter() {
        assert_eq!(registry.why_not(&command.id, &app), Some(app_commands::Reason("busy")), "{}", command.id);
    }
}
