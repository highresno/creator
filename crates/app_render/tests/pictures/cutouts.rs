//! What is cut out of a film lies in a mask as any other shape does, and over everything while he paints.

use crate::films::{Files, film};
use crate::scene::{Scene, near};
use app_media::{Coding, Layout, MediaError, Picture};
use app_project::content::{BrushStroke, Drawing, HintStroke, Hints};
use app_project::{Address, Family, LayerId, MediaItem, Thing, Value};
use app_render::{Cover, CoverAsk, MediaPictures, Shot};
use app_time::Frame;
use std::sync::{Arc, Mutex};

const FILM: [u32; 2] = [32, 16];

/// A white film, and what is cut out of it.
struct Cut {
    film: Arc<Files>,
    cover: Mutex<Option<Arc<Cover>>>,
    asked: Mutex<Vec<(i64, String)>>,
    is_strict: bool,
}

impl MediaPictures for Cut {
    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.film.picture(item, frame)
    }
    fn cover(&self, ask: &CoverAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        self.asked.lock().unwrap().push((ask.frame.0, ask.edge.to_owned()));
        if self.is_strict {
            return Some(Err(MediaError::NotMade { code: "error.cutout.memory", about: String::new() }));
        }
        self.cover.lock().unwrap().clone().map(Ok)
    }
    fn is_strict(&self) -> bool {
        self.is_strict
    }
}

/// The left half, in half as many texels as the film has.
fn left_half() -> Arc<Cover> {
    let row = [[255; 8], [0; 8]].concat();
    Arc::new(Cover { size: [16, 8], alpha: row.repeat(8) })
}

fn scene(is_strict: bool) -> (Scene, LayerId, Thing, Arc<Cut>) {
    let mut scene = Scene::new();
    let bytes = [255; 4].repeat((FILM[0] * FILM[1]) as usize);
    let white = Files::of(Picture::from_planes(FILM, Layout::Rgba8, Coding::default(), vec![bytes]).unwrap());
    let layer = film(&mut scene, white.clone(), FILM);
    let cut = Arc::new(Cut { film: white, cover: Mutex::new(Some(left_half())), asked: Mutex::default(), is_strict });
    scene.sources.media = cut.clone();
    let (mask, _) = scene.mask_on(layer, Some(layer));
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "cutout")));
    scene.set(part, "layer", Value::Ref(Some(Thing::Layer(layer))));
    (scene, layer, part, cut)
}

fn paint(scene: &mut Scene, part: Thing) {
    let stroke = HintStroke { frame: 0, out: false, size: 4.0, points: vec![[4.0, 4.0]] };
    scene.set(part, "hints", Value::Hints(Arc::new(Hints { strokes: vec![stroke.into()], ..Hints::default() })));
}

#[test]
fn it_cuts_the_film_where_the_film_lies() {
    let (mut scene, layer, part, cut) = scene(false);
    near(scene.light().at(40, 16), [1.0; 4]);
    assert!(cut.asked.lock().unwrap().is_empty(), "he has not painted yet");
    paint(&mut scene, part);
    // The film lies in the middle: x 16 to 48, y 8 to 24.
    let is = scene.light();
    near(is.at(20, 16), [1.0; 4]);
    near(is.at(40, 16), [0.0; 4]);
    near(is.at(20, 5), [0.0; 4]);
    scene.set(Thing::Layer(layer), "scale", Value::Pair([200.0; 2]));
    near(scene.light().at(28, 2), [1.0; 4]);
    near(scene.light().at(36, 2), [0.0; 4]);
    scene.set(part, "combine", Value::choice("subtract"));
    near(scene.light().at(28, 2), [0.0; 4]);
    near(scene.light().at(36, 2), [1.0; 4]);
    scene.set(part, "cutout_edge", Value::choice("sharp"));
    scene.light_of(7.0);
    assert_eq!(cut.asked.lock().unwrap().last(), Some(&(7, "sharp".to_owned())));
}

#[test]
fn what_is_not_made_yet_covers_nothing_and_is_asked_for_again() {
    let (mut scene, _, part, cut) = scene(false);
    paint(&mut scene, part);
    *cut.cover.lock().unwrap() = None;
    near(scene.light().at(20, 16), [0.0; 4]);
    assert!(scene.renderer.is_waiting() && !scene.renderer.has_hole());
    *cut.cover.lock().unwrap() = Some(left_half());
    near(scene.light().at(20, 16), [1.0; 4]);
    assert!(!scene.renderer.is_waiting());
    // He paints some more: what was there stands until the new one comes, but only for this frame.
    let old = cut.cover.lock().unwrap().take();
    near(scene.light().at(20, 16), [1.0; 4]);
    assert!(scene.renderer.is_waiting());
    near(scene.light_of(1.0).at(20, 16), [0.0; 4]);
    drop(old);
}

#[test]
fn a_film_is_not_made_without_it() {
    let (mut scene, _, part, _) = scene(true);
    paint(&mut scene, part);
    let shot = scene.shot();
    let made = scene.renderer.light(scene.store.project(), &shot, &scene.sources);
    assert!(made.unwrap_err().to_string().contains("a.mov"));
}

fn while_painting(scene: &Scene, part: Thing) -> Shot {
    let Thing::Item(id) = part else { panic!() };
    let Some(Thing::Mask(mask)) = scene.store.project().holder(id) else { panic!() };
    Shot { painting: Some((mask, [0.0, 0.0, 1.0])), ..scene.shot() }
}

#[test]
fn what_he_puts_right_by_hand_lies_over_it_in_its_own_frames() {
    let (mut scene, _, part, _) = scene(false);
    paint(&mut scene, part);
    let shot = while_painting(&scene, part);
    let mask = Thing::Mask(shot.painting.unwrap().0);
    let fixes = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "fixes")));
    scene.set(fixes, "position", Value::Pair([0.0; 2]));
    // On the film itself, which begins at 16 and 8.
    let dab = |erase, x: f64| BrushStroke {
        erase,
        size: 6.0,
        hardness: 1.0,
        opacity: 1.0,
        flow: 1.0,
        color: [1.0; 4],
        points: vec![[x, 8.0, 1.0]],
    };
    let drawing = Drawing { strokes: vec![dab(true, 4.0).into(), dab(false, 24.0).into()] };
    let at = Address::new(fixes, "drawing");
    for (frame, drawing) in [(3, drawing), (5, Drawing::default())] {
        scene.edit(|e| e.set_key(&at, Frame(frame), &Value::Drawing(drawing.clone().into())));
    }
    for (frame, [taken, left, given]) in [(2.0, [1.0, 1.0, 0.0]), (3.0, [0.0, 1.0, 1.0]), (5.0, [1.0, 1.0, 0.0])] {
        let is = scene.light_of(frame);
        near(is.at(20, 16), [taken; 4]);
        near(is.at(28, 16), [left; 4]);
        near(is.at(40, 16), [given; 4]);
    }
    let is = scene.light_as(&Shot { frame: 3.0, ..shot });
    near(is.at(20, 16), [1.0; 4]);
    near(is.at(40, 16), [0.55, 0.55, 1.0, 1.0]);
}

#[test]
fn while_he_paints_the_film_is_whole_and_the_cutout_tinted() {
    let (mut scene, _, part, _) = scene(false);
    paint(&mut scene, part);
    let shot = while_painting(&scene, part);
    let is = scene.light_as(&shot);
    near(is.at(40, 16), [1.0; 4]);
    near(is.at(20, 16), [0.55, 0.55, 1.0, 1.0]);
    // With nothing painted there is nothing to show.
    let at = Address::new(part, "hints");
    scene.edit(|e| e.change_value(&at, Frame(0), &Value::Hints(Arc::default()), false));
    near(scene.light_as(&shot).at(20, 16), [1.0; 4]);
}
