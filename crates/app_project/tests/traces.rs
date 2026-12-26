//! What is followed through a film, and what hangs on it.

#![cfg(test)]

use app_geom::{Mat3, Point};
use app_project::content::{FoundPose, Trace};
use app_project::{
    Address, Edit, EditError, Eval, Family, LayerId, LayerKind, MaskId, MediaFacts, MediaKind, Moment, Name, Place,
    Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

struct Scene {
    store: Store,
    film: LayerId,
    trace: LayerId,
}

const SPAN: Span = Span { start: Frame(10), end: Frame(110) };

/// A film from frame 10 on, and something on it that goes 3 pixels to the right in each frame. It was drawn in the fifth.
fn scene() -> Scene {
    let mut store = Store::default();
    let made = store.edit("setup", Place::default(), |e| {
        let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(200));
        let size = [1920, 1080];
        let facts = MediaFacts { kind: MediaKind::Video, size, fps: Some(Fps::FPS_25), seconds: 4.0, has_sound: false };
        let media = e.add_media("A", "A.mov", facts);
        let tracks = [e.add_track(comp, None)?, e.add_track(comp, None)?];
        let film = e.add_layer(comp, tracks[0], SPAN, LayerKind::Video { media }, Name::Source)?;
        let trace = e.add_layer(comp, tracks[1], SPAN, LayerKind::Trace, Name::own("T"))?;
        e.set_parent(trace, Some(film), Frame(10))?;
        let found = (0..100).map(|f| (f, FoundPose { at: went(f).into(), sure: 1.0 })).collect();
        let all = Trace { base: Some(5), found, ..Trace::default() };
        e.prop(&at(trace))?.base = Value::Trace(all.into());
        Ok((film, trace))
    });
    let (film, trace) = made.unwrap();
    Scene { store, film, trace }
}

fn at(trace: LayerId) -> Address {
    Address::layer(trace, "trace")
}

fn went(frame: i64) -> Mat3 {
    Mat3::moved([3.0 * (frame - 5) as f64, 0.0])
}

impl Scene {
    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    fn now(&self, frame: i64) -> Moment {
        Moment::new(self.store.project().comp_of(Thing::Layer(self.film)).unwrap().id, Frame(frame))
    }

    /// Where the corner of the layer is in the comp.
    fn corner(&self, layer: LayerId, frame: i64) -> Point {
        near(Eval::new(self.store.project()).layer_matrix(layer, self.now(frame)).point([0.0; 2]))
    }

    fn masked(&self, mask: MaskId, frame: i64) -> Point {
        let mask = self.store.project().mask(mask).unwrap();
        near(Eval::new(self.store.project()).mask_matrix(mask, self.now(frame)).point([0.0; 2]))
    }

    fn solid(&mut self) -> LayerId {
        let comp = self.now(0).comp;
        self.edit(|e| {
            let track = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(200) };
            e.add_layer(comp, track, span, LayerKind::Solid, Name::own("S"))
        })
    }
}

fn near(at: Point) -> Point {
    at.map(|n| (n * 1e6).round() / 1e6)
}

#[test]
fn it_goes_with_the_film_wherever_that_is() {
    let mut s = scene();
    // Frame 15 of the comp is the fifth of the film.
    assert_eq!([s.corner(s.trace, 15), s.corner(s.trace, 25)], [[0.0, 0.0], [30.0, 0.0]]);
    let film = s.film;
    s.edit(|e| e.move_layer(film, Frame(7)));
    s.edit(|e| e.change_value(&Address::layer(film, "scale"), Frame(0), &Value::Pair([50.0, 50.0]), false));
    // Half as large around the middle of the picture.
    assert_eq!([s.corner(s.trace, 22), s.corner(s.trace, 32)], [[480.0, 270.0], [495.0, 270.0]]);
}

#[test]
fn what_is_tied_to_it_stays_where_it_is_and_goes_along_from_there() {
    let mut s = scene();
    let (solid, trace) = (s.solid(), s.trace);
    let before = s.corner(solid, 40);
    s.edit(|e| e.set_parent(solid, Some(trace), Frame(40)));
    let [x, y] = before;
    assert_eq!([s.corner(solid, 40), s.corner(solid, 50)], [before, [x + 30.0, y]]);
    // Its own numbers are as they were.
    let own = s.store.project().prop(&Address::layer(solid, "position")).unwrap().base.clone();
    assert_eq!(own, Value::Pair([960.0, 540.0]));

    let comp = s.now(0).comp;
    let mask = s.edit(|e| {
        let mask = e.add_mask(comp, Name::own("M"), None)?;
        e.set_follows(mask, Some(trace), Frame(20))?;
        Ok(mask)
    });
    assert_eq!([s.masked(mask, 20), s.masked(mask, 30)], [[0.0, 0.0], [30.0, 0.0]]);
    s.edit(|e| e.set_follows(mask, None, Frame(30)));
    assert_eq!([s.masked(mask, 20), s.masked(mask, 30)], [[0.0, 0.0], [0.0, 0.0]]);
}

#[test]
fn what_is_found_later_belongs_to_the_step_that_asked_for_it() {
    let mut s = scene();
    let trace = s.trace;
    s.edit(|e| e.rename(Thing::Layer(trace), "Asked"));
    let step = s.store.last_step().unwrap();
    let solid = s.solid();
    let add = |frame: i64| {
        move |value: &mut Value| {
            if let Value::Trace(trace) = value {
                Arc::make_mut(trace).found.insert(frame, FoundPose { at: went(0).into(), sure: 0.5 });
            }
        }
    };
    let has =
        |s: &Scene, frame: i64| s.store.project().layer(trace).unwrap().trace().unwrap().found.contains_key(&frame);
    assert!(s.store.fill_in(step, &at(trace), add(500)) && has(&s, 500));
    // It is no step of its own: this takes back the solid, and it is still found.
    s.store.undo();
    assert!(s.store.project().layer(solid).is_none() && has(&s, 500));
    // This takes back what asked for it.
    s.store.undo();
    assert!(!has(&s, 500) && !s.store.fill_in(step, &at(trace), add(501)) && !has(&s, 501));
    s.store.redo();
    assert!(has(&s, 500));
}

#[test]
fn an_area_has_no_colour_and_cuts_nothing() {
    let mut s = scene();
    let trace = s.trace;
    let [area, spot] = ["outline", "spot"].map(|kind| s.edit(|e| e.add_item(Thing::Layer(trace), Family::Shape, kind)));
    let rows = |id| s.store.project().rows(Thing::Item(id)).iter().map(|r| r.key.to_string()).collect::<Vec<_>>();
    assert!(rows(area).contains(&"position".to_owned()) && !rows(area).iter().any(|r| r.contains("fill")));
    assert_eq!(rows(spot), ["position"]);
}
