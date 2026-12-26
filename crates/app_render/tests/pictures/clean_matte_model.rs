//! Clean Matte with an edge that a model finds: what it is asked, when, and what is seen until it has answered.

use crate::clean_matte::{GREEN, HAIR, cut, head, mixed, number, wrong};
use crate::scene::Scene;
use app_media::MediaError;
use app_project::{MediaItem, Value};
use app_render::{Cover, Gpu, HairAsk, HairPixels, MediaPictures, Renderer, Shot};
use app_time::Frame;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::{Arc, Mutex};

/// It knows the answer already.
struct Model {
    files: Arc<dyn MediaPictures>,
    answer: Vec<f64>,
    waits: bool,
    asked: Arc<Mutex<BTreeMap<u64, HairPixels>>>,
}

impl MediaPictures for Model {
    fn under(&self) -> Option<&dyn MediaPictures> {
        Some(self.files.as_ref())
    }

    fn hair(&self, ask: HairAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        let mut asked = self.asked.lock().unwrap();
        let pixels = match asked.entry(ask.name) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(_) if !self.waits => return None,
            Entry::Vacant(new) => new.insert((ask.pixels)().unwrap()),
        };
        let alpha = self.answer.iter().map(|a| (a * 255.0).round() as u8).collect();
        Some(Ok(Arc::new(Cover { size: pixels.size, alpha })))
    }

    fn is_strict(&self) -> bool {
        self.waits
    }
}

/// No film is read.
struct Nothing;

impl MediaPictures for Nothing {
    fn picture(&self, _: &MediaItem, _: Frame) -> Option<Result<Arc<app_media::Picture>, MediaError>> {
        panic!("a film was read")
    }
}

#[test]
fn a_model_is_asked_once_and_until_it_answers_the_quick_edge_is_seen() {
    let (right, rough) = head();
    let picture = |n: usize| mixed(HAIR, GREEN, right[n]);
    let (mut scene, layer) = cut(&picture, &rough);
    let effect = scene.effect_with(layer, "clean_matte", &[number("matte_hair", 14.0)]);
    let quick = scene.light();
    scene.set(effect, "matte_hair_by", Value::choice("model"));
    let (files, asked) = (scene.sources.media.clone(), Arc::new(Mutex::default()));
    let model = |waits, files| Arc::new(Model { files, answer: right.clone(), waits, asked: Arc::clone(&asked) });

    scene.sources.media = model(false, files.clone());
    assert_eq!(scene.light(), quick);
    assert!(scene.renderer.is_waiting() && asked.lock().unwrap().is_empty());

    // What will be asked is known without a film, by another one that draws, and is the same.
    let missing = |scene: &Scene| {
        let sources = app_render::Sources { media: model(false, Arc::new(Nothing)), ..scene.sources.clone() };
        let mut other = Renderer::new(Gpu::without_window().unwrap());
        other.no_hair(scene.store.project(), &scene.shot(), &sources).unwrap().unwrap()
    };
    let before = missing(&scene);
    assert_eq!(before.len(), 1);

    scene.sources.media = model(true, files.clone());
    let found = scene.light();
    assert!(wrong(&found, &right) < 0.02, "{}", wrong(&found, &right));
    {
        let asked = asked.lock().unwrap();
        assert_eq!(asked.keys().copied().collect::<Vec<_>>(), [before[0].1]);
        let pixels = &asked[&before[0].1];
        assert_eq!(pixels.size, [160, 120]);
        let at = |x: usize, y: usize| pixels.rgba[(y * 160 + x) * 4 + 3];
        assert_eq!((at(80, 60), at(2, 2)), (255, 0));
        assert!((100..160).contains(&at(80 + 36, 60)), "the hair is to be found");
        let seen = app_color::from_linear(GREEN[1]) * 255.0;
        assert!((f64::from(pixels.rgba[1]) - seen).abs() <= 1.0, "all of the picture is there, as he sees it");
    }
    assert_eq!(missing(&scene), []);

    // From afar, and later in the viewer, it is the same edge.
    scene.sources.media = model(false, files);
    scene.shown_as(&Shot { divide: 2, ..scene.shot() });
    assert!(!scene.renderer.is_waiting());
    assert_eq!(scene.light(), found);
    // Another mask is another question.
    scene.set(effect, "matte_hair", Value::Number(10.0));
    scene.light();
    assert!(scene.renderer.is_waiting());
    // By brightness nothing is asked.
    scene.set(effect, "matte_from", Value::choice("brightness"));
    scene.light();
    assert!(!scene.renderer.is_waiting());
}
