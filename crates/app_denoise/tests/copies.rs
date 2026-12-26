//! From a film with noise in it to clean copies on the disk, and back to the viewer.

#![cfg(test)]

use app_denoise::{CleanLink, CleanSetup, WithClean};
use app_media::{FilmColor, FilmKind, FilmSpec, FilmWriter, MediaPool, RgbaImage, Squeeze, look_into, to_rgba};
use app_project::{Address, CompId, Family, LayerId, LayerKind, MediaItem, Name, Place, Span, Store, Thing};
use app_render::{CleanAsk, Cleaning, Files, Gpu, MediaPictures, Renderer};
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SIZE: [u32; 2] = [128, 96];
const FRAMES: i64 = 60;

fn picture(n: i64, alpha: bool) -> RgbaImage {
    let mut image = RgbaImage::new(SIZE);
    let mut dice = n as u64 + 1;
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let (x, y) = (i as u32 % SIZE[0], i as u32 / SIZE[0]);
        // The frame can be told from how bright it is.
        let there = 20_000.0 + 200.0 * n as f64 + 6000.0 * (f64::from(x) / 9.0).sin() * (f64::from(y) / 14.0).cos();
        let mut noise = || {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (dice >> 48) as f64 / 65_536.0 - 0.5
        };
        let mut value = || (there + 5000.0 * (noise() + noise())) as u16;
        *pixel = [value(), value(), value(), if alpha { 30_000 } else { u16::MAX }];
    }
    image
}

fn film(path: &Path, alpha: bool) {
    let kind = if alpha { FilmKind::Prores4444 } else { FilmKind::Prores422Hq };
    let (fps, color, squeeze) = (Fps::FPS_25, FilmColor::Rec709, Squeeze::default());
    let spec = FilmSpec { size: SIZE, fps, kind, alpha, color, sound: None, squeeze, deep: true };
    let mut film = FilmWriter::create(path, &spec, true).unwrap();
    (0..FRAMES).for_each(|n| film.push(&picture(n, alpha)).unwrap());
    film.finish().unwrap();
}

struct Bench {
    folder: tempfile::TempDir,
    pool: Arc<MediaPool>,
    gpu: Gpu,
    store: Store,
    comp: CompId,
    layer: LayerId,
}

impl Bench {
    fn new(alpha: bool) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("film.mov");
        film(&path, alpha);
        let facts = look_into(&path).unwrap().facts;
        let mut store = Store::default();
        let made = store.edit("a", Place::default(), |e| {
            let comp = e.add_comp(Name::Word("a".into()), SIZE, Fps::FPS_25, Frame(FRAMES));
            let track = e.comp(comp)?.tracks[0].id;
            let media = e.add_media("film", &path.to_string_lossy(), facts);
            let span = Span { start: Frame(0), end: Frame(FRAMES) };
            let layer = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
            e.add_item(Thing::Layer(layer), Family::Effect, "denoise")?;
            Ok((comp, layer))
        });
        let (comp, layer) = made.unwrap();
        let pool = Arc::new(MediaPool::new(1 << 28, None).unwrap());
        let gpu = Gpu::without_window().expect("no graphics card: apt install mesa-vulkan-drivers");
        Self { folder, pool, gpu, store, comp, layer }
    }

    fn setup(&self) -> CleanSetup {
        CleanSetup { folder: self.folder.path().join("clean"), most_bytes: 1 << 30 }
    }

    fn link(&self) -> Arc<CleanLink> {
        Arc::new(CleanLink::start(self.setup(), self.gpu.clone(), self.pool.clone()).unwrap())
    }

    fn follow(&self, link: &CleanLink, hold: bool) {
        link.follow(self.store.project(), Some((self.comp, Frame(50))), hold, 0);
    }

    fn item(&self) -> Arc<MediaItem> {
        self.store.project().media().next().unwrap().clone()
    }

    fn cleaning(&self) -> Option<Cleaning> {
        let project = self.store.project();
        Cleaning::of_layer(project, self.comp, project.layer(self.layer).unwrap())
    }

    /// What the viewer gets, when he waits for it.
    fn seen(&self, link: &Arc<CleanLink>, frame: i64) -> Option<RgbaImage> {
        let files = WithClean::new(Arc::new(Files::to_watch(self.pool.clone())), link.clone());
        let (item, began) = (self.item(), Instant::now());
        while began.elapsed() < Duration::from_secs(3) {
            let ask = CleanAsk { item: &item, frame: Frame(frame), cleaning: self.cleaning().unwrap() };
            if let Some(picture) = files.cleaned(&ask) {
                return Some(to_rgba(&picture));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    fn files(&self) -> Vec<PathBuf> {
        let folders = std::fs::read_dir(self.folder.path().join("clean")).into_iter().flatten().flatten();
        let files = folders.flat_map(|f| std::fs::read_dir(f.path()).unwrap().flatten()).map(|f| f.path());
        files.filter(|f| f.extension().is_some_and(|e| e == "mov")).collect()
    }
}

fn wait(link: &CleanLink) {
    let began = Instant::now();
    while !link.is_done() {
        assert!(began.elapsed() < Duration::from_secs(60), "it takes too long");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn apart(a: &RgbaImage, b: &RgbaImage) -> f64 {
    let far = a.pixels.iter().zip(&b.pixels).map(|(a, b)| f64::from(a[1].abs_diff(b[1])));
    far.sum::<f64>() / a.pixels.len() as f64
}

#[test]
fn clean_copies_are_made_and_seen_and_found_again() {
    let bench = Bench::new(false);
    let link = bench.link();
    bench.follow(&link, true);
    std::thread::sleep(Duration::from_millis(2500));
    assert!(bench.files().is_empty() && !link.is_done(), "the card is needed for something else");
    bench.follow(&link, false);
    wait(&link);
    assert_eq!(bench.files().len(), 2, "one for each 48 frames");

    let mut renderer = Renderer::new(bench.gpu.clone());
    let files = Files::to_export(bench.pool.clone());
    for frame in [0, 47, 48, 59] {
        let seen = bench.seen(&link, frame).unwrap();
        let cleaning = bench.cleaning().unwrap();
        let mut now = |n| renderer.clean_frame(&files, (&bench.item(), Frame(n)), cleaning, SIZE).unwrap();
        let (own, other) = (apart(&seen, &now(frame)), apart(&seen, &now((frame + 3) % FRAMES)));
        assert!(own < 120.0 && other > own * 3.0, "frame {frame}: {own} from its own, {other} from another");
    }

    // The next time the app starts they are there, and one that is broken is made again.
    drop(link);
    let before = bench.files();
    let first = before.iter().find(|f| f.ends_with("0.mov")).unwrap();
    std::fs::write(first, "not a film").unwrap();
    bench.pool.forget(first);
    let link = bench.link();
    bench.follow(&link, false);
    wait(&link);
    assert!(bench.seen(&link, 50).is_some());
    let broken = std::fs::metadata(first).unwrap().len();
    assert_eq!(broken, 10, "nobody has looked at it yet");
    let _ = bench.seen(&link, 3);
    wait(&link);
    assert!(std::fs::metadata(first).unwrap().len() > 1000);
}

#[test]
fn only_what_stands_still_and_covers_all_is_made() {
    let mut bench = Bench::new(true);
    let link = bench.link();
    bench.follow(&link, false);
    wait(&link);
    assert!(bench.files().is_empty(), "there is no room for what is see-through");

    let effect = bench.store.project().layer(bench.layer).unwrap().items.of(Family::Effect)[0].id;
    let strength = Address::new(Thing::Item(effect), "denoise_strength");
    assert!(bench.cleaning().is_some());
    let place = Place::default();
    bench.store.edit("key", place.clone(), |e| e.add_key(&strength, Frame(0))).unwrap();
    assert_eq!(bench.cleaning(), None, "it may be another way in each frame");
    bench.store.undo().unwrap();
    bench.store.edit("off", place, |e| e.item(effect).map(|i| i.enabled = false)).unwrap();
    assert_eq!(bench.cleaning(), None);
}
