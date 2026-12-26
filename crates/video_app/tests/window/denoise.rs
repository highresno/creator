//! Taking the noise out of a film in the window: from the search to the picture, and the clean copies on the disk.

use crate::bench::Bench;
use app_commands::App;
use app_denoise::CleanSetup;
use app_media::{FilmColor, FilmKind, FilmSpec, FilmWriter, RgbaImage, Squeeze};
use app_project::Thing;
use app_time::{Fps, Frame};
use egui::{Key, Modifiers};
use std::path::Path;

const SIZE: [u32; 2] = [640, 360];

/// Soft hills of colour with much noise over them, 640 by 360.
pub fn film(path: &Path) {
    let (kind, color) = (FilmKind::Prores422Hq, FilmColor::Rec709);
    let spec = FilmSpec {
        size: SIZE,
        fps: Fps::FPS_25,
        kind,
        alpha: false,
        color,
        sound: None,
        squeeze: Squeeze::default(),
        deep: true,
    };
    let mut film = FilmWriter::create(path, &spec, true).unwrap();
    let mut dice = 1_u64;
    let mut noise = || {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (dice >> 48) as f64 / 65_536.0 - 0.5
    };
    for n in 0..20 {
        let mut image = RgbaImage::new(SIZE);
        for (i, pixel) in image.pixels.iter_mut().enumerate() {
            let (x, y) = (f64::from(i as u32 % SIZE[0] + 2 * n), f64::from(i as u32 / SIZE[0]));
            let hill = 0.45 + 0.2 * (x / 60.0).sin() * (y / 45.0).cos();
            let there = [hill + 0.1, hill, hill - 0.1 * (x / 90.0).cos()];
            let [r, g, b] = there.map(|v| ((v + 0.14 * (noise() + noise())).clamp(0.0, 1.0) * 65_535.0) as u16);
            *pixel = [r, g, b, u16::MAX];
        }
        film.push(&image).unwrap();
    }
    film.finish().unwrap();
}

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

/// How much a pixel differs from the one beside it, in the middle of the picture.
fn rough(seen: &crate::bench::Seen) -> f64 {
    let places = (250..350).flat_map(|y| (450..650).map(move |x| (x, y)));
    let far = places.map(|(x, y)| f64::from(seen.at(x, y)[1].abs_diff(seen.at(x + 2, y)[1])));
    far.sum::<f64>() / 20_000.0
}

#[test]
fn he_finds_it_in_the_search_and_the_noise_goes() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("noise.mov");
    film(&path);
    let mut bench = Bench::open();
    let clean = folder.path().join("clean");
    bench.window().link_clean(CleanSetup { folder: clean.clone(), most_bytes: 1 << 30 });
    bench.window().dropped(vec![path]);
    bench.until("the film is in", |bench| app(bench).store.project().media().count() == 1);
    let media = app(&mut bench).store.project().media().next().unwrap().id;
    app(&mut bench).session.media.pick([Thing::Media(media)]);
    bench.window().desk.run("media.new_comp");
    bench.window().desk.run("layer.select_all");
    app(&mut bench).go_to(Frame(8));
    bench.settle();
    let before = bench.picture("denoise_before");

    bench.window().desk.run("app.search");
    bench.settle();
    bench.write(app_labels::text("effect.denoise"));
    bench.settle();
    bench.picture("denoise_search");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    let after = bench.picture("denoise_after");
    let (noisy, left) = (rough(&before), rough(&after));
    assert!(left < noisy / 3.0, "{left} of {noisy} is left");

    let has_copy = |_: &mut Bench| {
        let shelves = std::fs::read_dir(&clean).into_iter().flatten().flatten();
        shelves
            .flat_map(|s| std::fs::read_dir(s.path()).into_iter().flatten().flatten())
            .any(|f| f.path().extension().is_some_and(|e| e == "mov"))
    };
    bench.until("it is made for playing", has_copy);
    let still = bench.picture("denoise_with_a_copy");
    assert_eq!(still.at(600, 300), after.at(600, 300), "when he stands still he sees the film itself");
}
