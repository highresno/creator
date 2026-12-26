//! What an AI does, through the same calls the bridge makes, on a real project without a window.

#![cfg(test)]

use app_ai::{Helper, Reply};
use app_commands::{App, ExportProgress, FileRequest, Registry};
use app_project::{EditError, Project, Thing};
use app_time::Frame;
use serde_json::{Value as Json, json};
use std::sync::Arc;

struct Bench {
    app: App,
    helper: Helper,
}

impl Bench {
    fn new() -> Self {
        let mut app = App::default();
        app.expressions = Some(Arc::new(app_expr::Scripts));
        Self { app, helper: Helper::default() }
    }

    fn call(&mut self, tool: &str, args: Json) -> Result<Json, String> {
        match self.helper.call(&mut self.app, tool, &args) {
            Reply::Done(answer) => {
                let text = answer.content[0]["text"].as_str().unwrap().to_owned();
                if answer.is_error { Err(text) } else { Ok(serde_json::from_str(&text).unwrap()) }
            }
            Reply::Pictures(_) => Err("pictures".to_owned()),
            Reply::Busy => Err("busy".to_owned()),
        }
    }

    fn begin(&mut self, name: &str) -> u64 {
        self.call("begin", json!({ "name": name })).unwrap()["request"].as_u64().unwrap()
    }

    fn change(&mut self, request: u64, changes: Json) -> Result<Json, String> {
        self.call("change", json!({ "request": request, "changes": changes }))
    }

    /// What was made with this name.
    fn made(answer: &Json, name: &str) -> String {
        answer["names"][name].as_str().unwrap_or_else(|| panic!("{name}: {answer}")).to_owned()
    }

    fn read(&mut self, thing: &str) -> Json {
        self.call("read", json!({ "things": [thing] })).unwrap()[thing].clone()
    }

    fn project(&self) -> Arc<Project> {
        Arc::clone(self.app.store.project())
    }
}

/// Three titles over a solid, as an AI would make them.
fn titles() -> (Bench, u64, Json) {
    let mut bench = Bench::new();
    let request = bench.begin("Lag tre titler");
    let made = bench.change(
        request,
        json!([
            { "do": "add_comp", "name": "Titles", "size": [1920, 1080], "fps": 25, "length": 100, "as": "comp" },
            { "do": "add_layer", "kind": "solid", "values": { "solid_color": "#101018" }, "as": "back" },
            { "do": "add_layer", "kind": "text", "values": { "text": "One", "position": [960, 300] }, "as": "one" },
            { "do": "add_layer", "kind": "text", "start": 10, "values": { "text": "Two", "font_size": 90 }, "as": "two" },
            { "do": "add_layer", "kind": "text", "start": "1s", "name": "Last", "values": { "text": "Three" }, "as": "three" },
            { "do": "key", "value": "$one/position",
              "keys": [{ "at": 0, "to": [-400, 300], "ease": "out" }, { "at": 12, "to": [960, 300], "ease": "in" }] },
            { "do": "add_part", "on": "$two", "kind": "gaussian_blur", "values": { "radius": 12 }, "as": "blur" }
        ]),
    );
    let made = made.unwrap();
    (bench, request, made)
}

#[test]
fn many_changes_are_one_step_and_undo_gives_the_same_project_back() {
    let (mut bench, request, made) = titles();
    assert_eq!(bench.app.store.steps(), 1);
    let one = Bench::made(&made, "one");
    bench.change(request, json!([{ "do": "set", "on": one, "values": { "opacity": 50 } }])).unwrap();
    bench.call("run", json!({ "request": request, "command": "layer.duplicate", "on": [one] })).unwrap();
    assert_eq!(bench.app.store.steps(), 1, "one request is one step, however it was done");
    assert_eq!(bench.project().comps().next().unwrap().layers().count(), 5);
    Registry::default().run("edit.undo", &mut bench.app).unwrap();
    assert!(bench.project().same_content(&Project::default()));
    assert!(bench.app.notices.iter().any(|n| n.text().contains("Lag tre titler")), "{:?}", bench.app.notices);
    let again = bench.change(request, json!([{ "do": "add_comp" }]));
    assert!(again.unwrap_err().contains("taken this request back"));
    Registry::default().run("edit.redo", &mut bench.app).unwrap();
    assert!(bench.change(request, json!([{ "do": "add_comp" }])).is_ok(), "he put it back, so it goes on");
}

#[test]
fn what_was_asked_for_can_be_read_again() {
    let (mut bench, request, made) = titles();
    let one = bench.read(&Bench::made(&made, "one"));
    assert_eq!((&one["name"], &one["kind"], &one["frames"]), (&json!("One"), &json!("text"), &json!([0, 100])));
    let position = &one["values"]["position"];
    let keys =
        json!([{ "at": 0, "value": [-400, 300], "ease": "out" }, { "at": 12, "value": [960, 300], "ease": "in" }]);
    assert_eq!(position["keyframes"], keys);
    let on = format!("{}/opacity", Bench::made(&made, "one"));
    let keys = json!([{ "at": 20, "to": 0, "ease": "spring" }, { "at": 30, "to": 100, "ease": "linear" }]);
    bench.change(request, json!([{ "do": "key", "value": on, "keys": keys }])).unwrap();
    let one = bench.read(&Bench::made(&made, "one"));
    assert_eq!(one["values"]["opacity"]["keyframes"][0]["ease"], json!("spring"));
    let two = bench.read(&Bench::made(&made, "two"));
    assert_eq!((&two["frames"], &two["values"]["font_size"]), (&json!([10, 100]), &json!(90)));
    assert_eq!(two["effects"][0]["values"]["radius"], json!(12));
    assert_eq!(bench.read(&Bench::made(&made, "three"))["frames"], json!([25, 100]));
    let comp = bench.read(&Bench::made(&made, "comp"));
    assert_eq!(comp["tracks_from_the_bottom"].as_array().unwrap().len(), 4);
    let all = bench.call("read", json!({ "things": [Bench::made(&made, "blur")], "all_values": true })).unwrap();
    assert!(all.to_string().contains("\"least\":0"), "{all}");
    assert_eq!(bench.call("read", json!({})).unwrap()["comps"][0]["name"], json!("Titles"));
}

#[test]
fn a_list_with_something_wrong_changes_nothing_and_says_what() {
    let (mut bench, request, made) = titles();
    let before = bench.project();
    let one = Bench::made(&made, "one");
    let wrong = [
        (json!({ "do": "set", "on": one, "values": { "no_such": 1 } }), "has no value \"no_such\""),
        (json!({ "do": "set", "on": one, "values": { "opacity": "much" } }), "must be a number"),
        (json!({ "do": "set", "on": one, "values": { "position": [1, 1] } }), "has keyframes at 0, 12"),
        (json!({ "do": "set", "on": "layer:999", "values": {} }), "not in the project"),
        (json!({ "do": "set", "on": one, "values": { "align": "sideways" } }), "must be one of"),
        (json!({ "do": "set", "on": one, "values": { "font": "No Such Font" } }), "no font called"),
        (json!({ "do": "add_part", "on": one, "kind": "sparkle" }), "gaussian_blur"),
        (json!({ "do": "add_part", "on": one, "kind": "denoise" }), "a film from a file"),
        (json!({ "do": "add_layer", "kind": "picture" }), "must be one of"),
        (json!({ "do": "paint_it_red" }), "unknown variant"),
        (json!({ "do": "trim", "layer": one, "begin": 4 }), "unknown field"),
        (json!({ "do": "expression", "value": format!("{one}/opacity"), "code": "50 +* (" }), "change 2"),
        (json!({ "do": "animate_text", "layer": Bench::made(&made, "back"), "what": "opacity" }), "is not a text"),
        (json!({ "do": "connect", "from": "part:1/out", "to": "part:2/in" }), "not in the project"),
        (json!({ "do": "add_node", "graph": "graph:1", "kind": "blur" }), "not in the project"),
        (json!({ "do": "split", "layer": one, "at": 0 }), "not inside the clip"),
        (json!({ "do": "add_layer", "from": Bench::made(&made, "comp") }), "inside itself"),
    ];
    for (op, says) in wrong {
        let good = json!({ "do": "set", "on": one, "values": { "opacity": 10 } });
        let why = bench.change(request, json!([good, op])).unwrap_err();
        assert!(why.contains(says) && why.contains("change 2") && why.contains("Nothing was changed"), "{op}: {why}");
        assert!(Arc::ptr_eq(&before, &bench.project()), "{op}");
    }
}

#[test]
fn clips_never_come_to_lie_over_each_other() {
    let (mut bench, request, made) = titles();
    let (one, two) = (Bench::made(&made, "one"), Bench::made(&made, "two"));
    let onto = json!([{ "do": "move", "layers": [one], "by": 0, "track": two }]);
    assert!(bench.change(request, onto).unwrap_err().contains("lie over each other"));
    // It is only the end that counts: on the way they may.
    let swap = json!([
        { "do": "move", "layers": [one], "track": two },
        { "do": "trim", "layer": one, "end": 50 },
        { "do": "trim", "layer": two, "start": 50 }
    ]);
    bench.change(request, swap).unwrap();
}

#[test]
fn a_clip_gets_no_longer_than_what_it_shows() {
    let (mut bench, request, made) = titles();
    let changes = json!([
        { "do": "add_comp", "name": "Outer", "size": [1920, 1080], "fps": 25, "length": 300, "as": "outer" },
        { "do": "add_layer", "comp": "$outer", "from": Bench::made(&made, "comp"), "start": 20, "end": 250, "as": "clip" }
    ]);
    let answer = bench.change(request, changes).unwrap();
    assert!(answer.to_string().contains("shorter than you said"), "{answer}");
    let clip = Bench::made(&answer, "clip");
    let span = |bench: &Bench| {
        let project = bench.project();
        let outer = project.comps().find(|c| c.range.end == Frame(300)).unwrap();
        outer.layers().next().map(|l| (l.span.start.0, l.span.end.0)).unwrap()
    };
    assert_eq!(span(&bench), (20, 120));
    bench.change(request, json!([{ "do": "trim", "layer": clip, "start": 5, "end": 90 }])).unwrap();
    assert_eq!(span(&bench), (20, 90));
    let beyond = json!([{ "do": "trim", "layer": clip, "start": 150, "end": 180 }]);
    assert!(bench.change(request, beyond).unwrap_err().contains("shows nothing there"));
}

#[test]
fn what_he_has_picked_and_looks_at_stays_as_it_was() {
    let (mut bench, _, made) = titles();
    bench.app.store.playhead_moved();
    let comp = bench.app.comp().unwrap().id;
    let back = bench.app.comp().unwrap().draw_order()[0].id;
    bench.app.pick([back]);
    bench.app.go_to(Frame(7));
    let his = bench.app.session.clone();
    let request = bench.begin("Noe annet");
    let one = Bench::made(&made, "one");
    bench.call("run", json!({ "request": request, "command": "layer.split", "on": [one], "at": 40 })).unwrap();
    bench
        .change(request, json!([{ "do": "add_comp", "name": "Other" }, { "do": "add_layer", "kind": "solid" }]))
        .unwrap();
    bench.call("run", json!({ "request": request, "command": "layer.new_empty" })).unwrap();
    assert_eq!(bench.app.session, his);
    assert_eq!((bench.app.session.comp, bench.app.session.frame), (Some(comp), Frame(7)));
    assert_eq!(bench.app.store.steps(), 2);
}

#[test]
fn what_he_does_in_between_stays_when_the_ai_takes_its_own_back() {
    let (mut bench, request, made) = titles();
    let place = bench.app.place();
    let comp = bench.app.comp().unwrap().id;
    let rename = |app: &mut App, name: &str| app.store.edit("rename", place, |e| e.rename(Thing::Comp(comp), name));
    rename(&mut bench.app, "His name").unwrap();
    let why = bench.call("undo", json!({ "request": request })).unwrap_err();
    assert!(why.contains("done something himself"), "{why}");
    let one = Bench::made(&made, "one");
    bench.change(request, json!([{ "do": "remove", "things": [one] }])).unwrap();
    assert_eq!(bench.app.store.steps(), 3);
    bench.call("undo", json!({ "request": request })).unwrap();
    assert_eq!(bench.app.store.steps(), 2);
    assert!(bench.project().layer(bench.app.comp().unwrap().draw_order()[1].id).is_some());
}

#[test]
fn nothing_happens_while_he_holds_something() {
    let (mut bench, request, _) = titles();
    let place = bench.app.place();
    bench.app.store.begin_drag("his", place).unwrap();
    assert_eq!(bench.change(request, json!([{ "do": "add_comp" }])).unwrap_err(), "busy");
    assert!(bench.call("read", json!({})).is_ok(), "reading goes on");
    bench.app.store.end_drag().unwrap();
    assert!(bench.change(request, json!([{ "do": "add_comp" }])).is_ok());
}

#[test]
fn what_he_has_locked_is_left_alone() {
    let (mut bench, request, made) = titles();
    let one = Bench::made(&made, "one");
    let place = bench.app.place();
    let track = bench.app.comp().unwrap().tracks[1].id;
    let lock = bench.app.store.edit("lock", place, |e| {
        e.track(track)?.locked = true;
        Ok::<_, EditError>(())
    });
    lock.unwrap();
    for change in [
        json!({ "do": "set", "on": one, "values": { "opacity": 1 } }),
        json!({ "do": "remove", "things": [one] }),
        json!({ "do": "add_layer", "kind": "solid", "track": one }),
    ] {
        assert!(bench.change(request, json!([change])).unwrap_err().contains("locked"), "{change}");
    }
    assert!(bench.call("run", json!({ "request": request, "command": "track.locked", "on": [one] })).is_err());
}

#[test]
fn a_command_that_would_only_open_something_says_so() {
    let (mut bench, request, made) = titles();
    let one = Bench::made(&made, "one");
    let mut run = |command: &str| bench.call("run", json!({ "request": request, "command": command, "on": [one] }));
    assert!(run("layer.rename").unwrap_err().contains("Use rename in change"));
    assert!(run("no.such").unwrap_err().contains("there is no command"));
    assert!(run("layer.clear_parent").unwrap_err().contains("can not run now"));
    assert_eq!(run("effect.glow").unwrap()["changed_the_project"], json!(true));
}

/// Every command that is said to be for an AI either does something or says why not, in a project with a bit of
/// everything. None may leave a question on his screen.
#[test]
fn no_command_for_an_ai_waits_for_him() {
    let (mut bench, request, made) = titles();
    let one = Bench::made(&made, "one");
    let mut opened = Vec::new();
    for command in Registry::default().iter().map(|c| c.id.clone()) {
        let done = bench.call("run", json!({ "request": request, "command": command, "on": [one], "at": 20 }));
        if done.is_err_and(|why| why.contains("only opens") || why.contains("waits for the pointer, so")) {
            opened.push(command);
        }
        assert!(bench.app.requests.is_empty() && bench.app.file_requests.is_empty() && !bench.app.session.hangs);
        while bench.app.store.steps() > 1 {
            bench.app.store.undo();
        }
        if bench.project().layer(bench.project().comps().next().unwrap().draw_order()[1].id).is_none() {
            break;
        }
    }
    assert!(opened.is_empty(), "say no to these in commands.tsv: {opened:?}");
}

#[test]
fn shapes_masks_text_and_nodes_can_be_made() {
    let (mut bench, request, made) = titles();
    let (one, back) = (Bench::made(&made, "one"), Bench::made(&made, "back"));
    let done = bench.change(
        request,
        json!([
            { "do": "add_layer", "kind": "vector", "as": "v" },
            { "do": "add_part", "on": "$v", "kind": "star", "values": { "size": 300, "fill_color": "#FF8000" }, "as": "star" },
            { "do": "add_part", "on": "$v", "kind": "ellipse", "place": 0 },
            { "do": "add_mask", "layers": [back], "as": "mask" },
            { "do": "add_part", "on": "$mask", "kind": "ellipse", "values": { "size": [400, 400] } },
            { "do": "animate_text", "layer": one, "what": "opacity", "as": "letters" },
            { "do": "follow", "value": "$v/rotation", "source": format!("{one}/rotation") },
            { "do": "expression", "value": "$v/opacity", "code": "50 + 10" },
            { "do": "add_graph", "as": "graph" },
            { "do": "add_node", "graph": "$graph", "kind": "gaussian_blur", "position": [200, 0], "as": "blur" },
            { "do": "add_node", "graph": "$graph", "kind": "repeat", "position": [0, 200], "as": "again" },
            { "do": "add_part", "on": "$v", "kind": "effect_nodes", "values": { "graph": "$graph" } },
            { "do": "marker", "at": 50, "name": "Beat" },
            { "do": "group", "layers": [one, back], "name": "Both" },
            { "do": "parent", "layers": ["$v"], "to": one },
            { "do": "nest", "layers": [back], "name": "Inside" }
        ]),
    );
    let done = done.unwrap();
    let v = bench.read(&Bench::made(&done, "v"));
    assert_eq!(v["values"]["opacity"]["now"], json!(60), "{v}");
    assert_eq!(v["shapes"][1]["values"]["fill_color"], json!("#FF8000"), "{v}");
    let graph = Bench::made(&done, "graph");
    let nodes = bench.read(&graph);
    let blur = Bench::made(&done, "blur");
    assert!(done["names"]["again_end"].is_string(), "{done}");
    let ends: Vec<String> = ["in", "out"]
        .iter()
        .map(|kind| nodes["nodes"].as_array().unwrap().iter().find(|n| n["kind"] == *kind).unwrap()["ref"].to_string())
        .map(|r| r.trim_matches('"').to_owned())
        .collect();
    let wires = json!([
        { "do": "connect", "from": format!("{}/out", ends[0]), "to": format!("{blur}/in") },
        { "do": "connect", "from": format!("{blur}/out"), "to": format!("{}/in", ends[1]) },
        { "do": "expose", "value": format!("{blur}/radius"), "name": "Softness" }
    ]);
    bench.change(request, wires).unwrap();
    let nodes = bench.read(&graph);
    assert_eq!(nodes["inputs"][0]["name"], json!("Softness"), "{nodes}");
}

#[test]
fn words_find_what_the_app_can_do() {
    let mut bench = Bench::new();
    let found = bench.call("find", json!({ "words": "blur" })).unwrap();
    assert!(found["effects"].to_string().contains("gaussian_blur"), "{found}");
    let found = bench.call("find", json!({ "words": "split" })).unwrap();
    assert_eq!(found["commands"][0]["not_now"], json!(app_labels::text("reason.no_comp")), "{found}");
    assert!(bench.call("find", json!({ "in": "layer_kinds" })).unwrap()["layer_kinds"].as_array().unwrap().len() == 7);
    assert!(bench.call("find", json!({ "words": "xyzzy" })).unwrap_err().contains("nothing is called"));
}

#[test]
fn a_film_gets_a_free_name_and_his_own_choice_stays() {
    let (mut bench, request, made) = titles();
    let folder = tempfile::tempdir().unwrap();
    let start = json!({ "do": "start", "request": request, "format": "prores_4444" });
    assert!(bench.call("export", start.clone()).unwrap_err().contains("folder"));
    std::fs::write(folder.path().join("Titles.mov"), "his film").unwrap();
    bench.app.export.choice.folder = Some(folder.path().to_owned());
    bench.app.export.choice.set_divide(4);
    let his = bench.app.export.choice.clone();
    bench.call("export", start.clone()).unwrap();
    assert_eq!(bench.app.file_requests, [FileRequest::StartExport]);
    assert_ne!(bench.app.export.path, folder.path().join("Titles.mov"));
    assert_eq!((bench.app.export.chosen().kind().code(), &bench.app.export.choice), ("prores_4444", &his));
    assert_eq!(bench.app.export.chosen().divide(), 1, "his small one was not asked for");
    bench.app.export.progress = ExportProgress::Waiting;
    assert!(bench.call("export", start).unwrap_err().contains("being made already"));
    let state = bench.call("export", json!({ "do": "stop" })).unwrap();
    assert_eq!(state["films"][0]["state"], json!("stopping"));
    let _ = made;
}

#[test]
fn he_is_told_once_when_it_is_over() {
    let (mut bench, request, _) = titles();
    assert_eq!(bench.helper.working_on(), Some("Lag tre titler"));
    bench.call("finish", json!({ "request": request })).unwrap();
    bench.helper.look_after(&mut bench.app);
    assert_eq!((bench.helper.working_on(), bench.app.notices.len()), (None, 1));
    assert_eq!(bench.app.notices[0].undo, Some("edit.undo"));
    let empty = bench.begin("Bare se");
    bench.call("finish", json!({ "request": empty })).unwrap();
    assert_eq!(bench.app.notices.len(), 1, "nothing was done, so there is nothing to say");
}

#[test]
fn a_render_setup_can_be_made_from_a_comp_to_a_folder() {
    let (mut bench, request, _) = titles();
    let comp = bench.app.session.comp.map(|c| format!("comp:{}", app_project::AnyId::number(c))).unwrap();
    let nodes = json!([
        { "do": "add_graph", "makes_files": true, "as": "render" },
        { "do": "add_node", "graph": "$render", "kind": "comp_source", "as": "from" },
        { "do": "add_node", "graph": "$render", "kind": "encode", "values": { "film_kind": "hevc" }, "as": "pack" },
        { "do": "add_node", "graph": "$render", "kind": "file_output", "as": "folder" },
        { "do": "add_line", "node": "$from", "shows": comp },
        { "do": "connect", "from": "$from/out", "to": "$pack/in" },
        { "do": "connect", "from": "$pack/out", "to": "$folder/in" }
    ]);
    let done = bench.change(request, nodes).unwrap();
    let project = bench.app.store.project();
    let render = project.graphs().find(|g| g.makes_files).unwrap();
    assert_eq!(project.films(render.id).len(), 1, "{done}");
}

#[test]
fn a_clip_can_be_given_another_time_and_it_is_read_again_as_it_was_said() {
    let mut bench = Bench::new();
    let request = bench.begin("Sakte film");
    let made = bench.change(
        request,
        json!([
            { "do": "add_comp", "name": "Inner", "size": [640, 360], "fps": 25, "length": 250, "as": "inner" },
            { "do": "add_comp", "name": "Main", "size": [640, 360], "fps": 25, "length": 250, "as": "main" },
            { "do": "add_layer", "from": "$inner", "comp": "$main", "start": 25, "end": 75, "as": "clip" }
        ]),
    );
    let clip = Bench::made(&made.unwrap(), "clip");
    let time = json!([[0, 2, 0], [2, 6, 0.4], [3, 6, 0], [3, 1, 0], [5, 2, 0]]);
    bench.change(request, json!([{ "do": "set_layer", "layer": clip, "time": time }])).unwrap();
    let now = bench.read(&clip);
    assert_eq!((&now["time"], &now["frames"]), (&time, &json!([25, 150])));
    for wrong in [json!([[0, 2]]), json!([[1, 2], [2, 3]]), json!([[0, 0], [2, 11]]), json!([[0, 0], [2, 1], [1, 2]])] {
        let said = bench.change(request, json!([{ "do": "set_layer", "layer": clip, "time": wrong }]));
        assert!(said.unwrap_err().contains("time"));
    }
}

#[test]
fn a_clip_can_be_faded_at_both_ends_in_seconds() {
    let mut bench = Bench::new();
    let request = bench.begin("Fade");
    let made = bench.change(
        request,
        json!([
            { "do": "add_comp", "name": "Inner", "size": [640, 360], "fps": 25, "length": 250, "as": "inner" },
            { "do": "add_comp", "name": "Main", "size": [640, 360], "fps": 25, "length": 250, "as": "main" },
            { "do": "add_layer", "from": "$inner", "comp": "$main", "start": 0, "end": 100, "as": "clip" }
        ]),
    );
    let clip = Bench::made(&made.unwrap(), "clip");
    bench.change(request, json!([{ "do": "set_layer", "layer": clip, "fade_in": 1.0, "fade_out": 2.0 }])).unwrap();
    let now = bench.read(&clip);
    assert_eq!([now["fade_in"].as_f64(), now["fade_out"].as_f64()], [Some(1.0), Some(2.0)]);
    bench.change(request, json!([{ "do": "set_layer", "layer": clip, "fade_in": 0 }])).unwrap();
    assert!(bench.read(&clip).get("fade_in").is_none());
}
