//! The edge Clean Matte asks a model for, through the helper as in the app. The helper is this program, started again.
//! With the real model only when MATTE_TEST names a folder with `runtime/libonnxruntime.so` and
//! `models/vitmatte_s.onnx`: see `docs/decisions/0029-clean-matte.md`.

#![cfg(test)]

use app_cutout::{CutoutFault, CutoutLink, CutoutSetup, MatteMaker, WithCutouts};
use app_media::{Coding, Layout, MediaError, Picture};
use app_project::{
    Address, CompId, Family, LayerKind, MediaFacts, MediaItem, MediaKind, Name, Place, Span, Store, Thing, Value,
};
use app_render::{Gpu, MediaPictures, RenderError, Renderer, Shot, Sources};
use app_text::Fonts;
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SIZE: [u32; 2] = [480, 360];
const FRAMES: i64 = 3;

fn main() {
    if app_cutout::help() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    a_model_that_can_not_run(folder.path());
    println!("a model that can not run: ok");
    let Some(test) = std::env::var_os("MATTE_TEST").map(PathBuf::from) else {
        println!("no MATTE_TEST: not tested with the real model");
        return;
    };
    made_before_he_looks(folder.path(), &test);
    println!("made before he looks: ok");
}

/// How much is there of a round head with thin hair, which turns a little each frame.
fn hairy(x: f64, y: f64, frame: i64) -> f64 {
    let (x, y) = (x - 240.0, y - 180.0);
    let (far, turn) = (x.hypot(y), y.atan2(x) + frame as f64 * 0.02);
    let to_next = (turn * 60.0 / std::f64::consts::TAU + far * 0.01).rem_euclid(1.0) - 0.5;
    let aside = to_next.abs() * far * std::f64::consts::TAU / 60.0;
    let hair = (1.6 - aside).clamp(0.0, 1.0) * ((132.0 - far) / 25.0).clamp(0.0, 1.0);
    (96.5 - far).clamp(0.0, 1.0).max(hair)
}

/// `picture` is the head before a wall, `shape` a rough mask of it.
struct Head {
    waits: bool,
}

impl MediaPictures for Head {
    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        let texel = |n: u32| {
            let (x, y) = (f64::from(n % SIZE[0]) + 0.5, f64::from(n / SIZE[0]) + 0.5);
            let color = if item.path == "shape" {
                [(104.5 - (x - 240.0).hypot(y - 180.0)).clamp(0.0, 1.0); 3]
            } else {
                let a = hairy(x, y, frame.0);
                let wall = 0.45 + 0.1 * (x / 40.0).sin() * (y / 30.0).cos();
                [[0.85, wall * 0.5], [0.7, wall], [0.4, wall * 0.8]].map(|[head, wall]| head * a + wall * (1.0 - a))
            };
            let [r, g, b] = color.map(|v| (v * 65_535.0).round() as u16);
            [r, g, b, u16::MAX].into_iter().flat_map(u16::to_le_bytes)
        };
        let bytes = (0..SIZE[0] * SIZE[1]).flat_map(texel).collect();
        Picture::from_planes(SIZE, Layout::Rgba16, Coding::default(), vec![bytes]).map(|picture| Ok(Arc::new(picture)))
    }

    fn is_strict(&self) -> bool {
        self.waits
    }
}

struct Bench {
    store: Store,
    comp: CompId,
    link: Arc<CutoutLink>,
    gpu: Gpu,
    renderer: Renderer,
}

impl Bench {
    fn new(setup: CutoutSetup) -> Self {
        let mut store = Store::default();
        let facts =
            MediaFacts { kind: MediaKind::Video, size: SIZE, fps: Some(Fps::FPS_25), seconds: 2.0, has_sound: false };
        let made = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), SIZE, Fps::FPS_25, Frame(FRAMES));
            let mut add = |path: &str| {
                let media = e.add_media("film", path, facts.clone());
                let track = e.add_track(comp, None)?;
                let span = Span { start: Frame(0), end: Frame(FRAMES) };
                e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)
            };
            let (shape, layer) = (add("shape")?, add("picture")?);
            let mask = e.add_mask(comp, Name::own("Mask"), None)?;
            let part = e.add_item(Thing::Mask(mask), Family::Shape, "matte")?;
            let user = e.add_item(Thing::Layer(layer), Family::Effect, "mask")?;
            let clean = e.add_item(Thing::Layer(layer), Family::Effect, "clean_matte")?;
            let values = [
                (Thing::Item(part), "layer", Value::Ref(Some(Thing::Layer(shape)))),
                (Thing::Item(part), "matte_from", Value::choice("brightness")),
                (Thing::Layer(shape), "opacity", Value::Number(0.0)),
                (Thing::Item(user), "mask", Value::Ref(Some(Thing::Mask(mask)))),
                (Thing::Item(clean), "matte_hair", Value::Number(36.0)),
                (Thing::Item(clean), "matte_hair_by", Value::choice("model")),
            ];
            for (owner, param, value) in values {
                e.change_value(&Address::new(owner, param), Frame(0), &value, false)?;
            }
            Ok(comp)
        });
        let gpu = Gpu::without_window().expect("no graphics card: apt install mesa-vulkan-drivers");
        let link = Arc::new(CutoutLink::start(setup).unwrap());
        Self { store, comp: made.unwrap(), link, renderer: Renderer::new(gpu.clone()), gpu }
    }

    fn sources(&self, waits: bool) -> Sources {
        let media = Arc::new(WithCutouts::new(Arc::new(Head { waits }), self.link.clone()));
        Sources { fonts: Arc::new(Fonts::new()), expressions: None, media }
    }

    /// How far the alpha is from what is right, on average where there is hair.
    fn wrong(&mut self, frame: i64, waits: bool) -> Result<f64, RenderError> {
        let shot = Shot::new(self.comp, frame as f64);
        let picture = self.renderer.light(self.store.project(), &shot, &self.sources(waits))?;
        let pixels = self.renderer.read(&picture.texture)?;
        let (mut sum, mut count) = (0.0, 0.0);
        for (n, texel) in pixels.rgba.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = ((n % SIZE[0] as usize) as f64 + 0.5, (n / SIZE[0] as usize) as f64 + 0.5);
            if (98.0..130.0).contains(&(x - 240.0).hypot(y - 180.0)) {
                sum += (f64::from(texel[3]) - hairy(x, y, frame)).abs();
                count += 1.0;
            }
        }
        Ok(sum / count)
    }
}

fn a_model_that_can_not_run(folder: &Path) {
    let models = folder.join("models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::write(models.join("vitmatte_s.onnx"), "not a model").unwrap();
    let mut setup = CutoutSetup::new(folder.join("broken"), 1 << 30, std::env::current_exe().ok());
    (setup.runtime, setup.models) = (Some(folder.join("nothing")), Some(models));
    // On Windows a library that is not there would be fetched.
    if cfg!(windows) {
        setup.program = None;
    }
    let mut bench = Bench::new(setup);
    let quick = bench.wrong(0, false).unwrap();
    assert!(bench.renderer.is_waiting() && bench.link.mattes().take_news().is_empty());
    let Err(RenderError::File { error: MediaError::NotMade { code, .. }, .. }) = bench.wrong(0, true) else {
        panic!("a film was made without the edge he asked for")
    };
    assert_eq!(code, "error.cutout.runtime");
    assert!(bench.link.has_failed());
    assert!(bench.link.take_news().is_empty(), "it is not the roto brush");
    assert!(matches!(bench.link.mattes().take_news()[..], [CutoutFault::Runtime(_)]));
    assert_eq!(bench.wrong(0, false).unwrap(), quick);
    assert!(!bench.renderer.is_waiting(), "nothing more will come");
    bench.link.retry();
    assert!(!bench.link.has_failed());
}

fn made_before_he_looks(folder: &Path, test: &Path) {
    let setup = CutoutSetup {
        runtime: Some(test.join("runtime")),
        models: Some(test.join("models")),
        ..CutoutSetup::new(folder.join("real"), 1 << 30, std::env::current_exe().ok())
    };
    let mut bench = Bench::new(setup);
    let quick = bench.wrong(1, false).unwrap();
    assert!(bench.renderer.is_waiting());
    let maker = MatteMaker::start(bench.link.clone(), bench.gpu.clone()).unwrap();
    let began = Instant::now();
    maker.follow((bench.store.project(), 0), bench.sources(true), Some((bench.comp, Frame(1))), false);
    for frame in 0..FRAMES {
        loop {
            let found = bench.wrong(frame, false).unwrap();
            if !bench.renderer.is_waiting() {
                assert!(bench.link.mattes().take_news().is_empty(), "it failed");
                println!("frame {frame}: {found:.3} off, the quick one {quick:.3}");
                assert!(found < 0.15);
                break;
            }
            assert!(began.elapsed() < Duration::from_secs(300), "it never comes");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    println!("{FRAMES} frames: {:?}", began.elapsed());
}
