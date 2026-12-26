//! Clean Matte, on masks, keys and pictures on black, held up against what is known to be right.

use crate::films::Answer;
use crate::scene::{Scene, near};
use app_color::Curve;
use app_media::{Coding, Layout, Picture};
use app_project::{LayerId, LayerKind, MediaFacts, MediaItem, MediaKind, Thing, Value};
use app_render::{MediaPictures, Pixels};
use app_time::{Fps, Frame};
use std::collections::HashMap;
use std::sync::Arc;

const SIZE: [u32; 2] = [160, 120];
pub const GREEN: [f64; 3] = [0.02, 0.5, 0.05];
pub const HAIR: [f64; 3] = [0.6, 0.35, 0.2];

/// Files by their path, the same on every frame.
#[derive(Default)]
struct Pictures(HashMap<String, Arc<Picture>>);

impl MediaPictures for Pictures {
    fn picture(&self, item: &MediaItem, _: Frame) -> Answer {
        self.0.get(&item.path).map(|picture| Ok(picture.clone()))
    }
}

/// Red, green and blue, 0 to 1, of the texel with a number.
pub type Color<'a> = &'a dyn Fn(usize) -> [f64; 3];

/// Pictures with those colours, each as a file on a layer.
fn files(scene: &mut Scene, all: &[(&str, Color<'_>)]) -> Vec<LayerId> {
    let mut pictures = Pictures::default();
    for (path, color) in all {
        let texel = |n: usize| {
            let [r, g, b] = color(n).map(|v| (app_color::from_linear(v) * 65_535.0).round() as u16);
            [r, g, b, u16::MAX].into_iter().flat_map(u16::to_le_bytes)
        };
        let bytes = (0..(SIZE[0] * SIZE[1]) as usize).flat_map(texel).collect();
        let picture = Picture::from_planes(SIZE, Layout::Rgba16, Coding::default(), vec![bytes]).unwrap();
        pictures.0.insert((*path).to_owned(), Arc::new(picture));
    }
    scene.sources.media = Arc::new(pictures);
    let fps = Some(Fps::FPS_25);
    let facts = MediaFacts { kind: MediaKind::Image, size: SIZE, fps, seconds: 2.0, has_sound: false };
    let add = |(path, _): &(&str, _)| {
        let media = scene.edit(|e| Ok(e.add_media("a", path, facts.clone())));
        scene.add(LayerKind::Image { media })
    };
    all.iter().map(add).collect()
}

/// A round thing on a striped wall that goes this many texels each frame, and a roto of it that trembles and is gone in
/// the frame `LOST`.
struct Trembling;

const LOST: i64 = 12;

/// How much of the round thing is there, `wider` than it is.
fn passing(n: usize, frame: Frame, wider: f64) -> f64 {
    let (x, y) = ((n % SIZE[0] as usize) as f64 + 0.5, (n / SIZE[0] as usize) as f64 + 0.5);
    let to_middle = (x - 40.0 - 3.0 * frame.0 as f64).hypot(y - 60.0);
    ((20.0 + wider - to_middle) / 3.0 + 0.5).clamp(0.0, 1.0)
}

impl MediaPictures for Trembling {
    fn picture(&self, item: &MediaItem, frame: Frame) -> Answer {
        let trembles = [2.0, -2.0, 0.5, -1.0, 1.0][frame.0.rem_euclid(5) as usize];
        let wall = |n: usize| 0.3 + 0.1 * ((n % SIZE[0] as usize) as f64 / 5.0).sin() * ((n / 800) as f64).cos();
        let skin = |n: usize| 0.75 + 0.1 * (((n % SIZE[0] as usize) as f64 - 3.0 * frame.0 as f64) / 4.0).sin();
        let is_roto = item.path == "roto";
        let there = if is_roto && frame.0 == LOST { 0.0 } else { 1.0 };
        let texel = |n: usize| {
            let a = passing(n, frame, if is_roto { trembles } else { 0.0 });
            let grey = if is_roto { a * there } else { skin(n) * a + wall(n) * (1.0 - a) };
            let grey = (grey * 65_535.0).round() as u16;
            [grey, grey, grey, u16::MAX].into_iter().flat_map(u16::to_le_bytes)
        };
        let bytes = (0..(SIZE[0] * SIZE[1]) as usize).flat_map(texel).collect();
        let picture = Picture::from_planes(SIZE, Layout::Rgba16, Coding::default(), vec![bytes]).unwrap();
        Some(Ok(Arc::new(picture)))
    }
}

/// How much is there of a head with thin hair around it, and a rough mask of the head alone.
pub fn head() -> (Vec<f64>, Vec<f64>) {
    let [w, h] = SIZE.map(f64::from);
    let each = |f: &dyn Fn(f64, f64) -> f64| -> Vec<f64> {
        (0..SIZE[0] * SIZE[1]).map(|n| f(f64::from(n % SIZE[0]) + 0.5, f64::from(n / SIZE[0]) + 0.5)).collect()
    };
    let round = |x: f64, y: f64, r: f64| (r + 0.5 - (x - w / 2.0).hypot(y - h / 2.0)).clamp(0.0, 1.0);
    let hair = |x: f64, y: f64| {
        let (far, turn) = ((x - w / 2.0).hypot(y - h / 2.0), (y - h / 2.0).atan2(x - w / 2.0));
        // Forty of them, each a texel wide, and thinner towards the end.
        let to_next = (turn * 40.0 / std::f64::consts::TAU + far * 0.03).rem_euclid(1.0) - 0.5;
        let aside = to_next.abs() * far * std::f64::consts::TAU / 40.0;
        (1.1 - aside).clamp(0.0, 1.0) * ((44.0 - far) / 8.0).clamp(0.0, 1.0)
    };
    (each(&|x, y| round(x, y, 32.0).max(hair(x, y))), each(&|x, y| round(x, y, 33.0)))
}

pub fn mixed(front: [f64; 3], behind: [f64; 3], a: f64) -> [f64; 3] {
    std::array::from_fn(|n| front[n] * a + behind[n] * (1.0 - a))
}

/// `shape` cuts the picture through the Mask effect.
pub fn cut(color: Color<'_>, shape: &[f64]) -> (Scene, LayerId) {
    let mut scene = Scene::of(SIZE);
    let grey = |n: usize| [app_color::to_linear(Curve::Srgb, shape[n]); 3];
    let layers = files(&mut scene, &[("shape", &grey), ("picture", color)]);
    cut_by(&mut scene, layers[1], layers[0]);
    (scene, layers[1])
}

/// How bright `shape` is cuts the layer.
fn cut_by(scene: &mut Scene, layer: LayerId, shape: LayerId) {
    let (mask, _) = scene.mask_on(layer, None);
    let part = scene.edit(|e| e.add_item(mask, app_project::Family::Shape, "matte"));
    scene.set(Thing::Item(part), "layer", Value::Ref(Some(Thing::Layer(shape))));
    scene.set(Thing::Item(part), "matte_from", Value::choice("brightness"));
    scene.set(Thing::Layer(shape), "opacity", Value::Number(0.0));
}

pub fn number(param: &str, value: f64) -> (&str, Value) {
    (param, Value::Number(value))
}

/// How far the alpha is from what is right, on average where one of the two is not all in or all out.
pub fn wrong(is: &Pixels, right: &[f64]) -> f64 {
    let all = is.rgba.as_chunks::<4>().0.iter().zip(right).map(|(texel, a)| (f64::from(texel[3]), *a));
    let edge: Vec<_> =
        all.filter(|(a, b)| [a, b].iter().any(|n| (0.01..0.99).contains(*n)) || (a - b).abs() > 0.01).collect();
    edge.iter().map(|(a, b)| (a - b).abs()).sum::<f64>() / edge.len().max(1) as f64
}

#[test]
fn hair_that_the_mask_lost_comes_back_and_loses_the_background() {
    let (right, rough) = head();
    let picture = |n: usize| mixed(HAIR, GREEN, right[n]);
    let (mut scene, layer) = cut(&picture, &rough);
    let before = wrong(&scene.light(), &right);
    let effect = scene.effect_with(layer, "clean_matte", &[number("matte_hair", 14.0)]);
    let is = scene.light();
    let after = wrong(&is, &right);
    assert!(after < before * 0.4, "{before} before, {after} after");
    scene.set(effect, "matte_edge_color", Value::Number(100.0));
    let clean = scene.light();
    let green = |is: &Pixels| {
        let part = is.rgba.as_chunks::<4>().0.iter().filter(|c| (0.2..0.9).contains(&c[3]));
        let all: Vec<_> = part.map(|c| (f64::from(c[1] / c[3]) - HAIR[1]).abs()).collect();
        all.iter().sum::<f64>() / all.len() as f64
    };
    assert!(green(&clean) < green(&is) * 0.35, "{} before, {} after", green(&is), green(&clean));
}

#[test]
fn holes_and_specks_go_and_what_hangs_on_stays() {
    let all = |x: usize, y: usize, [l, t, r, b]: [usize; 4]| (l..r).contains(&x) && (t..b).contains(&y);
    let is_in = |n: usize| {
        let (x, y) = (n % SIZE[0] as usize, n / SIZE[0] as usize);
        let body = all(x, y, [40, 30, 100, 90]) && !all(x, y, [60, 50, 64, 54]);
        // A strand on the body, and a speck.
        body || all(x, y, [100, 60, 130, 61]) || all(x, y, [20, 20, 24, 24])
    };
    let shape: Vec<_> = (0..(SIZE[0] * SIZE[1]) as usize).map(|n| f64::from(u8::from(is_in(n)))).collect();
    let (mut scene, layer) = cut(&|_| HAIR, &shape);
    let hair = HAIR.map(|n| n as f32);
    let there = [hair[0], hair[1], hair[2], 1.0];
    near(scene.light().at(62, 52), [0.0; 4]);
    scene.effect_with(layer, "clean_matte", &[number("matte_clean", 4.0)]);
    let is = scene.light();
    near(is.at(62, 52), there);
    near(is.at(22, 22), [0.0; 4]);
    for (x, y) in [(40, 30), (99, 89), (120, 60), (129, 60)] {
        near(is.at(x, y), there);
    }
    for (x, y) in [(39, 40), (100, 89), (120, 61), (131, 60)] {
        near(is.at(x, y), [0.0; 4]);
    }
}

#[test]
fn by_brightness_the_black_goes_and_over_black_nothing_is_changed() {
    let fire = |n: usize| [1.0, 0.5, 0.1].map(|c| c * (n % 160) as f64 / 160.0);
    let mut scene = Scene::of(SIZE);
    let layer = files(&mut scene, &[("fire", &fire)])[0];
    let before = scene.light();
    let effect = scene.effect_with(layer, "clean_matte", &[("matte_from", Value::choice("brightness"))]);
    let is = scene.light();
    for (now, was) in is.rgba.as_chunks::<4>().0.iter().zip(before.rgba.as_chunks::<4>().0) {
        near([now[0], now[1], now[2], 1.0], *was);
        assert!((now[3] - now[0]).abs() < 0.001);
    }
    // Made denser, the colour itself stays the same.
    scene.set(effect, "matte_contrast", Value::Number(50.0));
    let [r, g, _, a] = scene.light().at(100, 50);
    assert!((a - 0.75).abs() < 0.01 && (r - a).abs() < 0.01 && (g / a - 0.5).abs() < 0.01, "{r} {g} {a}");
}

#[test]
fn it_shows_the_matte_and_shapes_the_edge() {
    let shape: Vec<_> =
        (0..SIZE[0] * SIZE[1]).map(|n| f64::from((n % 160).saturating_sub(60).min(40)) / 40.0).collect();
    let (mut scene, layer) = cut(&|_| HAIR, &shape);
    let effect = scene.effect_with(layer, "clean_matte", &[("key_view", Value::choice("matte"))]);
    let shown = scene.shown(1);
    near(shown.at(80, 60), [0.5, 0.5, 0.5, 1.0]);
    near(shown.at(20, 60), [0.0, 0.0, 0.0, 1.0]);
    scene.set(effect, "key_view", Value::choice("result"));
    near(scene.light().at(20, 60), [0.0; 4]);
    scene.set(effect, "matte_contrast", Value::Number(100.0));
    let is = scene.light();
    assert!(is.at(78, 60)[3] < 0.01 && is.at(82, 60)[3] > 0.99);
    // Where it grows, the picture that was cut away comes back.
    scene.set(effect, "matte_size", Value::Number(10.0));
    let is = scene.light();
    near(is.at(73, 60), [HAIR[0] as f32, HAIR[1] as f32, HAIR[2] as f32, 1.0]);
    near(is.at(66, 60), [0.0; 4]);
}

#[test]
fn after_a_green_screen_the_colours_that_come_back_are_not_green() {
    let (right, _) = head();
    let picture = |n: usize| mixed(HAIR, GREEN, right[n]);
    let mut scene = Scene::of(SIZE);
    let layer = files(&mut scene, &[("picture", &picture)])[0];
    scene.effect_with(layer, "chroma_key", &[number("key_black", 0.6)]);
    scene.effect_with(layer, "clean_matte", &[number("matte_hair", 10.0), number("matte_edge_color", 100.0)]);
    let is = scene.light();
    assert!(wrong(&is, &right) < 0.3, "{}", wrong(&is, &right));
    for texel in is.rgba.as_chunks::<4>().0.iter().filter(|c| c[3] > 0.3) {
        assert!(texel[1] <= texel[0] * 1.02, "{texel:?}");
    }
}

#[test]
fn a_roto_that_trembles_comes_to_rest_and_goes_with_what_moves() {
    let mut scene = Scene::of(SIZE);
    scene.sources.media = Arc::new(Trembling);
    let [shape, layer] = ["roto", "film"].map(|path| {
        let facts =
            MediaFacts { kind: MediaKind::Video, size: SIZE, fps: Some(Fps::FPS_25), seconds: 2.0, has_sound: false };
        let media = scene.edit(|e| Ok(e.add_media("a", path, facts)));
        scene.add(LayerKind::Video { media })
    });
    cut_by(&mut scene, layer, shape);
    let effect = scene.effect_with(layer, "clean_matte", &[]);
    let mut far_off = |frame: i64| {
        let right: Vec<_> = (0..(SIZE[0] * SIZE[1]) as usize).map(|n| passing(n, Frame(frame), 0.0)).collect();
        [0.0, 100.0].map(|steady| {
            scene.set(effect, "matte_steady", Value::Number(steady));
            wrong(&scene.light_of(frame as f64), &right)
        })
    };
    let [before, after] = far_off(LOST);
    assert!(before > 0.8 && after < 0.2, "gone in one frame: {before} before, {after} after");
    let all: Vec<_> = (15..20).map(&mut far_off).collect();
    let [before, after] = [0, 1].map(|n| all.iter().map(|both| both[n]).sum::<f64>() / 5.0);
    assert!(after < before * 0.45, "{before} before, {after} after");
    // The first frame has nothing before it.
    let [before, after] = far_off(0);
    assert!(after < before, "{before} before, {after} after");
}
