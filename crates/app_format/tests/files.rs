//! What is saved comes back, old files keep opening, and a damaged file never brings the app down.

#![cfg(test)]

use app_format::{About, Autosave, FORMAT, FileError, open, read, save, write};
use app_project::content::{BrushStroke, Contour, Curves, Drawing, Font, Gradient, Path, PathPoint, StyledText};
use app_project::graph::{AssetLink, Clock, Flat, Flow, IN, NameFacts, OUT, Socket};
use app_project::{
    Address, AnyId, ClipTime, CompId, Driver, Edit, EditError, EntryKind, Expression, Family, FileAbout, Filing,
    Filter, Handle, LayerId, LayerKind, MediaFacts, MediaKind, Name, NewMedia, Place, Prop, Resolution, Rule,
    ScenePass, SceneSource, SoundAbout, Span, Store, Swing, SwingKind, Thing, Value,
};
use app_time::{Fps, Frame};
use serde_json::json;
use std::fs;
use std::path;
use std::time::{Duration, Instant};

/// One of everything the format knows. Add to it when the format learns something new.
fn everything() -> Store {
    let mut store = Store::default();
    store.edit("setup", Place::default(), fill).unwrap();
    store
}

fn ease_a_movement(e: &mut Edit<'_>, position: &Address) -> Result<(), EditError> {
    e.add_key(position, Frame(0))?;
    e.set_key(position, Frame(50), &Value::Pair([0.1, -3.5]))?;
    let ease = Handle { time: 0.3, value: 0.0 };
    e.prop(position)?.keys[0].after = vec![ease; 2];
    e.set_key(position, Frame(80), &Value::Pair([10.0, 20.0]))?;
    let swing = Swing { kind: SwingKind::Bounce, size: 0.4, times: 2, reversed: true };
    e.prop(position)?.keys[1].swings = vec![None, Some(swing)];
    Ok(())
}

fn a_film_setup(e: &mut Edit<'_>, comp: CompId) -> Result<(), EditError> {
    let films = e.new_file_graph(Name::own("Social"), Fps::FPS_25)?;
    let mut last = None;
    for (kind, x) in [("comp_source", 0.0), ("media_source", 0.0), ("crop_frame", 200.0), ("resize", 400.0)]
        .into_iter()
        .chain([("encode", 600.0), ("film_name", 800.0), ("file_output", 1000.0)])
    {
        let node = e.add_node(films, kind, [x, 0.0])?;
        if kind == "comp_source" {
            let line = e.add_line(films, node, Flow::Any, None)?;
            e.item(node)?.params.insert(line.as_str(), Prop::fixed(Value::Ref(Some(Thing::Comp(comp)))));
        } else if kind == "film_name" {
            e.add_line(films, node, Flow::Any, None)?;
        }
        if let Some(last) = last.filter(|_| kind != "media_source") {
            e.link(films, &Socket::new(last, OUT), &Socket::new(node, IN))?;
        }
        last = if kind == "media_source" { last } else { Some(node) };
    }
    Ok(())
}

fn a_painting(e: &mut Edit<'_>, comp: CompId, on: LayerId) -> Result<(), EditError> {
    let painting = e.add_painting(comp, Name::next("painting", std::iter::empty()), Some(on))?;
    let strokes = e.add_item(Thing::Mask(painting), Family::Shape, "strokes")?;
    let points = vec![[1.0, 2.0, 0.5], [30.0, 40.0, 1.0]];
    let stroke =
        BrushStroke { erase: false, size: 8.0, hardness: 0.5, opacity: 1.0, flow: 1.0, color: [0.5; 4], points };
    let drawing = Value::Drawing(Drawing { strokes: vec![stroke.into()] }.into());
    e.set_key(&Address::new(Thing::Item(strokes), "drawing"), Frame(0), &drawing)?;
    let paint = e.add_item(Thing::Layer(on), Family::Effect, "paint")?;
    let shows = Address::new(Thing::Item(paint), "painting");
    e.change_value(&shows, Frame(0), &Value::Ref(Some(Thing::Mask(painting))), false)
}

fn fill(e: &mut Edit<'_>) -> Result<(), EditError> {
    let span = |start, end| Span { start: Frame(start), end: Frame(end) };
    let film = Fps::new(24000, 1001).unwrap();
    let inner = e.add_comp(Name::own("Inner"), [640, 360], film, Frame(48));
    let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250));
    let low = e.comp(comp)?.tracks[0].id;
    let high = e.add_track(comp, Some(low))?;
    let facts =
        MediaFacts { kind: MediaKind::Video, size: [3840, 2160], fps: Some(film), seconds: 12.5, has_sound: true };
    let clip = e.add_media("A001", "D:/clips/A001.mov", facts.clone());
    let bin = e.add_bin(None);
    let inner_bin = e.add_bin(Some(bin));
    let sound = Some(SoundAbout { rate: 48000, channels: 2 });
    let about = FileAbout { format: "prores".into(), alpha: true, bytes: 123_456, sound };
    let color_profile = Some("slog3_sgamut3cine".into());
    let file = NewMedia { path: "D:/clips/A002.mov".into(), facts, about, color_profile };
    let scene = SceneSource { scene: "Shot 3".into(), camera: Some("Low".into()), pass: ScenePass::Depth, first: 1001 };
    e.add_scenes(vec![(NewMedia { path: "D:/3d/shot.blend".into(), ..file.clone() }, scene)], None, 1_766_000_000);
    let filed = e.add_files(vec![file], Some(inner_bin), 1_766_000_000)[0];
    e.color(filed)?.picked = Some("rec709".into());
    e.color(filed)?.soft_highlights = false;
    *e.filing(Thing::Comp(comp))? =
        Filing { bin: Some(bin), label: Some("red".into()), favorite: true, ..Filing::default() };
    let filters = vec![
        Filter::Kind(EntryKind::Video),
        Filter::Resolution(Resolution::Uhd),
        Filter::Upright,
        Filter::Rate(film),
        Filter::LongerThan(1.5),
        Filter::ShorterThan(60.0),
        Filter::Used(false),
        Filter::Favorite,
        Filter::Missing,
        Filter::Alpha,
        Filter::AddedWithin(2),
        Filter::Label("red".into()),
        Filter::Bin(inner_bin),
        Filter::NoBin,
    ];
    e.add_smart_bin(Rule { words: "coast".into(), filters });
    let solid = e.add_layer(comp, low, span(0, 100), LayerKind::Solid, Name::next("solid", std::iter::empty()))?;
    let video = e.add_layer(comp, high, span(0, 100), LayerKind::Video { media: clip }, Name::Source)?;
    let nested = e.add_layer(comp, high, span(100, 120), LayerKind::Comp { comp: inner }, Name::own("Mine"))?;
    e.layer(video)?.parent = Some(solid);
    e.layer(nested)?.source_start = 0.5;
    e.layer(nested)?.place = 1;
    e.layer(nested)?.time = ClipTime::through(&[[0.0, 0.5, 0.0], [0.5, 1.5, 0.1], [1.0, 1.5, 0.0]]).unwrap();
    let position = Address::layer(solid, "position");
    ease_a_movement(e, &position)?;
    let follow = Driver { component: Some(1), source: position, source_component: Some(0) };
    e.add_driver(&Address::layer(video, "scale"), follow)?;
    let code =
        Expression { source: "@0 * 2".to_owned(), refs: vec![Some(Thing::Layer(solid))], enabled: true, seed: None };
    e.prop(&Address::layer(video, "rotation"))?.expression = Some(code);
    let blur = e.add_item(Thing::Layer(solid), Family::Effect, "gaussian_blur")?;
    let mask = e.add_mask(comp, Name::next("mask", std::iter::empty()), Some(solid))?;
    a_painting(e, comp, solid)?;
    let glow = e.add_graph(Name::own("Glow"), Fps::FPS_25);
    e.graph(glow)?.asset = Some(AssetLink { number: "0f".into(), linked: true, version: "7".into() });
    a_film_setup(e, comp)?;
    e.track(low)?.color = Some("violet".into());
    e.rename(Thing::Track(high), "Titles")?;
    for (start, kind, part) in [
        (0, LayerKind::Text, Some((Family::Animator, "letters"))),
        (100, LayerKind::Vector, Some((Family::Shape, "outline"))),
        (200, LayerKind::Paint, None),
    ] {
        let over = e.add_track(comp, None)?;
        let layer = e.add_layer(comp, over, span(start, start + 50), kind, Name::Source)?;
        if let Some((family, kind)) = part {
            e.add_item(Thing::Layer(layer), family, kind)?;
        }
    }
    let over = e.add_track(comp, None)?;
    let camera = e.add_layer(comp, over, span(0, 50), LayerKind::Camera, Name::next("camera", std::iter::empty()))?;
    for (param, value) in [
        ("position_z", Value::Number(-900.5)),
        ("look_at", Value::Ref(Some(Thing::Layer(solid)))),
        ("dof", Value::Bool(true)),
    ] {
        e.change_value(&Address::layer(camera, param), Frame(0), &value, false)?;
    }
    e.change_value(&Address::layer(solid, "three_d"), Frame(0), &Value::Bool(true), false)?;
    // The big values, as values this version does not know the place of.
    let point = PathPoint { at: [1.0, 2.0], ..PathPoint::default() };
    let path = Path { contours: vec![Contour { closed: true, points: vec![point; 3] }] };
    let points = vec![[1.0, 2.0, 0.5]];
    let stroke =
        BrushStroke { erase: true, size: 9.0, hardness: 0.5, opacity: 1.0, flow: 0.2, color: [1.0; 4], points };
    for (key, value) in [
        ("a", Value::Ref(Some(Thing::Mask(mask)))),
        ("b", Value::Path(path.into())),
        ("c", Value::Gradient(Gradient::black_to_white().into())),
        ("d", Value::Curves(Curves::straight().into())),
        ("e", Value::StyledText(StyledText::plain("Title").into())),
        ("f", Value::Font(Font::built_in().into())),
        ("g", Value::Tags(vec!["ss01".into(), "tnum".into()].into())),
        ("h", Value::Drawing(Drawing { strokes: vec![stroke.into()] }.into())),
    ] {
        e.item(blur)?.params.insert(key, Prop::fixed(value));
    }
    Ok(())
}

#[test]
fn what_is_saved_comes_back() {
    let store = everything();
    let text = write(store.project()).unwrap();
    let back = read(&text).unwrap();
    assert_eq!(back.store.project(), store.project());
    assert_eq!(write(back.store.project()).unwrap(), text, "saving twice gives the same file");
}

/// The files in `tests/files` are what Magnus has on his disk. They are never changed or removed; `cargo xtask rules`
/// knows their fingerprints. A new file is added for each `FORMAT`, and when the format has learnt a lot:
/// `CREATE_TEST_FILE=<name> cargo test -p app_format`, then its line in `tests/files/fingerprints.tsv`.
#[test]
fn files_from_every_version_still_open() {
    let folder = path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files");
    if let Some(name) = std::env::var_os("CREATE_TEST_FILE") {
        let new = folder.join(name).with_extension("create");
        assert!(!new.exists(), "a test file is never changed");
        fs::write(&new, write(everything().project()).unwrap()).unwrap();
    }
    let files = fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path());
    let files: Vec<_> = files.filter(|p| p.extension().is_some_and(|e| e == "create")).collect();
    let formats: std::collections::BTreeSet<u64> = files
        .iter()
        .map(|file| {
            let opened = open(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            assert!(opened.store.project().comps().count() >= 2);
            assert!(opened.store.repaired().is_empty(), "{:?}", opened.store.repaired());
            // Saved again and opened again, nothing has changed.
            let again = read(&write(opened.store.project()).unwrap()).unwrap();
            assert_eq!(again.store.project(), opened.store.project());
            opened.format
        })
        .collect();
    assert!((1..=FORMAT).all(|f| formats.contains(&f)), "every format needs a test file");
}

/// The movement he made before handles were shares: both numbers of the position, eased out of the first key.
#[test]
fn a_movement_from_format_1_is_the_same_on_every_frame() {
    let file = path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files/format-1.create");
    let store = open(&file).unwrap().store;
    let project = store.project();
    let is_eased = |at: &Address| project.prop(at).is_some_and(|p| p.keys.iter().any(|k| !k.after.is_empty()));
    let all = project.comps().flat_map(|c| c.layers().map(|l| Address::layer(l.id, "position")));
    let at = all.into_iter().find(is_eased).unwrap();
    let Value::Pair([x, y]) = project.value(&at, Frame(20)).unwrap() else { panic!() };
    // As that version drew it: the time is 3(1-t)²t·0.3 + 3(1-t)t² + t³ = 0.4, the way 3(1-t)t² + t³.
    let t = (0..=1_000_000).map(|i| f64::from(i) / 1e6);
    let t = t.min_by_key(|t| {
        let s = 1.0 - t;
        (((3.0 * s * s * t * 0.3 + 3.0 * s * t * t + t * t * t) - 0.4).abs() * 1e12) as u64
    });
    let t = t.unwrap();
    let done = 3.0 * (1.0 - t) * t * t + t * t * t;
    assert!((x - (960.0 + (0.1 - 960.0) * done)).abs() < 0.01, "{x}");
    assert!((y - (540.0 + (-3.5 - 540.0) * done)).abs() < 0.01, "{y}");
}

/// An Output of format 2, with a size, a name and a folder of its own, and the number a graph had in the library.
#[test]
fn an_output_from_format_2_makes_the_same_film() {
    let node = |id: u32, kind: &str, params: serde_json::Value| json!({ "id": id, "kind": kind, "enabled": true, "params": params });
    let one = |kind: &str, value: serde_json::Value| json!({ "base": { kind: value } });
    let mut output = node(
        12,
        "file_output",
        json!({
            "film_kind": one("choice", json!("prores_4444")),
            "film_size": one("choice", json!("own")),
            "canvas_size": one("pair", json!([1080.0, 1350.0])),
            "frame_fit": one("choice", json!("fill")),
            "film_range": one("choice", json!("own")),
            "range_first": one("number", json!(10.0)),
            "range_last": one("number", json!(19.0)),
            "film_sound": one("bool", json!(false)),
            "file_name": one("text", json!("")),
            "file_folder": one("text", json!("D:/films")),
        }),
    );
    output["name"] = json!({ "own": "Square" });
    let mut store = Store::default();
    let add = |e: &mut Edit<'_>| Ok(e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250)));
    store.edit("setup", Place::default(), add).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(&write(store.project()).unwrap()).unwrap();
    let comp = file["project"]["comps"].as_object().unwrap().keys().next_back().unwrap().parse::<u64>().unwrap();
    let source = node(11, "comp_source", json!({ "comp": one("ref", json!({ "comp": comp })) }));
    file["format"] = json!(2);
    file["project"]["next_id"] = json!(100);
    file["project"]["graphs"] = json!({ "10": {
        "id": 10, "name": { "own": "Films" }, "fps": [25, 1], "makes_files": true,
        "items": { "node": [source, output] },
        "places": { "11": [0.0, 0.0], "12": [300.0, 40.0] },
        "links": [{ "from": { "node": 11, "key": "out" }, "to": { "node": 12, "key": "in" } }],
    } });
    file["project"]["graphs"]["20"] = json!({ "id": 20, "name": { "own": "Glow" }, "fps": [25, 1], "library": "1f" });
    let opened = read(&file.to_string()).unwrap();
    let project = opened.store.project();
    let graph = project.graphs().find(|g| g.makes_files).unwrap();
    let link = project.graphs().find_map(|g| g.asset.clone());
    assert_eq!(link, Some(AssetLink { number: "1f".into(), linked: false, version: "".into() }));
    let films = project.films(graph.id);
    assert_eq!(films.len(), 1);
    let facts = project.film_facts(&films[0]).unwrap();
    assert_eq!((facts.size, facts.range), ([1080, 1350], Span { start: Frame(10), end: Frame(20) }));
    assert_eq!((&*facts.kind, films[0].output.node.number()), ("prores_4444", 12));
    let flat = Flat::of_film(project, &films[0]).unwrap();
    let about = NameFacts { film: &facts, original: "Main", workflow: "Films", clock: Clock::default(), version: 1 };
    assert_eq!(flat.name_after(&facts.way, &about), "Main Square");
    assert_eq!(flat.setting(&films[0].output, "file_folder"), Some(Value::Text("D:/films".into())));
    assert_eq!(flat.setting(&facts.encode, "film_sound"), Some(Value::Bool(false)));
}

#[test]
fn a_file_from_a_newer_app_is_not_opened_and_never_ruined() {
    let good = write(everything().project()).unwrap();
    let newer = good.replacen("\"muted\": false", "\"muted\": false, \"speed\": 2.0", 1);
    assert_ne!(newer, good);
    assert!(matches!(read(&newer), Err(FileError::TooNew { .. })));
    let newer = good.replacen(&format!("\"format\": {FORMAT}"), "\"format\": 999", 1);
    assert!(matches!(read(&newer), Err(FileError::TooNew { .. })));
}

#[test]
fn values_outside_todays_ranges_are_brought_inside() {
    let good = write(everything().project()).unwrap();
    let odd = good.replacen("\"choice\": \"normal\"", "\"choice\": \"gone\"", 1);
    let odd = odd.replacen("\"number\": 10.0", "\"number\": 99999.0", 1);
    let opened = read(&odd).unwrap();
    let mut repaired = opened.store.repaired().to_vec();
    repaired.sort();
    assert_eq!(repaired, ["blend", "radius"]);
}

#[test]
fn damaged_files_give_an_error() {
    let good = write(everything().project()).unwrap();
    for cut in (0..good.len()).step_by(97) {
        assert!(read(&good[..cut]).is_err());
    }
    for (from, to) in [("1920", "0"), ("250", "-1")] {
        let bad = good.replace(from, to);
        assert_ne!(bad, good);
        assert!(matches!(read(&bad), Err(FileError::Broken(_))), "{from} -> {to}");
    }
}

#[test]
fn saving_replaces_the_file_as_a_whole() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("film.create");
    save(Store::default().project(), &path).unwrap();
    save(everything().project(), &path).unwrap();
    assert_eq!(open(&path).unwrap().store.project(), everything().project());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1, "nothing is left lying beside it");
}

#[test]
fn a_file_in_an_old_format_is_kept_beside_the_new_one() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("film.create");
    let old = write(everything().project()).unwrap().replacen(&format!("\"format\": {FORMAT}"), "\"format\": 0", 1);
    fs::write(&path, &old).unwrap();
    for _ in 0..2 {
        save(Store::default().project(), &path).unwrap();
        assert_eq!(fs::read_to_string(folder.path().join("film.format-0.create")).unwrap(), old);
    }
    assert_eq!(open(&path).unwrap().store.project(), Store::default().project());
}

#[test]
fn work_is_written_down_also_while_a_colour_picker_stands_open() {
    let folder = tempfile::tempdir().unwrap();
    let mut store = everything();
    let mut autosave = Autosave::start(folder.path(), &store).unwrap();
    store.begin_drag("test", Place::default()).unwrap();
    store.drag(|e| Ok(e.add_comp(Name::own("New"), [64, 64], Fps::FPS_25, Frame(10)))).unwrap();
    let start = Instant::now();
    assert!(autosave.due(&store, About::default, start).is_none());
    assert!(autosave.due(&store, About::default, start + Duration::from_secs(6)).is_some());
}

#[test]
fn what_a_dead_app_left_without_work_is_swept_away() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["work-1.lock", "work-1.saving", "work-2.lock", "work-2.create"] {
        fs::write(folder.path().join(name), "").unwrap();
    }
    let mine = Autosave::start(folder.path(), &Store::default()).unwrap();
    let mut left: Vec<_> = fs::read_dir(folder.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left[1..], ["work-2.create", "work-2.lock"], "what has work in it stays");
    mine.finish().unwrap();
}

#[test]
fn a_crash_leaves_the_work_and_a_normal_close_does_not() {
    let folder = tempfile::tempdir().unwrap();
    let store = everything();
    let film = path::Path::new("D:/film.create");
    let about = || About { work_on: Some(film.to_path_buf()), number: 7, ..About::default() };
    let mut autosave = Autosave::start(folder.path(), &Store::default()).unwrap();
    let start = Instant::now();
    assert!(autosave.due(&store, about, start).is_none(), "not on every change");
    let work = autosave.due(&store, about, start + Duration::from_secs(6)).unwrap();
    work.write().unwrap();
    assert!(autosave.due(&store, about, start + Duration::from_secs(60)).is_none(), "nothing new to write");
    assert!(Autosave::left_behind(folder.path()).is_empty(), "that app is still running");

    drop(autosave); // a crash
    let next = Autosave::start(folder.path(), &Store::default()).unwrap();
    let found = Autosave::left_behind(folder.path());
    assert_eq!(found.len(), 1);
    let project = found[0].project.as_ref().unwrap();
    assert_eq!(project.store.project(), store.project());
    assert_eq!(project.about, about());

    next.finish().unwrap();
    assert_eq!(Autosave::left_behind(folder.path()).len(), 1, "a normal close never touches the work of a crash");
}

#[test]
fn a_value_that_came_later_gets_its_default() {
    let mut file: serde_json::Value = serde_json::from_str(&write(everything().project()).unwrap()).unwrap();
    let mut gone = 0;
    for comp in file["project"]["comps"].as_object_mut().unwrap().values_mut() {
        for layer in comp["layers"].as_object_mut().unwrap().values_mut() {
            gone += usize::from(layer["params"].as_object_mut().unwrap().remove("opacity").is_some());
        }
    }
    assert_eq!(gone, 6);
    assert_eq!(read(&file.to_string()).unwrap().store.project(), everything().project());
}
