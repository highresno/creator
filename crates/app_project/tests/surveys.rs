//! A camera that hangs on what was found out about a film.

#![cfg(test)]

use app_geom::space::View;
use app_project::content::{RoomLay, RoomPoint, Stand, Survey};
use app_project::{Address, EditError, Eval, LayerId, LayerKind, MediaFacts, MediaKind, Moment, Name, Place, Span};
use app_project::{Store, Value};
use app_time::{Fps, Frame};

const AHEAD: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The film begins in frame 10. Its camera goes to the right, as far in each frame as a tenth of the way to a point.
fn scene() -> Result<(Store, LayerId, LayerId), EditError> {
    let mut store = Store::default();
    let (film, camera) = store.edit("setup", Place::default(), |e| {
        let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(200));
        let (size, span) = ([1920, 1080], Span { start: Frame(10), end: Frame(110) });
        let facts = MediaFacts { kind: MediaKind::Video, size, fps: Some(Fps::FPS_25), seconds: 4.0, has_sound: false };
        let media = e.add_media("A", "A.mov", facts);
        let tracks = [e.add_track(comp, None)?, e.add_track(comp, None)?, e.add_track(comp, None)?];
        let film = e.add_layer(comp, tracks[0], span, LayerKind::Video { media }, Name::Source)?;
        let survey = e.add_layer(comp, tracks[1], span, LayerKind::Survey, Name::own("T"))?;
        e.set_parent(survey, Some(film), Frame(10))?;
        let stands = (0..100).map(|f| (f, Stand { at: [0.1 * f as f64, 0.0, 0.0], axes: AHEAD, error: 0.2 })).collect();
        let points = vec![RoomPoint { id: 3, at: [0.0, 0.0, 1.0], error: 0.1, seen: [0, 20] }];
        let lay = Some(RoomLay { axes: AHEAD, scale: 1000.0, from: [0.0; 3], at: [960.0, 540.0, -1000.0] });
        let all = Survey { stands, points, lay, ..Survey::default() };
        e.prop(&Address::layer(survey, "survey"))?.base = Value::Survey(all.into());
        let camera = e.add_layer(comp, tracks[2], span, LayerKind::Camera, Name::own("C"))?;
        for (param, value) in [("position", Value::Pair([0.0; 2])), ("position_z", Value::Number(0.0))] {
            e.prop(&Address::layer(camera, param))?.base = value;
        }
        e.layer(camera)?.parent = Some(survey);
        Ok((film, camera))
    })?;
    Ok((store, film, camera))
}

fn view(store: &Store, camera: LayerId, frame: f64) -> Option<View> {
    let comp = store.project().comp_of(app_project::Thing::Layer(camera))?;
    Some(Eval::new(store.project()).view_of(comp, camera, Moment { comp: comp.id, frame }))
}

/// Where the camera stands from left to right.
fn x(store: &Store, camera: LayerId, frame: f64) -> f64 {
    view(store, camera, frame).map_or(f64::NAN, |v| (v.place().at[0] * 1e3).round() / 1e3)
}

#[test]
fn the_camera_goes_as_the_one_that_filmed() -> Result<(), EditError> {
    let (mut store, film, camera) = scene()?;
    assert_eq!([10.0, 12.0, 12.5].map(|f| x(&store, camera, f)), [960.0, 1160.0, 1210.0]);
    // The room is as large as it is, wherever the film is laid and how large it is shown.
    store.edit("smaller", Place::default(), |e| {
        e.prop(&Address::layer(film, "scale"))?.base = Value::Pair([50.0, 50.0]);
        Ok(())
    })?;
    assert_eq!(x(&store, camera, 12.0), 1160.0);
    // The film is moved, and what was found in it goes along.
    store.edit("later", Place::default(), |e| e.move_layer(film, Frame(5)))?;
    assert_eq!(x(&store, camera, 17.0), 1160.0);
    Ok(())
}

#[test]
fn it_can_be_freed_and_keeps_its_way_as_keyframes() -> Result<(), EditError> {
    let (mut store, _, camera) = scene()?;
    let before: Vec<_> = (10..60).map(|f| x(&store, camera, f64::from(f))).collect();
    store.edit("free", Place::default(), |e| e.free_camera(camera, Frame(10)))?;
    let after: Vec<_> = (10..60).map(|f| x(&store, camera, f64::from(f))).collect();
    assert!(before.iter().zip(&after).all(|(a, b)| (a - b).abs() < 0.01), "{before:?} {after:?}");
    assert!(store.project().layer(camera).is_some_and(|l| l.parent.is_none()));
    Ok(())
}
