//! Films and pictures from files, held up against `app_media::to_rgba` and `app_color`, which say what is right.

use crate::denoise::Two;
use crate::graphs::Graph;
use crate::scene::{RED, SIZE, Scene, near};
use app_media::{Chroma, Coding, Layout, Matrix, MediaError, Picture, to_rgba};
use app_project::{LayerId, LayerKind, MediaFacts, MediaItem, MediaKind, ScenePass, SceneSource, Thing, Value};
use app_render::{Engine, Gpu, Job, MediaPictures, RenderError, Renderer, Shot};
use app_time::{Fps, Frame};
use std::sync::{Arc, Mutex};

pub type Answer = Option<Result<Arc<Picture>, MediaError>>;

/// Files that are only made up. `None` = not read yet.
pub struct Files {
    answer: Mutex<Box<dyn Fn(Frame) -> Answer + Send>>,
    pub wishes: Mutex<Vec<Frame>>,
    is_strict: bool,
}

impl Files {
    pub fn new(answer: impl Fn(Frame) -> Answer + Send + 'static) -> Arc<Self> {
        Arc::new(Self { answer: Mutex::new(Box::new(answer)), wishes: Mutex::default(), is_strict: false })
    }

    pub fn of(picture: Picture) -> Arc<Self> {
        let picture = Arc::new(picture);
        Self::new(move |_| Some(Ok(picture.clone())))
    }

    pub fn now(&self, answer: impl Fn(Frame) -> Answer + Send + 'static) {
        *self.answer.lock().unwrap() = Box::new(answer);
    }
}

impl MediaPictures for Files {
    fn picture(&self, _: &MediaItem, frame: Frame) -> Answer {
        // Also after an answer that broke.
        self.answer.lock().unwrap_or_else(std::sync::PoisonError::into_inner)(frame)
    }

    fn prepare(&self, wants: Vec<(Arc<MediaItem>, Frame)>) {
        *self.wishes.lock().unwrap() = wants.into_iter().map(|(_, frame)| frame).collect();
    }

    fn is_strict(&self) -> bool {
        self.is_strict
    }
}

pub fn film(scene: &mut Scene, files: Arc<Files>, size: [u32; 2]) -> LayerId {
    scene.sources.media = files;
    let fps = Some(Fps::FPS_25);
    let facts = MediaFacts { kind: MediaKind::Video, size, fps, seconds: 2.0, has_sound: false };
    let media = scene.edit(|e| Ok(e.add_media("a", "a.mov", facts)));
    scene.add(LayerKind::Video { media })
}

/// Numbers that are different everywhere, from black to the top.
fn plane(size: [u32; 2], bits: u8, seed: u32) -> Vec<u8> {
    let top = (1_u32 << bits) - 1;
    let number = |x: u32, y: u32| (x * 37 + y * 91 + seed * 53 + x * y) * (top / 255).max(1) % (top + 1);
    let all = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| number(x, y)));
    if bits > 8 { all.flat_map(|n| (n as u16).to_le_bytes()).collect() } else { all.map(|n| n as u8).collect() }
}

fn yuv(size: [u32; 2], (chroma, bits, alpha): (Chroma, u8, bool), coding: Coding) -> Picture {
    let [across, down] = chroma.shift();
    let small = [size[0].div_ceil(1 << across), size[1].div_ceil(1 << down)];
    let mut planes = vec![plane(size, bits, 0), plane(small, bits, 1), plane(small, bits, 2)];
    if alpha {
        planes.push(plane(size, bits, 3));
    }
    Picture::from_planes(size, Layout::Yuv { chroma, bits, alpha }, coding, planes).unwrap()
}

fn rgba(size: [u32; 2], color: [u8; 4]) -> Picture {
    let bytes = color.repeat((size[0] * size[1]) as usize);
    Picture::from_planes(size, Layout::Rgba8, Coding::default(), vec![bytes]).unwrap()
}

fn grey(value: u8) -> Picture {
    rgba(SIZE, [value, value, value, 255])
}

#[test]
fn every_layout_gives_the_same_colours_as_the_rest_of_the_app() {
    let full = Coding { matrix: Matrix::Rec601, full_range: true };
    let wide = Coding { matrix: Matrix::Rec2020, full_range: false };
    for (kind, coding) in [
        ((Chroma::Quarter, 8, false), Coding::default()),
        ((Chroma::Quarter, 10, false), wide),
        ((Chroma::Half, 10, false), Coding::default()),
        ((Chroma::Half, 12, false), full),
        ((Chroma::Full, 12, true), Coding::default()),
    ] {
        let picture = yuv(SIZE, kind, coding);
        let right = to_rgba(&picture);
        let mut scene = Scene::new();
        film(&mut scene, Files::of(picture), SIZE);
        let is = scene.light();
        let profile = app_color::profile("rec709").unwrap();
        for (x, y) in [(0, 0), (1, 0), (2, 1), (31, 7), (32, 8), (33, 9), (62, 30), (63, 31)] {
            let [r, g, b, a] = right.pixels[(y * SIZE[0] + x) as usize].map(|n| f64::from(n) / 65_535.0);
            let [r, g, b] = profile.to_linear([r, g, b]).map(|n| (n * a) as f32);
            // Those for the lists have nothing above white.
            let there = is.at(x, y);
            let there = there.map(|n| n.min(there[3]));
            let far = there.iter().zip([r, g, b, a as f32]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(far < 0.003, "{kind:?} at {x} {y}: {there:?} should be {:?}", [r, g, b, a as f32]);
        }
    }
}

#[test]
fn every_colour_profile_is_the_same_on_the_card() {
    let steps = 64;
    let bytes: Vec<u8> = (0..32).flat_map(|_| (0..steps).flat_map(|x| [x * 4, 255 - x * 4, x * 2, 255])).collect();
    for profile in app_color::profiles() {
        for is_soft in [false, true] {
            let picture = Picture::from_planes(SIZE, Layout::Rgba8, Coding::default(), vec![bytes.clone()]).unwrap();
            let mut scene = Scene::new();
            let layer = film(&mut scene, Files::of(picture), SIZE);
            let media = scene.store.project().layer(layer).unwrap().kind.media().unwrap();
            scene.edit(|e| {
                let item = e.media_item(media)?;
                item.color.picked = Some(profile.code.into());
                item.color.soft_highlights = is_soft;
                Ok(())
            });
            let is = scene.light();
            for x in [0_u8, 1, 9, 20, 33, 47, 63] {
                let color = [x * 4, 255 - x * 4, x * 2].map(|n| f64::from(n) / 255.0);
                let mut light = profile.to_linear(color);
                if is_soft && profile.is_bright() {
                    light = app_color::soften_color(light);
                }
                let there = is.at(u32::from(x), 5);
                for (is, wanted) in there.iter().zip(light) {
                    let far = (f64::from(*is) - wanted).abs() / wanted.abs().max(1.0);
                    assert!(far < 0.004, "{} at {x}: {there:?} should be {light:?}", profile.code);
                }
            }
        }
    }
}

#[test]
fn a_light_copy_fills_the_same_place_and_a_large_film_is_made_smaller_in_light() {
    let mut scene = Scene::new();
    film(&mut scene, Files::of(rgba([32, 16], [255, 0, 0, 255])), SIZE);
    let is = scene.shown(1);
    near(is.at(0, 0), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(63, 31), [1.0, 0.0, 0.0, 1.0]);

    // Black and white in turn is half the light, whatever the size.
    let stripes: Vec<u8> = (0..256 * 128).flat_map(|n| if n % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] }).collect();
    let stripes = Picture::from_planes([256, 128], Layout::Rgba8, Coding::default(), vec![stripes]).unwrap();
    let mut scene = Scene::new();
    let layer = film(&mut scene, Files::of(stripes), [256, 128]);
    scene.set(Thing::Layer(layer), "scale", Value::Pair([25.0, 25.0]));
    near(scene.light().at(20, 20), [0.5, 0.5, 0.5, 1.0]);
}

#[test]
fn the_right_frame_is_seen_and_the_next_ones_are_asked_for() {
    let files = Files::new(|frame| Some(Ok(Arc::new(grey(frame.0 as u8 * 5)))));
    let mut scene = Scene::new();
    film(&mut scene, files.clone(), SIZE);
    let is = scene.shown_as(&Shot { frame: 20.0, ..scene.shot() });
    near(is.at(5, 5), [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0]);
    let wishes = files.wishes.lock().unwrap().clone();
    assert_eq!(wishes.first(), Some(&Frame(20)));
    assert_eq!(wishes.last(), Some(&Frame(28)));
}

#[test]
fn until_a_frame_is_here_the_last_one_stands() {
    let files = Files::of(grey(255));
    let mut scene = Scene::new();
    scene.solid(RED);
    film(&mut scene, files.clone(), SIZE);
    near(scene.shown(1).at(5, 5), [1.0; 4]);
    assert!(!scene.renderer.is_waiting());
    files.now(|_| None);
    let later = Shot { frame: 3.0, ..scene.shot() };
    near(scene.shown_as(&later).at(5, 5), [1.0; 4]);
    assert!(scene.renderer.is_waiting());
    let black = Arc::new(grey(0));
    files.now(move |_| Some(Ok(black.clone())));
    near(scene.shown_as(&later).at(5, 5), [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_file_that_can_not_be_read_is_left_out_but_stops_an_export() {
    let mut files = Files::new(|_| Some(Err(MediaError::Impossible("broken".into()))));
    let mut scene = Scene::new();
    scene.solid(RED);
    film(&mut scene, files.clone(), SIZE);
    near(scene.shown(1).at(5, 5), [1.0, 0.0, 0.0, 1.0]);
    scene.sources.media = Arc::new(app_render::NoMedia);
    Arc::get_mut(&mut files).unwrap().is_strict = true;
    scene.sources.media = files;
    let answer = scene.renderer.light(scene.store.project(), &scene.shot(), &scene.sources);
    assert!(matches!(answer, Err(RenderError::File { .. })), "{answer:?}");
}

#[test]
fn two_films_in_one_picture_do_not_get_each_others_colours() {
    let mut scene = Scene::new();
    let files = Files::of(grey(0));
    film(&mut scene, files.clone(), SIZE);
    let other = film(&mut scene, files.clone(), SIZE);
    scene.set(Thing::Layer(other), "scale", Value::Pair([50.0, 50.0]));
    let turn = Mutex::new(0_u8);
    // Asked once for each layer, from the bottom up.
    files.now(move |_| {
        let mut turn = turn.lock().unwrap();
        *turn += 1;
        Some(Ok(Arc::new(grey(if *turn == 1 { 255 } else { 51 }))))
    });
    let is = scene.shown(1);
    near(is.at(2, 2), [1.0; 4]);
    near(is.at(32, 16), [0.2, 0.2, 0.2, 1.0]);
}

#[test]
fn the_next_clip_is_fetched_before_the_cut_and_a_film_that_is_not_here_leaves_a_hole() {
    let files = Files::of(grey(255));
    let mut scene = Scene::new();
    let layer = film(&mut scene, files.clone(), SIZE);
    scene.edit(|e| {
        let layer = e.layer(layer)?;
        (layer.span.start, layer.source_start) = (Frame(10), 1.0);
        Ok(())
    });
    let at = |scene: &mut Scene, frame: f64| scene.shown_as(&Shot { frame, ..scene.shot() }).at(5, 5);
    let _ = at(&mut scene, 1.0);
    assert!(files.wishes.lock().unwrap().is_empty());
    let _ = at(&mut scene, 7.0);
    let wishes: Vec<_> = files.wishes.lock().unwrap().iter().map(|f| f.0).collect();
    assert_eq!(wishes, [25, 26, 27, 28, 29, 30], "the first ones of the clip");
    files.now(|_| None);
    near(at(&mut scene, 10.0), [0.0; 4]);
    assert!(scene.renderer.has_hole());
    let white = Arc::new(grey(255));
    files.now(move |_| Some(Ok(white.clone())));
    near(at(&mut scene, 10.0), [1.0; 4]);
    assert!(!scene.renderer.has_hole());
    files.now(|_| None);
    near(at(&mut scene, 11.0), [1.0; 4]);
    assert!(scene.renderer.is_waiting() && !scene.renderer.has_hole(), "the one before stands");
}

#[test]
fn light_from_a_3d_scene_comes_through_as_it_is() {
    // Far above white, below black, and a glow that adds light without covering: 16 bit floats keep them all.
    let color = [4.5_f32, -0.25, 0.125, 1.0];
    let glow = [512.0_f32, 256.0, 0.0, 1.0 / 1024.0];
    for (pixel, wanted) in [(color, color), (glow, [0.5, 0.25, 0.0, 1.0 / 1024.0])] {
        let one: Vec<u8> = pixel.iter().flat_map(|v| half::f16::from_f32(*v).to_le_bytes()).collect();
        let bytes = one.repeat((SIZE[0] * SIZE[1]) as usize);
        let picture = Picture::from_planes(SIZE, Layout::RgbaF16, Coding::default(), vec![bytes]).unwrap();
        let mut scene = Scene::new();
        let layer = film(&mut scene, Files::of(picture), SIZE);
        let media = scene.store.project().layer(layer).unwrap().kind.media().unwrap();
        scene.edit(|e| {
            e.media_item(media)?.color.from_file = Some("linear".into());
            Ok(())
        });
        near(scene.light().at(9, 9), wanted);
    }
}

#[test]
fn distances_are_seen_from_near_to_far_and_are_themselves_in_nodes() {
    let looks = |metres: f32, in_nodes: bool| {
        let one = [metres, metres, metres, 1.0].map(|v| half::f16::from_f32(v).to_le_bytes());
        let bytes = one.as_flattened().repeat((SIZE[0] * SIZE[1]) as usize);
        let picture = Picture::from_planes(SIZE, Layout::RgbaF16, Coding::default(), vec![bytes]).unwrap();
        let mut scene = Scene::new();
        let layer = film(&mut scene, Files::of(picture), SIZE);
        let media = scene.store.project().layer(layer).unwrap().kind.media().unwrap();
        scene.edit(|e| {
            let item = e.media_item(media)?;
            item.color.from_file = Some("linear".into());
            item.scene = Some(SceneSource { scene: "S".into(), camera: None, pass: ScenePass::Depth, first: 1 });
            Ok(())
        });
        if in_nodes {
            let mut graph = Graph::on_layer(scene, layer);
            graph.chain(&[]);
            scene = graph.scene;
            return scene.light().at(9, 9)[0];
        }
        scene.shown(1).at(9, 9)[0]
    };
    let seen = [0.1, 1.0, 10.0, 100.0, 60_000.0].map(|metres| looks(metres, false));
    for (is, wanted) in seen.into_iter().zip([0.0, 0.174, 0.508, 0.841, 1.0]) {
        assert!((is - wanted).abs() < 0.01, "{seen:?}");
    }
    assert!((looks(10.0, true) - 10.0).abs() < 0.01);
}

#[test]
fn a_film_in_nodes_plays_on_over_a_cut_and_after_a_trim() {
    let files = Files::new(|frame| Some(Ok(Arc::new(grey(frame.0 as u8 * 5)))));
    let mut scene = Scene::new();
    film(&mut scene, files, SIZE);
    let layer = scene.solid(RED);
    let media = scene.store.project().media().next().unwrap().id;
    let mut graph = Graph::on_layer(scene, layer);
    let node = graph.add("image", &[("media", Value::Ref(Some(Thing::Media(media))))]);
    graph.ends_with(node, "out");
    let mut scene = graph.scene;
    let seen = |scene: &mut Scene| scene.shown_as(&Shot { frame: 20.0, ..scene.shot() }).at(5, 5);
    near(seen(&mut scene), [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0]);
    let after = scene.edit(|e| e.split_layer(layer, Frame(10)));
    near(seen(&mut scene), [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0]);
    scene.edit(|e| e.trim_start(after, Frame(15)));
    near(seen(&mut scene), [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 1.0]);
}

#[test]
fn a_picture_that_breaks_the_drawing_costs_that_one_alone() {
    let mut scene = Scene::new();
    let files =
        Files::new(|frame| if frame.0 == 3 { panic!("a fault in the drawing") } else { Some(Ok(Arc::new(grey(255)))) });
    film(&mut scene, files, SIZE);
    let engine = Engine::start(Gpu::without_window().unwrap(), || {}).unwrap();
    let mut made = |frame: f64| {
        let shot = Shot { frame, ..scene.shot() };
        engine.ask(Job { project: Arc::clone(scene.store.project()), shot, sources: scene.sources.clone() });
        let began = std::time::Instant::now();
        loop {
            if let Some(finished) = engine.finished() {
                return finished.picture.map(|_| ()).map_err(|why| matches!(why, RenderError::Card(_)));
            }
            assert!(began.elapsed().as_secs() < 60, "nothing came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    assert_eq!([1.0, 3.0, 4.0].map(&mut made), [Ok(()), Err(true), Ok(())]);
}

#[test]
fn when_he_stands_still_a_film_is_not_shown_from_its_light_copy() {
    let mut scene = Scene::new();
    let layer = film(&mut scene, Files::of(grey(200)), SIZE);
    let right = scene.light();
    let two = |room| Arc::new(Two { light: vec![Arc::new(grey(50))], room, ..Two::default() });
    let files = two(usize::MAX);
    scene.sources.media = files.clone();
    let coarse = scene.light();
    assert_ne!(coarse, right);

    // Not read yet: the light copy until it is here.
    let still = Shot { still: true, ..scene.shot() };
    assert_eq!(scene.light_as(&still), coarse);
    assert!(scene.renderer.is_waiting());
    files.film.lock().unwrap().push(Arc::new(grey(200)));
    assert_eq!(scene.light_as(&still), right);
    assert!(!scene.renderer.is_waiting());
    // He drags a value: it does not get coarser under his hand.
    assert_eq!(scene.light(), right);
    // Also when he makes the layer so small that fewer of its pixels are needed.
    scene.set(Thing::Layer(layer), "scale", Value::Pair([40.0, 40.0]));
    let middle = |seen: app_render::Pixels| seen.at(SIZE[0] / 2, SIZE[1] / 2);
    let [small, whole] = [middle(scene.light()), right.at(SIZE[0] / 2, SIZE[1] / 2)];
    assert!((small[0] - whole[0]).abs() < 1e-3, "{small:?} {whole:?}");
    scene.set(Thing::Layer(layer), "scale", Value::Pair([100.0, 100.0]));
    assert_eq!(scene.light_as(&still), right);
    // It is no longer in the memory, but still on the card.
    files.film.lock().unwrap().clear();
    assert_eq!(scene.light_as(&still), right);

    // Without room the originals would push each other out for ever.
    let files = two(1 << 10);
    files.film.lock().unwrap().push(Arc::new(grey(200)));
    let mut scene = Scene::new();
    film(&mut scene, Files::of(grey(200)), SIZE);
    scene.sources.media = files;
    assert_eq!(scene.light_as(&Shot { still: true, ..scene.shot() }), coarse);
    assert!(!scene.renderer.is_waiting());
}

#[test]
fn the_small_one_beside_waits_for_the_other_but_not_forever() {
    let files = Files::new(|_| Some(Ok(Arc::new(grey(255)))));
    let mut scene = Scene::new();
    film(&mut scene, files, SIZE);
    let engine = Engine::start(Gpu::without_window().unwrap(), || {}).unwrap();
    let ask = |frame: f64, is_beside: bool| {
        let shot = Shot { frame, is_beside, ..scene.shot() };
        engine.ask(Job { project: Arc::clone(scene.store.project()), shot, sources: scene.sources.clone() });
    };
    let began = std::time::Instant::now();
    let next = || loop {
        if let Some(finished) = engine.finished() {
            assert!(finished.picture.is_ok());
            return finished.shot.is_beside;
        }
        assert!(began.elapsed().as_secs() < 60, "nothing came");
        std::thread::yield_now();
    };
    // Like a drag: there is always another one to make.
    ask(0.0, false);
    ask(0.0, true);
    ask(1.0, false);
    let mut others = 0;
    for frame in 2.. {
        if next() {
            break;
        }
        others += 1;
        ask(f64::from(frame % 20), false);
    }
    assert!((1..20).contains(&others), "after {others} others");
}

#[test]
fn the_picture_in_the_viewer_and_the_small_one_do_not_forget_what_the_other_waits_for() {
    let files = Files::new(|_| None);
    let mut scene = Scene::new();
    film(&mut scene, files.clone(), SIZE);
    let beside = |frame: f64| Shot { frame, is_beside: true, ..scene.shot() };
    let (small, other) = (beside(10.0), Shot { frame: 30.0, ..scene.shot() });
    let is_wished = |frame: i64| files.wishes.lock().unwrap().contains(&Frame(frame));
    let mut renderer = Renderer::new(Gpu::without_window().unwrap());
    let mut make = |shot: &Shot| drop(renderer.shown(scene.store.project(), shot, &scene.sources).unwrap());
    make(&small);
    make(&other);
    assert!(is_wished(10) && is_wished(30), "the viewer keeps the small one's");
    make(&small);
    assert!(is_wished(10) && is_wished(30), "and the other way round");
    (0..6).for_each(|_| make(&other));
    assert!(!is_wished(10), "it is gone when the small one is");
}
