//! How a poster at 300 DPI goes on this PC, with the engine of the app: `cargo run --release -p app_render --example
//! big_picture`. Draws nothing on screen. Writes `big-picture.txt`, and what the poster looks like as `big-picture.bmp`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, clippy::unwrap_in_result, clippy::panic)]

use app_media::{Coding, FilmColor, Layout, MediaError, Picture};
use app_project::content::StyledText;
use app_project::{
    Address, CompId, Family, LayerId, LayerKind, MediaFacts, MediaItem, MediaKind, Name, Place, Span, Store, Thing,
    Value,
};
use app_render::{Engine, Gpu, Job, MediaPictures, RenderError, Renderer, Shot, Sources};
use app_text::Fonts;
use app_time::{Fps, Frame};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write as _};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Photos that are made up, one for each size.
struct Photos(Vec<Arc<Picture>>);

impl MediaPictures for Photos {
    fn picture(&self, item: &MediaItem, _: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.0.iter().find(|p| p.size() == item.facts.size).cloned().map(Ok)
    }
}

/// Soft colours with fine grain in them, so nothing is plain.
fn photo(size: [u32; 2], colors: [[f32; 3]; 2]) -> Arc<Picture> {
    let [w, h] = size;
    let mut bytes = vec![255_u8; w as usize * h as usize * 4];
    let line = w as usize * 4;
    let hands = std::thread::available_parallelism().map_or(4, usize::from);
    let part = (h as usize).div_ceil(hands);
    std::thread::scope(|scope| {
        for (n, rows) in bytes.chunks_mut(line * part).enumerate() {
            scope.spawn(move || {
                let mut seed = 77 + n as u32;
                for (y, row) in rows.chunks_mut(line).enumerate() {
                    let down = (n * part + y) as f32 / h as f32;
                    for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        let wave = ((x as f32 * 0.004).sin() + (down * 40.0).cos()) * 0.06;
                        let grain = (seed & 63) as f32 / 255.0 - 0.12;
                        for c in 0..3 {
                            let v = colors[0][c] * (1.0 - down) + colors[1][c] * down + wave + grain;
                            pixel[c] = (v.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    }
                }
            });
        }
    });
    Arc::new(Picture::from_planes(size, Layout::Rgba8, Coding::default(), vec![bytes]).unwrap())
}

struct Poster {
    store: Store,
    comp: CompId,
    k: f64,
    size: [u32; 2],
    fault: Vec<String>,
}

impl Poster {
    fn set(&mut self, owner: Thing, param: &str, value: Value) {
        let done = self
            .store
            .edit("test", Place::default(), |e| e.change_value(&Address::new(owner, param), Frame(0), &value, false));
        if let Err(e) = done {
            self.fault.push(format!("{param}: {e:?}"));
        }
    }

    fn add(&mut self, kind: LayerKind, at: [f64; 2]) -> Thing {
        let comp = self.comp;
        let layer: LayerId = self
            .store
            .edit("test", Place::default(), |e| {
                let track = e.add_track(comp, None)?;
                let span = Span { start: Frame(0), end: Frame(50) };
                e.add_layer(comp, track, span, kind, Name::Word("test".into()))
            })
            .unwrap();
        let place = [at[0] * f64::from(self.size[0]), at[1] * f64::from(self.size[1])];
        self.set(Thing::Layer(layer), "position", Value::Pair(place));
        Thing::Layer(layer)
    }

    fn photo(&mut self, size: [u32; 2], at: [f64; 2]) -> Thing {
        let facts = MediaFacts { kind: MediaKind::Image, size, fps: None, seconds: 0.0, has_sound: false };
        let media = self.store.edit("test", Place::default(), |e| Ok(e.add_media("a", "a.png", facts))).unwrap();
        self.add(LayerKind::Image { media }, at)
    }

    fn effect(&mut self, layer: Thing, kind: &str, values: &[(&str, f64)]) -> Thing {
        let item = self.store.edit("test", Place::default(), |e| e.add_item(layer, Family::Effect, kind)).unwrap();
        for (param, value) in values {
            self.set(Thing::Item(item), param, Value::Number(*value));
        }
        Thing::Item(item)
    }

    fn text(&mut self, words: &str, high: f64, at: [f64; 2]) -> Thing {
        let layer = self.add(LayerKind::Text, at);
        self.set(layer, "text", Value::StyledText(Arc::new(StyledText::plain(words))));
        self.set(layer, "font_size", Value::Number(high * self.k));
        layer
    }
}

struct Handles {
    sky_grade: Thing,
    mountain: Thing,
    glow: Thing,
    title: Thing,
}

/// The poster of the layer sketch: sky, sun, mountain with a mask, haze, three texts and a finish over all of it.
/// `more` = as many photos of the whole size on top, each with a Grade.
fn poster(size: [u32; 2], more: usize) -> (Poster, Handles) {
    let mut store = Store::default();
    let comp = store
        .edit("test", Place::default(), |e| Ok(e.add_comp(Name::Word("test".into()), size, Fps::FPS_25, Frame(50))))
        .unwrap();
    // Everything in it was thought out for 8268 pixels.
    let k = f64::from(size[0]) / 8268.0;
    let mut p = Poster { store, comp, k, size, fault: Vec::new() };
    let sky = p.photo(size, [0.5, 0.5]);
    let sky_grade = p.effect(sky, "grade", &[("exposure", 0.2), ("contrast", 20.0)]);
    for n in 0..more {
        let layer = p.photo(size, [0.5 + n as f64 * 0.05, 0.5]);
        p.effect(layer, "grade", &[("exposure", 0.1 * n as f64), ("contrast", 10.0)]);
        p.set(layer, "opacity", Value::Number(50.0));
        p.set(layer, "blend", Value::choice("overlay"));
    }
    let sun = p.add(LayerKind::Solid, [0.5, 0.42]);
    p.set(sun, "solid_size", Value::Pair([4100.0 * k; 2]));
    p.set(sun, "anchor", Value::Pair([2050.0 * k; 2]));
    p.set(sun, "solid_color", Value::Color([1.0, 0.6, 0.4, 1.0]));
    let round = p.effect(sun, "shape", &[]);
    p.set(round, "shape_type", Value::choice("ellipse"));
    p.set(round, "shape_size", Value::Pair([4000.0 * k; 2]));
    let glow = p.effect(sun, "glow", &[("radius", 500.0 * k)]);
    let mountain = p.photo(half_of(size), [0.5, 0.78]);
    p.effect(mountain, "grade", &[("exposure", -0.3), ("contrast", 40.0)]);
    p.effect(mountain, "sharpen", &[]);
    let mask = p.store.edit("test", Place::default(), |e| e.add_mask(comp, Name::Word("test".into()), None));
    let mask = Thing::Mask(mask.unwrap());
    let form = p.store.edit("test", Place::default(), |e| e.add_item(mask, Family::Shape, "outline")).unwrap();
    let form = Thing::Item(form);
    p.set(form, "form", Value::choice("ellipse"));
    p.set(form, "size", Value::Pair([9000.0 * k, 5200.0 * k]));
    p.set(form, "position", Value::Pair([4134.0 * k, 9600.0 * k]));
    let user = p.effect(mountain, "mask", &[("mask_feather", 200.0 * k)]);
    p.set(user, "mask", Value::Ref(Some(mask)));
    let haze = p.add(LayerKind::Solid, [0.5, 0.75]);
    p.set(haze, "solid_size", Value::Pair([f64::from(size[0]), 800.0 * k]));
    p.set(haze, "anchor", Value::Pair([f64::from(size[0]) / 2.0, 400.0 * k]));
    p.set(haze, "solid_color", Value::Color([1.0, 0.8, 0.7, 1.0]));
    p.set(haze, "opacity", Value::Number(55.0));
    p.set(haze, "blend", Value::choice("screen"));
    let blur = p.effect(haze, "gaussian_blur", &[("radius", 300.0 * k)]);
    p.set(blur, "clip", Value::Bool(false));
    let title = p.text("HØYFJELL", 1700.0, [0.06, 0.12]);
    p.effect(title, "glow", &[("radius", 200.0 * k)]);
    p.text("12.–14. mars 2027", 600.0, [0.06, 0.86]);
    p.text("Konsert, film og ski", 350.0, [0.06, 0.92]);
    let finish = p.add(LayerKind::Adjustment, [0.5, 0.5]);
    p.effect(finish, "vignette", &[]);
    p.effect(finish, "grain", &[("grain_size", 3.0)]);
    (p, Handles { sky_grade, mountain, glow, title })
}

fn half_of([w, h]: [u32; 2]) -> [u32; 2] {
    [w, h / 2]
}

/// What the card has in use, asked for all the time.
struct Meter {
    asks: Option<Child>,
    now: Arc<AtomicU64>,
    most: Arc<AtomicU64>,
}

impl Meter {
    fn start() -> Self {
        let (now, most) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let asks = Command::new("nvidia-smi")
            .args(["--query-gpu=memory.used", "--format=csv,noheader,nounits", "-lms", "50"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut asks = asks.ok();
        if let Some(lines) = asks.as_mut().and_then(|a| a.stdout.take()) {
            let (now, most) = (now.clone(), most.clone());
            std::thread::spawn(move || {
                for line in BufReader::new(lines).lines().map_while(Result::ok) {
                    let Ok(megabytes) = line.trim().parse() else { continue };
                    now.store(megabytes, Ordering::Relaxed);
                    most.fetch_max(megabytes, Ordering::Relaxed);
                }
            });
        }
        // Without such a card the pictures lie in the memory of the program itself.
        if asks.is_none() {
            let (now, most) = (now.clone(), most.clone());
            std::thread::spawn(move || {
                loop {
                    let all = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
                    let line = all.lines().find_map(|l| l.strip_prefix("VmRSS:"));
                    let Some(kilobytes) = line.and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok()) else {
                        break;
                    };
                    now.store(kilobytes / 1024, Ordering::Relaxed);
                    most.fetch_max(kilobytes / 1024, Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            });
        }
        Self { asks, now, most }
    }

    fn most(&self) -> u64 {
        self.most.swap(self.now.load(Ordering::Relaxed), Ordering::Relaxed)
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        if let Some(asks) = &mut self.asks {
            let _ = asks.kill();
        }
    }
}

struct Bench {
    engine: Engine,
    ready: Receiver<()>,
    sources: Sources,
}

impl Bench {
    /// Milliseconds until the card was done.
    fn show(&self, poster: &Poster, divide: u32) -> Result<f64, RenderError> {
        let shot = Shot { divide, still: true, ..Shot::new(poster.comp, 0.0) };
        self.engine.ask(Job { project: poster.store.project().clone(), shot, sources: self.sources.clone() });
        loop {
            self.ready.recv().unwrap();
            if let Some(done) = self.engine.finished() {
                return done.picture.map(|_| done.took.as_secs_f64() * 1000.0);
            }
        }
    }
}

/// `change` is done over and over, as when he drags. The one in the middle and the slowest.
fn drag(bench: &Bench, p: &mut Poster, divide: u32, change: &dyn Fn(&mut Poster, f64)) -> String {
    let begun = Instant::now();
    let mut all = Vec::new();
    for n in 1..=20 {
        change(p, f64::from(n));
        match bench.show(p, divide) {
            Ok(took) => all.push(took),
            Err(e) => return format!("FAILED: {e}"),
        }
        // One that takes seconds need not be seen twenty times.
        if begun.elapsed().as_secs() > 12 && n >= 3 {
            break;
        }
    }
    all.sort_by(f64::total_cmp);
    format!("{:.0} / {:.0}", all[all.len() / 2], all[all.len() - 1])
}

static REPORT: Mutex<String> = Mutex::new(String::new());

fn say(line: &str) {
    println!("{line}");
    let mut all = REPORT.lock().unwrap();
    let _ = writeln!(all, "{line}");
    let _ = std::fs::write("big-picture.txt", all.as_bytes());
}

fn test(gpu: &Gpu, meter: &Meter, sources: &Sources, (name, size, more): (&str, [u32; 2], usize)) {
    let (mut p, h) = poster(size, more);
    let layers = 8 + more;
    say(&format!("\n{name}: {} x {} pixels, {layers} layers, {} photos", size[0], size[1], 2 + more));
    for fault in p.fault.drain(..) {
        say(&format!("  wrong in the test: {fault}"));
    }
    let (ring, ready) = channel();
    let engine = Engine::start(gpu.clone(), move || _ = ring.send(())).unwrap();
    let bench = Bench { engine, ready, sources: sources.clone() };
    // So the shaders are made before anything is timed.
    let _ = bench.show(&p, 64);
    let before = meter.most();
    say(&format!("  the card has {before} MB in use before it begins"));
    say(
        "  zoom | first picture | move title | move photo | Grade on sky | radius of Glow | most memory (ms: middle / slowest)",
    );
    for divide in [8, 4, 2, 1] {
        let first = bench.show(&p, divide).map_or_else(|e| format!("FAILED: {e}"), |t| format!("{t:.0}"));
        let k = p.k;
        let title = drag(&bench, &mut p, divide, &|p, n| {
            p.set(h.title, "position", Value::Pair([(500.0 + n * 20.0) * k, 1400.0 * k]))
        });
        let moved = drag(&bench, &mut p, divide, &|p, n| {
            p.set(h.mountain, "position", Value::Pair([(4134.0 + n * 20.0) * k, 9200.0 * k]))
        });
        let graded = drag(&bench, &mut p, divide, &|p, n| {
            p.set(h.sky_grade, "exposure", Value::Number(n * 0.02 + f64::from(divide) * 0.001))
        });
        let glow = drag(&bench, &mut p, divide, &|p, n| {
            p.set(h.glow, "radius", Value::Number((400.0 + n * 10.0 + f64::from(divide)) * k))
        });
        let zoom = 100.0 / f64::from(divide);
        say(&format!("  {zoom} % | {first} | {title} | {moved} | {graded} | {glow} | {} MB", meter.most()));
    }
    drop(bench);
    let mut renderer = Renderer::new(gpu.clone());
    let started = Instant::now();
    let whole = renderer.deliver(
        p.store.project(),
        &Shot { still: true, ..Shot::new(p.comp, 0.0) },
        sources,
        (FilmColor::Rec709, false),
    );
    let took = started.elapsed().as_secs_f64();
    match whole {
        Ok(image) => say(&format!(
            "  every pixel fetched, ready to be saved: {took:.1} s, {} million pixels, {} MB",
            image.pixels.len() / 1_000_000,
            meter.most()
        )),
        Err(e) => say(&format!("  every pixel fetched: FAILED: {e}")),
    }
    let small = renderer.shown(p.store.project(), &Shot { divide: 8, ..Shot::new(p.comp, 0.0) }, sources);
    if more == 0
        && let Ok(small) = small.and_then(|t| renderer.read(&t))
    {
        let _ = std::fs::write("big-picture.bmp", bmp(small.size, &small.rgba));
    }
}

fn bmp([w, h]: [u32; 2], rgba: &[f32]) -> Vec<u8> {
    let mut out = b"BM".to_vec();
    for n in [54 + w * h * 4, 0, 54, 40, w, h.wrapping_neg(), 1 | 32 << 16, 0, w * h * 4, 2835, 2835, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    let byte = |v: f32| (v * 255.0).round() as u8;
    out.extend(rgba.as_chunks::<4>().0.iter().flat_map(|[r, g, b, _]| [byte(*b), byte(*g), byte(*r), 255]));
    out
}

fn main() {
    // `quick`: only the small one, to see that the test itself works.
    let is_quick = std::env::args().any(|a| a == "quick");
    let gpu = Gpu::without_window().unwrap();
    let limits = gpu.device.limits();
    say(&format!("card: {}", gpu.name));
    say(&format!(
        "longest side {}, largest buffer {} MB",
        limits.max_texture_dimension_2d,
        limits.max_buffer_size >> 20
    ));
    let meter = Meter::start();
    let (a4, a2, large) = ([2480, 3508], [4961, 7016], [8268, 11811]);
    let all = [("A4", a4, 0), ("A2", a2, 0), ("700 x 1000 mm", large, 0), ("700 x 1000 mm, more photos", large, 4)];
    // `only-2`: the second one alone.
    let only = std::env::args().find_map(|a| a.strip_prefix("only-")?.parse::<usize>().ok());
    let wanted = |n: usize| only.map_or(!is_quick || n == 1, |only| only == n);
    for (_, case) in all.into_iter().enumerate().filter(|(n, _)| wanted(n + 1)) {
        let (_, size, _) = case;
        let sky = photo(size, [[0.2, 0.1, 0.35], [0.8, 0.4, 0.5]]);
        let mountain = photo(half_of(size), [[0.3, 0.4, 0.5], [0.05, 0.08, 0.12]]);
        let media = Arc::new(Photos(vec![sky, mountain]));
        let sources = Sources { fonts: Arc::new(Fonts::new()), expressions: None, media };
        test(&gpu, &meter, &sources, case);
    }
    say("\ndone");
    if !is_quick && std::env::args().all(|a| a != "no-wait") {
        print!("Enter closes this window ");
        let _ = std::io::stdout().flush();
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}
