//! Noise that is put on by the test, so that it is known what the clean film looks like.

use crate::films::{Files, film};
use crate::scene::Scene;
use app_media::{Coding, Layout, MediaError, Picture};
use app_project::{LayerId, MediaItem, Thing, Value};
use app_render::{CleanAsk, Cleaning, MediaPictures, Pixels, Shot};
use app_time::Frame;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const SIZE: [u32; 2] = [224, 160];
const FRAMES: i64 = 12;
/// How strong the noise is, of white.
const NOISE: f64 = 0.02;

type Film = fn(i64, f64, f64) -> [f64; 3];

/// Something with soft and fine detail that moves a little each frame, some of it by parts of a pixel.
fn moving(frame: i64, x: f64, y: f64) -> [f64; 3] {
    let (x, y) = (x + 1.5 * frame as f64, y + frame as f64);
    let wide = 0.4 + 0.15 * (x / 17.0).sin() * (y / 23.0).cos();
    let fine = 0.06 * (x / 2.1 + y / 3.7).sin() * (y / 31.0).sin();
    [wide + fine, wide + fine + 0.08 * (y / 29.0).sin(), wide + fine - 0.05 * (x / 37.0).cos()]
}

/// The same place in the picture is something else from frame 6.
fn with_a_cut(frame: i64, x: f64, y: f64) -> [f64; 3] {
    let [r, g, b] = moving(frame, x, y);
    if frame < 6 { [r, g, b] } else { moving(frame, y + 90.0, x).map(|n| n + 0.02) }
}

const SIDE: f64 = 24.0;

/// A square so quick that it is somewhere else in each frame, over something that stands still.
fn with_a_square(frame: i64, x: f64, y: f64) -> [f64; 3] {
    let left = 10.0 + 34.0 * (frame - 2) as f64;
    let is_in = (left..left + SIDE).contains(&x) && (60.0..60.0 + SIDE).contains(&y);
    if is_in { [0.75, 0.7, 0.3] } else { moving(0, x, y) }
}

/// Evenly spread bits, the same in each run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let a = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let b = (a ^ a >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        (b ^ b >> 31) as f64 / u64::MAX as f64
    }

    /// Spread as noise is.
    fn noise(&mut self) -> f64 {
        (0..12).map(|_| self.next()).sum::<f64>() - 6.0
    }
}

fn picture(film: Film, frame: i64, noise: f64) -> Arc<Picture> {
    let mut dice = Dice(frame as u64 * 7919 + 1);
    let mut bytes = Vec::new();
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let there = film(frame, f64::from(x), f64::from(y)).map(|n| n + noise * dice.noise());
            let numbers = [there[0], there[1], there[2], 1.0].map(|n| (n.clamp(0.0, 1.0) * 65535.0).round() as u16);
            bytes.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
        }
    }
    Arc::new(Picture::from_planes(SIZE, Layout::Rgba16, Coding::default(), vec![bytes]).unwrap())
}

fn all(film: Film, noise: f64) -> Vec<Arc<Picture>> {
    (0..FRAMES).map(|frame| picture(film, frame, noise)).collect()
}

fn files(pictures: Vec<Arc<Picture>>) -> Arc<Files> {
    Files::new(move |frame| pictures.get(frame.0 as usize).cloned().map(Ok))
}

/// A film of plain numbers in a comp as large, seen at frame 5.
fn open(files: Arc<Files>) -> (Scene, LayerId) {
    let mut scene = Scene::of(SIZE);
    let layer = film(&mut scene, files, SIZE);
    let media = scene.store.project().layer(layer).unwrap().kind.media().unwrap();
    scene.edit(|e| {
        let item = e.media_item(media)?;
        item.color.picked = Some("linear".into());
        item.facts.seconds = FRAMES as f64 / 25.0;
        Ok(())
    });
    scene.frame = 5.0;
    (scene, layer)
}

/// How far from what is right, on average, in this part of the picture.
fn error_in(is: &Pixels, film: Film, frame: i64, [left, top, right, bottom]: [u32; 4]) -> f64 {
    let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    let of = |(x, y): (u32, u32)| {
        let right = film(frame, f64::from(x), f64::from(y));
        let is = is.at(x, y);
        (0..3).map(|i| (f64::from(is[i]) - right[i]).powi(2)).sum::<f64>() / 3.0
    };
    let count = f64::from((right - left) * (bottom - top));
    (places.map(of).sum::<f64>() / count).sqrt()
}

const INSIDE: [u32; 4] = [8, 8, SIZE[0] - 8, SIZE[1] - 8];

#[test]
fn the_noise_goes_and_what_is_in_the_picture_stays() {
    let (mut scene, layer) = open(files(all(moving, NOISE)));
    let noisy = error_in(&scene.light(), moving, 5, INSIDE);
    assert!((noisy - NOISE).abs() < 0.002, "{noisy}");
    let effect = scene.effect_with(layer, "denoise", &[]);
    let clean = error_in(&scene.light(), moving, 5, INSIDE);
    assert!(clean < noisy / 3.0, "{clean} of {noisy} is left");
    // More frames show more of what is noise.
    let mut with = |frames: f64| {
        scene.set(effect, "denoise_frames", Value::Number(frames));
        scene.set(effect, "denoise_detail", Value::Number(100.0));
        error_in(&scene.light(), moving, 5, INSIDE)
    };
    let left = [0.0, 1.0, 2.0, 4.0].map(&mut with);
    assert!(left.is_sorted_by(|a, b| a > b), "{left:?}");
    assert!(left[3] < noisy / 2.0, "{left:?}");
}

#[test]
fn a_film_without_noise_stays_as_it_is() {
    let (mut scene, layer) = open(files(all(moving, 0.0)));
    scene.effect_with(layer, "denoise", &[]);
    let far = error_in(&scene.light(), moving, 5, INSIDE);
    assert!(far < 0.0015, "{far}");
}

#[test]
fn nothing_comes_across_a_cut() {
    let (mut scene, layer) = open(files(all(with_a_cut, NOISE)));
    scene.effect_with(layer, "denoise", &[]);
    for frame in [4, 5, 6, 7] {
        scene.frame = frame as f64;
        let far = error_in(&scene.light(), with_a_cut, frame, INSIDE);
        assert!(far < NOISE / 2.0, "frame {frame}: {far}");
    }
}

#[test]
fn what_moves_quickly_leaves_nothing_behind() {
    let (mut scene, layer) = open(files(all(with_a_square, NOISE)));
    scene.effect_with(layer, "denoise", &[]);
    let is = scene.light();
    // Where it is, and where it was and will be.
    for frame in 3..=7 {
        let left = 10 + 34 * (frame - 2) as u32;
        let place = [left + 3, 63, left + SIDE as u32 - 3, 57 + SIDE as u32];
        let far = error_in(&is, with_a_square, 5, place);
        assert!(far < NOISE / 1.7, "where it is in frame {frame}: {far}");
    }
}

#[test]
fn he_decides_how_much_goes() {
    let (mut scene, layer) = open(files(all(moving, NOISE)));
    let before = scene.light();
    let zero = |param| (param, Value::Number(0.0));
    let effect = scene.effect_with(layer, "denoise", &[zero("denoise_strength"), zero("denoise_color")]);
    assert_eq!(scene.light(), before);
    // Only the colour: how bright each pixel is stays.
    scene.set(effect, "denoise_color", Value::Number(100.0));
    let bright = |p: [f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    let color = scene.light();
    assert!((bright(color.at(100, 80)) - bright(before.at(100, 80))).abs() < 0.002);
    let far = [0.0, 50.0, 100.0].map(|strength| {
        scene.set(effect, "denoise_strength", Value::Number(strength));
        error_in(&scene.light(), moving, 5, INSIDE)
    });
    assert!(far[0] < NOISE && far.is_sorted_by(|a, b| a > b), "{far:?}");
    scene.set(effect, "amount", Value::Number(0.0));
    assert_eq!(scene.light(), before);
}

#[test]
fn it_works_on_the_film_and_not_on_what_other_effects_made_of_it() {
    let (mut scene, layer) = open(files(all(moving, NOISE)));
    scene.effect_with(layer, "denoise", &[]);
    let clean = scene.light();
    scene.effect_with(layer, "invert", &[]);
    let after = scene.light();
    let Thing::Item(first) = scene.effect_with(layer, "denoise", &[]) else { panic!("no effect") };
    // It is put before the others, wherever he adds it.
    let effects = &scene.store.project().layer(layer).unwrap().items;
    let order: Vec<_> = effects.of(app_project::Family::Effect).iter().map(|i| (i.id, i.kind.as_str())).collect();
    assert_eq!(order.iter().map(|(_, kind)| *kind).collect::<Vec<_>>(), ["denoise", "denoise", "invert"]);
    assert_eq!(order[1].0, first);
    assert_ne!(clean, after);
}

/// A film with a light copy, and what was asked for.
#[derive(Default)]
pub struct Two {
    pub light: Vec<Arc<Picture>>,
    pub film: Mutex<Vec<Arc<Picture>>>,
    pub clean: Mutex<HashMap<i64, Arc<Picture>>>,
    pub asked: Mutex<Vec<Cleaning>>,
    pub room: usize,
}

impl MediaPictures for Two {
    fn picture(&self, _: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.light.get(frame.0 as usize).cloned().map(Ok)
    }

    fn original(&self, _: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.film.lock().unwrap().get(frame.0 as usize).cloned().map(Ok)
    }

    fn is_light(&self, _: &MediaItem) -> bool {
        true
    }

    fn room_for_originals(&self) -> usize {
        self.room
    }

    fn cleaned(&self, ask: &CleanAsk<'_>) -> Option<Arc<Picture>> {
        self.asked.lock().unwrap().push(ask.cleaning);
        self.clean.lock().unwrap().get(&ask.frame.0).cloned()
    }
}

#[test]
fn when_he_stands_still_he_sees_the_film_itself_and_a_clean_copy_when_it_plays() {
    let (mut scene, layer) = open(files(all(moving, NOISE)));
    scene.effect_with(layer, "denoise", &[]);
    let right = scene.light();
    let item = scene.store.project().media().next().unwrap().clone();
    let cleaning = Cleaning::of_layer(scene.store.project(), scene.comp, scene.store.project().layer(layer).unwrap());
    let strict = scene.sources.media.clone();
    let made = scene.renderer.clean_frame(strict.as_ref(), (&item, Frame(5)), cleaning.unwrap(), SIZE).unwrap();
    let bytes = made.pixels.iter().flatten().flat_map(|n| n.to_le_bytes()).collect();
    let made = Picture::from_planes(SIZE, Layout::Rgba16, Coding::default(), vec![bytes]).unwrap();

    let two = Arc::new(Two {
        // It is told apart from the film by what is in it.
        light: all(with_a_square, NOISE),
        film: Mutex::default(),
        clean: Mutex::default(),
        asked: Mutex::default(),
        room: usize::MAX,
    });
    scene.sources.media = two.clone();
    let light = scene.light();
    assert!(error_in(&light, with_a_square, 5, INSIDE) < NOISE / 1.7, "nothing is made yet: the light copy is cleaned");
    assert_eq!(two.asked.lock().unwrap().last().copied(), cleaning);

    two.clean.lock().unwrap().insert(5, Arc::new(made));
    let copy = scene.light();
    let far = copy.rgba.iter().zip(&right.rgba).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(far < 2e-3, "the clean copy is {far} from what it is a copy of");
    assert!(!scene.renderer.is_waiting());

    // The film itself is not read yet: the best there is, and he is asked again.
    let still = Shot { still: true, ..scene.shot() };
    assert_eq!(scene.light_as(&still), copy);
    assert!(scene.renderer.is_waiting());
    *two.film.lock().unwrap() = all(moving, NOISE);
    assert_eq!(scene.light_as(&still), right);
    assert!(!scene.renderer.is_waiting());
}

#[test]
fn a_light_copy_with_less_noise_says_nothing_about_the_film_itself() {
    let (mut scene, layer) = open(files(all(moving, NOISE)));
    scene.effect_with(layer, "denoise", &[]);
    let right = scene.light();
    let seen = |room| {
        let two = Two {
            light: all(moving, NOISE / 8.0),
            film: Mutex::new(all(moving, NOISE)),
            clean: Mutex::default(),
            asked: Mutex::default(),
            room,
        };
        let (mut scene, layer) = open(files(Vec::new()));
        scene.sources.media = Arc::new(two);
        scene.effect_with(layer, "denoise", &[]);
        // While it plays, and then he stops.
        let playing = scene.light();
        let still = Shot { still: true, ..scene.shot() };
        (playing, scene.light_as(&still), scene.renderer.is_waiting())
    };
    let (playing, still, is_waiting) = seen(usize::MAX);
    assert_ne!(playing, still);
    assert_eq!((still, is_waiting), (right, false));
    // Without room for all of them they would be read over and over again.
    let (playing, still, is_waiting) = seen(1 << 16);
    assert!(!is_waiting);
    assert_eq!(playing, still);
}

#[test]
fn what_is_missing_around_a_frame_is_asked_for() {
    let pictures = files(all(moving, NOISE));
    let (mut scene, layer) = open(pictures.clone());
    scene.effect_with(layer, "denoise", &[]);
    let own = picture(moving, 5, NOISE);
    pictures.now(move |frame| (frame.0 == 5).then(|| Ok(own.clone())));
    scene.light();
    assert!(scene.renderer.is_waiting());
    let wishes: Vec<_> = pictures.wishes.lock().unwrap().iter().map(|f| f.0).collect();
    assert_eq!(wishes[0], 5, "{wishes:?}");
    assert!([3, 4, 6, 7, 1, 2].iter().all(|n| wishes.contains(n)), "{wishes:?}");
    let place = |n| wishes.iter().position(|w| *w == n);
    assert!(place(4) < place(8), "{wishes:?}");
}
