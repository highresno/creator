//! From a film to a layer that stands in it, as the panels do it: track the camera, pick points, set the floor, put a
//! layer on a point. The film is made here, so where the camera was is known.

#![cfg(test)]

#[path = "room_film/mod.rs"]
mod room_film;

use app_commands::{App, Registry, RoomDot};
use app_media::look_into;
use app_project::content::Survey;
use app_project::schema::{IN_SPACE, SURVEY_LENGTH};
use app_project::{Address, Family, LayerId, LayerKind, Name, Span, Thing, Value};
use app_survey::{SurveyLink, straightened};
use app_time::Frame;
use room_film::{FRAMES, REACH, SIZE, Stand, camera};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where a place in the room is seen on the film.
fn sees(camera: &Stand, [x, y, z]: [f64; 3]) -> [f64; 2] {
    let ((nod, along), (sin, cos)) = (camera.nod, camera.turn);
    let (x, y) = (x - camera.at[0], y - camera.at[1]);
    let (x, z) = (x * cos - z * sin, x * sin + z * cos);
    let (y, z) = (y * along - z * nod, y * nod + z * along);
    [x / z * REACH + 240.0, y / z * REACH + 135.0]
}

/// The film fills the comp, from the start of it, and is picked.
fn app(folder: &std::path::Path) -> (App, LayerId) {
    let path = room_film::write(folder);
    let mut app = App::default();
    run(&mut app, "comp.new");
    let (comp, track, width) = app.comp().map(|c| (c.id, c.tracks[0].id, f64::from(c.size[0]))).unwrap();
    let facts = look_into(&path).unwrap().facts;
    let made = app.store.edit("add", app.place(), |e| {
        let media = e.add_media("film", &path.to_string_lossy(), facts);
        let span = Span { start: Frame(0), end: Frame(FRAMES) };
        let layer = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
        let scale = Value::Pair([width / f64::from(SIZE[0]) * 100.0; 2]);
        e.change_value(&Address::layer(layer, "scale"), Frame(0), &scale, false)?;
        Ok(layer)
    });
    let film = made.unwrap();
    app.surveys.start(Arc::new(SurveyLink::new(folder.join("points"), || {})));
    app.pick([film]);
    (app, film)
}

fn run(app: &mut App, command: &str) {
    Registry::default().run(command, app).unwrap_or_else(|why| panic!("{command}: {why:?}"));
}

fn why_not(app: &App, command: &str) -> Option<&'static str> {
    Registry::default().why_not(command, app).map(|why| why.0)
}

fn wait(app: &mut App, survey: LayerId) {
    let began = Instant::now();
    while app.surveys.part(survey).is_some() {
        app.look_after_files();
        assert!(began.elapsed() < Duration::from_secs(120), "it never ends");
        std::thread::sleep(Duration::from_millis(5));
    }
    let said: Vec<_> = app.notices.iter().map(|n| n.label).collect();
    assert!(said.is_empty(), "{said:?}");
}

/// What lies there in the first frame, in the room of the test: right, down and away.
fn place_of(app: &App, dot: &RoomDot) -> [f64; 3] {
    let scale = f64::from(app.comp().unwrap().size[0]) / f64::from(SIZE[0]);
    let [x, y] = [dot.at[0] / scale - 240.0, dot.at[1] / scale - 135.0].map(|n| n / REACH);
    let floor = 1.5 / y;
    let far = if floor > 0.0 && floor < 9.0 { floor } else { 9.0 };
    [x * far, y * far, far]
}

/// How far the dots typically are from where these places in the room are seen, in pixels of the film.
fn typical_miss(dots: &[RoomDot], wide: f64, places: &[(u32, [f64; 3])], known: &Survey, frame: i64) -> f64 {
    let size = SIZE.map(f64::from);
    let miss = |(point, place): &(u32, [f64; 3])| {
        let dot = dots.iter().find(|dot| dot.point == *point)?;
        let [x, y] = straightened(known, size, sees(&camera(frame), *place));
        Some((dot.at[0] / wide - x).hypot(dot.at[1] / wide - y))
    };
    let mut all: Vec<_> = places.iter().filter_map(miss).collect();
    all.sort_by(f64::total_cmp);
    assert!(all.len() > 8, "{all:?}");
    all[all.len() / 2]
}

#[test]
fn a_layer_on_a_point_stays_on_it_through_the_film() {
    let folder = tempfile::tempdir().unwrap();
    let (mut app, film) = app(folder.path());
    run(&mut app, "survey.new");
    let survey = app.session.active.unwrap();
    assert_eq!(why_not(&app, "survey.camera"), Some("not_solved"));
    assert_eq!(why_not(&app, "survey.solve"), Some("already_running"));
    wait(&mut app, survey);
    let known = app.store.project().layer(survey).unwrap().survey().unwrap().clone();
    let reach = known.lens.unwrap().reach * f64::from(SIZE[0]);
    assert!((reach - REACH).abs() < REACH * 0.03, "{reach}");
    assert!(!known.only_turns && known.stands.len() == FRAMES as usize);
    let errors = app.survey_frames(survey);
    assert!(errors.iter().all(|f| f.error < 1.0), "{errors:?}");
    assert_eq!([errors[0].ends[0], errors[errors.len() - 1].ends[1]], [0.0, FRAMES as f64]);

    // Points on the floor, far from each other.
    let dots = app.room_dots();
    let on_floor: Vec<_> = dots
        .iter()
        .filter(|d| {
            let [x, y, z] = place_of(&app, d);
            let is_on_box = z > 4.9 && (x * 5.0 / z - 0.8).abs() < 1.1;
            (y - 1.5).abs() < 1e-6 && z < 8.0 && !is_on_box
        })
        .copied()
        .collect();
    assert!(on_floor.len() > 8, "{} of {}", on_floor.len(), dots.len());
    let left = on_floor.iter().min_by(|a, b| a.at[0].total_cmp(&b.at[0])).unwrap();
    let right = on_floor.iter().max_by(|a, b| a.at[0].total_cmp(&b.at[0])).unwrap();
    let floor: Vec<_> = on_floor.iter().map(|d| (survey, d.point)).collect();
    app.pick_room_points(&floor[..2], false);
    assert_eq!(why_not(&app, "survey.floor"), Some("three_points"));
    app.pick_room_points(&floor, false);
    run(&mut app, "survey.floor");
    assert_eq!(why_not(&app, "survey.floor"), Some("already_there"));
    app.pick_room_points(&[(survey, left.point), (survey, right.point)], false);
    run(&mut app, "survey.distance");
    app.store
        .edit("long", app.place(), |e| {
            e.change_value(&Address::layer(survey, SURVEY_LENGTH), Frame(0), &Value::Number(1000.0), false)
        })
        .unwrap();

    app.pick_room_points(&[(survey, left.point), (survey, right.point)], false);
    run(&mut app, "survey.put_empty");
    let empties: Vec<_> = app.targets();
    assert_eq!(empties.len(), 2);
    let now = app.now().unwrap();
    let [a, b] = [0, 1].map(|n| app.eval().anchor_spot(empties[n], now));
    let far = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
    assert!((far - 1000.0).abs() < 1.0, "{far}");
    assert!((a[1] - b[1]).abs() < 40.0, "both lie on the floor: {a:?} {b:?}");
    let is_there = |app: &App, id: LayerId| app.store.project().layer(id).is_some_and(|l| l.is_in_space());
    assert!(empties.iter().all(|id| is_there(&app, *id)));

    let starts: Vec<_> = on_floor.iter().map(|dot| (dot.point, place_of(&app, dot))).collect();

    // Seen from the camera it lies on its point in every frame, on the film as it is with its bend taken out.
    assert_eq!(why_not(&app, "survey.camera"), Some("no_survey"));
    let wide = f64::from(app.comp().unwrap().size[0]) / f64::from(SIZE[0]);
    app.pick([survey]);
    for frame in [0, 7, 19, 29] {
        app.go_to(Frame(frame));
        let (view, now, later) = (app.seen_from().unwrap(), app.now().unwrap(), app.room_dots());
        let dot_of = |point: u32| later.iter().find(|dot| dot.point == point);
        for dot in [left, right].iter().filter_map(|dot| dot_of(dot.point)) {
            let layers = empties.iter().map(|id| view.project(app.eval().anchor_spot(*id, now)).unwrap());
            let off = layers.map(|at| (at[0] - dot.at[0]).hypot(at[1] - dot.at[1])).fold(f64::MAX, f64::min);
            assert!(off < 0.01, "frame {frame}: {off}");
        }
        // And the points are where the room has them.
        assert!(typical_miss(&later, wide, &starts, &known, frame) < 1.0, "frame {frame}");
    }

    // Without the points he takes away. What he has placed stays where it was.
    app.go_to(Frame(0));
    app.pick([survey]);
    let seen =
        |app: &App| app.seen_from().unwrap().project(app.eval().anchor_spot(empties[0], app.now().unwrap())).unwrap();
    let was = seen(&app);
    app.pick_room_points(&[(survey, floor[0].1)], false);
    run(&mut app, "survey.delete_points");
    run(&mut app, "survey.solve");
    wait(&mut app, survey);
    let survey_now = app.store.project().layer(survey).unwrap().survey().unwrap().clone();
    assert!(survey_now.points.iter().all(|p| p.id != floor[0].1) && survey_now.floor.len() >= 3);
    let is = seen(&app);
    assert!((was[0] - is[0]).hypot(was[1] - is[1]) < wide, "{was:?} {is:?}");

    // The camera on its own, by keyframes.
    let before = app.seen_from().unwrap().place().at;
    run(&mut app, "survey.to_keys");
    let after = app.seen_from().unwrap().place().at;
    assert!((0..3).all(|i| (before[i] - after[i]).abs() < 0.1), "{before:?} {after:?}");
    assert_eq!(why_not(&app, "survey.to_keys"), Some("no_camera_follows"));
    let effects = app.store.project().items(Thing::Layer(film)).unwrap().of(Family::Effect).len();
    assert!(effects <= 1);

    let solid = {
        run(&mut app, "layer.new_solid");
        app.session.active.unwrap()
    };
    app.pick_room_points(&[(survey, right.point)], false);
    run(&mut app, "survey.move_to_point");
    let at = Address::layer(solid, IN_SPACE);
    assert_eq!(app.store.project().prop(&at).unwrap().base, Value::Bool(true));
}
