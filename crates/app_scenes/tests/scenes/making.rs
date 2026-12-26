use crate::bench::{Bench, at, count_facts, counted, exact, film, near, seen, viewer, wait};
use app_media::Picture;
use app_project::{Address, Eval, LayerKind, Moment, Name, Place, Prop, ScenePass, Span, Store, Value};
use app_render::MediaPictures;
use app_scenes::{SceneLink, SceneProgram, SceneSetup, SceneSpace, runs};
use app_time::{Fps, Frame};
use std::sync::Arc;

#[test]
fn a_scene_says_what_it_is() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let scenes = link.look_into(&bench.file).unwrap();
    assert_eq!(scenes.iter().find(|s| s.name == "Count"), Some(&count_facts()));
    assert_eq!(scenes.iter().find(|s| s.name == "Marks").unwrap().cameras, ["Eye"]);
}

#[test]
fn a_scene_at_half_size_gives_pictures_of_half_the_size() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let half = link.look_into(&bench.file).unwrap().into_iter().find(|s| s.name == "Half").unwrap();
    assert_eq!((half.size, half.agx), ([32, 18], false));
    let item = bench.item(&half, None, ScenePass::Picture);
    assert_eq!(seen(&viewer(&link), &item, 0).unwrap().size(), [32, 18]);
    assert_eq!(film(&link).picture(&item, Frame(1)).unwrap().unwrap().size(), [32, 18]);
}

#[test]
fn each_frame_is_the_right_one_and_is_there_after_a_restart_without_the_program() {
    let Some(bench) = Bench::new() else { return };
    let item = bench.count(None, ScenePass::Picture);
    let link = bench.link();
    let window = viewer(&link);
    assert!(window.picture(&item, Frame(0)).is_none(), "the window never waits");
    for frame in [0, 39, 17, 18] {
        let picture = seen(&window, &item, frame).unwrap();
        assert_eq!(picture.size(), [64, 36]);
        near(at(&picture, 5, 5), counted(101 + frame));
        near(at(&picture, 60, 30), [0.0; 4]);
    }
    // From another camera of the same scene there is nothing to see.
    let away = seen(&window, &bench.count(Some("Away"), ScenePass::Picture), 3).unwrap();
    near(at(&away, 5, 5), [0.0; 4]);
    drop(window);

    // The export gets finished ones, exactly these.
    for frame in [4, 39] {
        let picture = film(&link).picture(&item, Frame(frame)).unwrap().unwrap();
        exact(at(&picture, 5, 5), counted(101 + frame));
    }
    drop(link);

    let none = SceneSetup { program: Some(SceneProgram::at("/no/such/program")), ..bench.setup() };
    let link = Arc::new(SceneLink::start(none).unwrap());
    let picture = seen(&viewer(&link), &item, 17).unwrap();
    near(at(&picture, 5, 5), counted(118));
    exact(at(&film(&link).picture(&item, Frame(4)).unwrap().unwrap(), 5, 5), counted(105));
}

#[test]
fn passes_are_numbers_and_come_when_they_are_asked_for() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let window = viewer(&link);
    near(at(&seen(&window, &bench.count(None, ScenePass::Picture), 0).unwrap(), 5, 5), counted(101));
    let see = |pass| seen(&window, &bench.count(None, pass), 0).unwrap();
    let depth = see(ScenePass::Depth);
    assert!((at(&depth, 31, 18)[0] - 10.0).abs() < 0.1, "{:?}", at(&depth, 31, 18));
    assert!(at(&depth, 60, 18)[0] > 60_000.0, "the sky is as far away as can be");
    near(at(&see(ScenePass::Normal), 5, 5), [0.0, -1.0, 0.0, 1.0]);
    near(at(&see(ScenePass::Glow), 5, 5), counted(101));
    for pass in ScenePass::ALL {
        assert_eq!(see(pass).size(), [64, 36], "{pass:?}");
    }
}

#[test]
fn only_what_is_used_is_made_and_the_viewer_goes_over_to_it() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let mut store = Store::default();
    let new = count_facts().media(&bench.file, None, ScenePass::Picture);
    let comp = store
        .edit("media.import", Place::default(), |e| {
            let media = e.add_scenes(vec![new], None, 0)[0];
            let fps = count_facts().fps;
            let comp = e.add_comp(Name::own("Film"), [64, 36], fps, Frame(5));
            let track = e.comp(comp)?.tracks[0].id;
            let kind = LayerKind::Video { media };
            let span = Span { start: Frame(1), end: Frame(4) };
            e.add_layer(comp, track, span, kind, Name::Word("test".into()))?;
            Ok(comp)
        })
        .unwrap();
    let project = store.project();
    let used = runs(project, comp, project.comp(comp).unwrap().range);
    assert_eq!(used[0].ranges(), std::iter::once(101..=103).collect::<Vec<_>>());
    let item = project.media().next().unwrap().clone();
    let quick = seen(&viewer(&link), &item, 0).unwrap();
    let round = link.round();
    link.make_finals(&used);
    wait("the finals", || (link.finals().done == 3).then_some(()));
    assert!(link.not_made(&used).is_empty());
    assert_ne!(link.round(), round, "the viewer is told that there is a better one");
    let finished = seen(&viewer(&link), &item, 0).unwrap();
    assert!(!Arc::ptr_eq(&quick, &finished));
}

/// The middle of all that shines, in a comp of 1920 x 1080.
fn shines(picture: &Picture) -> [f64; 2] {
    let (mut sum, mut all) = ([0.0, 0.0], 0.0);
    for (x, y) in (0..180).flat_map(|y| (0..320).map(move |x| (x, y))) {
        let weight = f64::from(at(picture, x, y)[3]);
        all += weight;
        sum = [sum[0] + (x as f64 + 0.5) * weight, sum[1] + (y as f64 + 0.5) * weight];
    }
    sum.map(|n| n / all * 6.0)
}

fn close(is: [f64; 2], shown: [f64; 2]) {
    assert!((is[0] - shown[0]).hypot(is[1] - shown[1]) < 3.0, "{is:?} should be {shown:?}");
}

#[test]
fn the_camera_and_an_empty_are_where_the_picture_shows_them() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let scenes = link.look_into(&bench.file).unwrap();
    let scene = |name: &str| bench.item(scenes.iter().find(|s| s.name == name).unwrap(), None, ScenePass::Picture);
    let item = scene("Shifted");
    let tracks = link.tracks(&item).unwrap();
    let space = SceneSpace { size: [1920.0, 1080.0], per_unit: 100.0 };
    let camera = tracks.camera(space, 1.0);
    let (name, places) = tracks.empties(space).next().unwrap();
    assert_eq!((name, camera.len(), places.len()), ("Mark.001", 3, 3));
    for (frame, (lens, place)) in camera.iter().zip(places).enumerate() {
        let picture = seen(&viewer(&link), &item, frame as i64).unwrap();
        let view = lens.view(space.size);
        close(view.project(place.at).unwrap(), shines(&picture));
        assert!((lens.focus.unwrap() - view.depth(place.at)).abs() < 0.5);
        assert!((lens.focal - 40.0).abs() < 1e-3);
    }
}

/// In a comp of twice the rate, cut in from its second frame on.
#[test]
fn they_become_layers_that_follow_the_picture() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let marks = link.look_into(&bench.file).unwrap().into_iter().find(|s| s.name == "Marks").unwrap();
    let tracks = link.tracks(&bench.item(&marks, None, ScenePass::Picture)).unwrap();
    let mut store = Store::default();
    let new = marks.media(&bench.file, None, ScenePass::Picture);
    let step = 1.0 / marks.fps.per_second();
    let twice = Fps::new(48, 1).unwrap();
    let (comp, made) = store
        .edit("scene.add_layers", Place::default(), |e| {
            let media = e.add_scenes(vec![new], None, 0)[0];
            let comp = e.add_comp(Name::own("Film"), [1920, 1080], twice, Frame(20));
            let track = e.comp(comp)?.tracks[0].id;
            let span = Span { start: Frame(10), end: Frame(14) };
            let shown = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
            e.layer(shown)?.source_start = step;
            // As he puts it there: it fills the comp.
            let fills = 1920.0 / f64::from(marks.size[0]) * 100.0;
            *e.prop(&Address::layer(shown, "scale"))? = Prop::fixed(Value::Pair([fills; 2]));
            Ok((comp, tracks.add_layers(e, shown)?))
        })
        .unwrap();
    let project = store.project();
    let kinds: Vec<_> = made.iter().map(|id| project.layer(*id).unwrap().kind.code()).collect();
    assert_eq!(kinds, ["camera", "empty"]);
    assert!(project.layer(made[1]).unwrap().name.is_renamed(), "it has the name from there");
    let item = project.media().next().unwrap().clone();
    let (eval, home) = (Eval::new(project), project.comp(comp).unwrap());
    for (frame, scene_frame) in [(10, 1), (11, 1), (12, 2), (13, 2)] {
        let moment = Moment::new(comp, Frame(frame));
        let (view, mark) = (eval.view(home, moment), eval.anchor_spot(made[1], moment));
        close(view.project(mark).unwrap(), shines(&seen(&viewer(&link), &item, scene_frame).unwrap()));
        assert!((eval.focus(home, moment).unwrap().distance - view.depth(mark)).abs() < 0.5);
    }
}
