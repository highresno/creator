//! Camera tracks, worked out and not.

use super::files::{add_over, add_traces};
use super::{Scene, Setup, run};
use app_commands::{App, Registry};
use app_project::content::{FilmLens, RoomLay, RoomPoint, Stand, Survey};
use app_project::schema::SURVEYED;
use app_project::{Address, LayerId, LayerKind, Value};
use app_survey::SurveyLink;
use app_time::Frame;
use std::sync::Arc;

pub const SCENES: &[Scene] = &[
    ("a camera track nobody has worked out", &["comp.new"], |a| add_surveys(a, 1, false)),
    ("a camera track that is being worked out", &["comp.new"], |a| {
        a.surveys.start(link());
        add_surveys(a, 1, false);
        // What comes of it is heard by another one, so it is on its way for ever.
        a.surveys.start(link());
    }),
    ("camera tracks that are worked out", &["comp.new"], |a| add_surveys(a, 2, true)),
    ("camera tracks with cameras", &["comp.new"], |a| {
        add_surveys(a, 2, true);
        run(a, "survey.camera");
    }),
    ("a point in a camera track", &["comp.new"], |a| {
        add_surveys(a, 1, true);
        pick_room_points(a, 1);
    }),
    ("two points in a camera track", &["comp.new"], |a| {
        add_surveys(a, 1, true);
        pick_room_points(a, 2);
    }),
    ("three points in each camera track", &["comp.new"], |a| {
        add_surveys(a, 2, true);
        pick_room_points(a, 3);
    }),
    ("a solid, and a point in a camera track", &["comp.new"], |a| {
        add_surveys(a, 1, true);
        pick_room_points(a, 1);
        run(a, "layer.new_solid");
    }),
];

/// Where the picked ones are tracks, or what goes with them.
pub const SETUPS: &[Setup] = &[
    (&["comp.new"], |a| add_traces(a, 3, true), &[], |_| {}),
    (&["comp.new"], |a| add_surveys(a, 3, true), &[], |_| {}),
    (&["comp.new"], |a| add_surveys(a, 3, true), &["survey.camera"], |a| pick_kind(a, &LayerKind::Camera)),
    (
        &["comp.new"],
        |a| add_surveys(a, 1, true),
        &["layer.new_solid", "layer.new_solid", "layer.new_solid"],
        |a| {
            let survey = a.comp().unwrap().layers().find(|l| l.survey().is_some()).unwrap().id;
            a.pick_room_points(&[(survey, 1)], false);
            pick_kind(a, &LayerKind::Solid);
        },
    ),
];

fn link() -> Arc<SurveyLink> {
    Arc::new(SurveyLink::new(std::env::temp_dir().join("every_command_surveys"), || {}))
}

/// A film with so many camera tracks, and those are picked. `is_solved` = six points are found,
/// and one is deleted.
fn add_surveys(app: &mut App, count: i64, is_solved: bool) {
    let fps = app.comp().unwrap().fps;
    add_over(app, 1, Some(fps), None);
    let film = app.selected()[0].id;
    let mut all = Vec::new();
    for _ in 0..count {
        app.pick([film]);
        Registry::default().run("survey.new", app).unwrap();
        all.extend(app.session.active);
    }
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let spots =
        [[0.0, 1.0, 3.0], [1.0, 1.0, 3.0], [0.5, 1.0, 5.0], [-1.0, 0.0, 6.0], [1.0, -1.0, 6.0], [0.0, 0.0, 9.0]];
    let points = (0..).zip(spots).map(|(id, at)| RoomPoint { id, at, error: 0.3, seen: [0, 20] });
    let known = Survey {
        lens: Some(FilmLens { reach: 1.2, bend: [-0.05, 0.0] }),
        angle: 9.0,
        stands: (0..20).map(|f| (f, Stand { at: [0.1 * f as f64, 0.0, 0.0], axes, error: 0.3 })).collect(),
        points: points.collect(),
        dropped: [77].into(),
        lay: Some(RoomLay { axes, scale: 1000.0, from: [0.0; 3], at: [960.0, 540.0, -1000.0] }),
        ..Survey::default()
    };
    let known = Value::Survey(known.into());
    app.store
        .edit("solve", app.place(), |e| {
            let set = |id: &LayerId| e.change_value(&Address::layer(*id, SURVEYED), Frame(0), &known, false);
            all.iter().filter(|_| is_solved).try_for_each(set)
        })
        .unwrap();
    app.pick(all);
}

/// The first so many of each picked camera track.
fn pick_room_points(app: &mut App, count: u32) {
    let all: Vec<_> = app.targets().into_iter().flat_map(|id| (0..count).map(move |point| (id, point))).collect();
    app.pick_room_points(&all, false);
}

fn pick_kind(app: &mut App, kind: &LayerKind) {
    app.pick(app.comp().unwrap().layers().filter(|l| l.kind == *kind).map(|l| l.id).collect::<Vec<_>>());
}

#[test]
fn what_is_done_to_camera_tracks_goes_for_all_he_has_picked_and_for_those_of_picked_cameras() {
    let mut app = App::default();
    run(&mut app, "comp.new");
    add_surveys(&mut app, 3, true);
    let all = app.targets();
    let known = |app: &App, id: LayerId| Survey::clone(app.store.project().layer(id).unwrap().survey().unwrap());
    run(&mut app, "survey.solve");
    assert!(all.iter().all(|id| known(&app, *id).asked == 1));
    run(&mut app, "survey.camera");
    pick_kind(&mut app, &LayerKind::Camera);
    run(&mut app, "survey.restore_points");
    assert!(all.iter().all(|id| known(&app, *id).dropped.is_empty()));
    run(&mut app, "edit.undo");
    assert!(all.iter().all(|id| known(&app, *id).dropped.len() == 1));
}
