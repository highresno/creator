//! What is written reads back the same, frame for frame and sample for sample.

use crate::common::middle_fault as fault;
use app_media::{
    Chroma, FilmColor, FilmKind, FilmSound, FilmSpec, FilmWriter, MediaError, PictureReader, RgbaImage, SoundReader,
    Squeeze, look_into, to_rgba,
};
use app_time::{Fps, Frame};

/// Broad stripes that move with the frame, a soft slope, and alpha that differs everywhere.
fn picture(size: [u32; 2], n: i64) -> RgbaImage {
    let mut image = RgbaImage::new(size);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let (x, y) = ((i % size[0] as usize) as u32, (i / size[0] as usize) as u32);
        let stripe = (x + n as u32 * 16) / 16 % 4;
        let slope = 6000 + (y * 40_000 / size[1]) as u16;
        let [r, g, b] =
            [[52_000, slope, 9000], [slope, 48_000, 14_000], [9000, slope, 50_000], [slope; 3]][stripe as usize];
        let alpha = ((x * 7 + y * 13 + n as u32 * 5) % 1024 * 65_535 / 1023) as u16;
        *pixel = [r, g, b, alpha];
    }
    image
}

fn spec(kind: FilmKind) -> FilmSpec {
    FilmSpec {
        size: [192, 108],
        fps: Fps::FPS_25,
        kind,
        alpha: kind.can_have_alpha(),
        color: FilmColor::Rec709,
        sound: Some(FilmSound { rate: 48_000, channels: 2 }),
        squeeze: Squeeze::default(),
        deep: true,
    }
}

/// Sound that a 24-bit file can hold exactly.
fn sound(moment: usize) -> [f32; 2] {
    let steps = (moment as i32 * 7919) % 8_000_000;
    [steps as f32 / 8_388_608.0, -steps as f32 / 8_388_608.0]
}

#[test]
fn a_film_reads_back_frame_for_frame() {
    const COUNT: i64 = 30;
    let dir = tempfile::tempdir().unwrap();
    for kind in FilmKind::prores() {
        let spec = spec(kind);
        let path = dir.path().join(format!("{}.mov", kind.code()));
        let mut film = FilmWriter::create(&path, &spec, true).unwrap();
        for n in 0..COUNT {
            film.push(&picture(spec.size, n)).unwrap();
            let from = n as usize * 1920;
            film.push_sound(&(from..from + 1920).flat_map(sound).collect::<Vec<_>>()).unwrap();
        }
        assert_eq!(film.finish().unwrap(), path);

        let details = look_into(&path).unwrap();
        let facts = details.picture.unwrap();
        assert_eq!((details.facts.size, details.facts.fps), (spec.size, Some(spec.fps)));
        assert_eq!((facts.format.as_str(), facts.frames, facts.alpha), ("prores", COUNT, spec.alpha), "{kind:?}");
        assert_eq!(facts.chroma, Some(if spec.alpha { Chroma::Full } else { Chroma::Half }));
        assert_eq!(details.color_profile, Some("rec709"));
        assert!((details.facts.seconds - 1.2).abs() < 1e-9);

        let mut reader = PictureReader::open_strict(&path, spec.fps, COUNT).unwrap();
        // Not in order: each frame is found by itself.
        for n in (0..COUNT).map(|i| i * 17 % COUNT) {
            let back = to_rgba(&reader.picture(Frame(n)).unwrap());
            let own = fault(&back, &picture(spec.size, n));
            let next = fault(&back, &picture(spec.size, n + 1));
            let most = if spec.alpha { 350.0 } else { 1500.0 };
            assert!(own < most, "{kind:?} frame {n}: off by {own}");
            assert!(next > own * 4.0, "{kind:?}: frame {n} is as much like the next: {own} and {next}");
            if spec.alpha {
                let original = picture(spec.size, n);
                let same = back.pixels.iter().zip(&original.pixels).all(|(b, o)| b[3].abs_diff(o[3]) <= 32);
                assert!(same, "{kind:?} frame {n}: alpha is stored without loss");
            }
        }

        let mut reader = SoundReader::open(&path).unwrap();
        assert_eq!((reader.facts().rate, reader.facts().moments), (48_000, COUNT * 1920));
        let mut back = vec![0.0; COUNT as usize * 1920 * 2];
        reader.read(0, &mut back).unwrap();
        let original: Vec<f32> = (0..COUNT as usize * 1920).flat_map(sound).collect();
        assert!(back == original, "{kind:?}: every sample is the same");
    }
}

#[test]
fn every_rate_and_odd_sizes_work() {
    let dir = tempfile::tempdir().unwrap();
    for (i, (num, den)) in
        [(24_000, 1001), (24, 1), (30_000, 1001), (50, 1), (60_000, 1001), (120, 1)].into_iter().enumerate()
    {
        for kind in [FilmKind::Prores422Hq, FilmKind::Prores4444] {
            let fps = Fps::new(num, den).unwrap();
            let size = [101 + i as u32 * 2, 57 + i as u32];
            let path = dir.path().join(format!("{i}_{}.mov", kind.code()));
            let spec = FilmSpec { size, fps, sound: None, ..spec(kind) };
            let mut film = FilmWriter::create(&path, &spec, true).unwrap();
            (0..9).for_each(|n| film.push(&picture(size, n)).unwrap());
            film.finish().unwrap();
            let details = look_into(&path).unwrap();
            assert_eq!((details.facts.fps, details.facts.size), (Some(fps), size));
            assert_eq!(details.picture.unwrap().frames, 9);
            let mut reader = PictureReader::open(&path, fps).unwrap();
            for n in (0..9).rev() {
                let back = to_rgba(&reader.picture(Frame(n)).unwrap());
                let [own, next] = [n, n + 1].map(|n| fault(&back, &picture(size, n)));
                assert!(own * 3.0 < next, "{num}/{den} {kind:?} frame {n}: {own} and {next}");
            }
        }
    }
}

#[test]
fn the_colours_a_film_is_made_for_are_written_in_it() {
    let dir = tempfile::tempdir().unwrap();
    for code in ["rec709", "display_p3", "rec2020", "rec2100_pq", "rec2100_hlg"] {
        let path = dir.path().join(format!("{code}.mov"));
        let color = FilmColor::from_profile(code).unwrap();
        let spec = FilmSpec { color, sound: None, ..spec(FilmKind::Prores4444) };
        let mut film = FilmWriter::create(&path, &spec, true).unwrap();
        film.push(&picture(spec.size, 3)).unwrap();
        film.finish().unwrap();
        assert_eq!(look_into(&path).unwrap().color_profile, Some(code));
        let back = PictureReader::open(&path, spec.fps).unwrap().picture(Frame(0)).unwrap();
        assert_eq!(back.coding().matrix, color.matrix(), "{code}");
        assert!(fault(&to_rgba(&back), &picture(spec.size, 3)) < 400.0, "{code}");
    }
    assert_eq!(FilmColor::from_profile("slog3_sgamut3cine"), None);
}

#[test]
fn a_film_says_its_timecode_and_that_its_pictures_and_pixels_are_whole() {
    let dir = tempfile::tempdir().unwrap();
    for (num, den) in [(24_000, 1001), (25, 1), (30_000, 1001), (120, 1)] {
        let path = dir.path().join(format!("{num}.mov"));
        let spec = FilmSpec { fps: Fps::new(num, den).unwrap(), ..spec(FilmKind::Prores422) };
        let mut film = FilmWriter::create(&path, &spec, true).unwrap();
        film.push(&picture(spec.size, 3)).unwrap();
        film.finish().unwrap();
        let file = std::fs::read(&path).unwrap();
        let place = |word: &[u8]| file.windows(4).rposition(|w| w == word);
        for word in [b"tmcd", b"fiel", b"pasp"] {
            assert!(place(word).is_some(), "{num}/{den}: no {}", String::from_utf8_lossy(word));
        }
        assert_eq!(file[place(b"fiel").unwrap() + 4], 1, "one picture at a time");
        let details = look_into(&path).unwrap();
        assert_eq!((details.facts.fps, details.picture.map(|p| p.frames)), (Some(spec.fps), Some(1)));
    }
}

#[test]
fn a_film_that_is_not_finished_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("film.mov");
    std::fs::write(&path, "the old film").unwrap();
    let mut film = FilmWriter::create(&path, &spec(FilmKind::Prores422), true).unwrap();
    film.push(&picture([192, 108], 0)).unwrap();
    drop(film);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "the old film");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn what_can_not_be_done_is_refused_before_it_begins() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("film.mov");
    let good = spec(FilmKind::Prores422);
    let bad = [
        FilmSpec { alpha: true, ..good.clone() },
        FilmSpec { size: [0, 108], ..good.clone() },
        FilmSpec { size: [193, 108], kind: FilmKind::H264, ..good.clone() },
        FilmSpec { size: [192, 40_000], ..good.clone() },
        FilmSpec { sound: Some(FilmSound { rate: 48_000, channels: 0 }), ..good.clone() },
    ];
    for spec in bad {
        assert!(matches!(FilmWriter::create(&path, &spec, true), Err(MediaError::Impossible(_))), "{spec:?}");
    }
    let mut film = FilmWriter::create(&path, &good, true).unwrap();
    assert!(matches!(film.push(&picture([100, 100], 0)), Err(MediaError::Impossible(_))));
    let nowhere = dir.path().join("no such folder/film.mov");
    assert!(matches!(FilmWriter::create(&nowhere, &good, true), Err(MediaError::Missing(_))));
}

#[test]
fn sound_that_is_too_loud_is_cut_off_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("loud.mov");
    let mut film = FilmWriter::create(&path, &spec(FilmKind::Prores422), true).unwrap();
    film.push(&picture([192, 108], 0)).unwrap();
    film.push_sound(&[1.5, -1.5, 1.0, -1.0, f32::NAN, 0.25]).unwrap();
    film.finish().unwrap();
    let mut back = [9.0; 6];
    SoundReader::open(&path).unwrap().read(0, &mut back).unwrap();
    let top = 8_388_607.0 / 8_388_608.0;
    assert_eq!(back, [top, -1.0, top, -1.0, 0.0, 0.25]);
}

/// The encoder here is another one than on his PC, but the file, the order of the pictures and the sound are the same.
#[test]
fn a_small_film_reads_back_frame_for_frame_and_is_checked() {
    const COUNT: i64 = 60;
    app_media::make_small_films_without_a_card();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("small.mp4");
    let spec = FilmSpec { alpha: false, squeeze: Squeeze::Quality(80), ..spec(FilmKind::H264) };
    let tone = |moment: usize| ((moment as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin()) * 0.5;
    let mut film = FilmWriter::create(&path, &spec, true).unwrap();
    for n in 0..COUNT {
        film.push(&picture(spec.size, n)).unwrap();
        // Not in whole pieces of what the encoder takes.
        let from = n as usize * 1920;
        film.push_sound(&(from..from + 1920).flat_map(|m| [tone(m), 0.0]).collect::<Vec<_>>()).unwrap();
    }
    let mut seen = Vec::new();
    let done = film.finish_checked(&mut |n| {
        seen.push(n);
        Ok(())
    });
    assert_eq!((done.unwrap(), seen), (path.clone(), (0..COUNT).collect()));
    let details = look_into(&path).unwrap();
    assert_eq!((details.facts.size, details.facts.fps), (spec.size, Some(spec.fps)));
    assert_eq!((details.picture.unwrap().frames, details.color_profile), (COUNT, Some("rec709")));
    let mut reader = PictureReader::open_strict(&path, spec.fps, COUNT).unwrap();
    for n in (0..COUNT).map(|i| i * 17 % COUNT) {
        let back = to_rgba(&reader.picture(Frame(n)).unwrap());
        let [own, next] = [n, n + 1].map(|n| fault(&back, &picture(spec.size, n)));
        assert!(next > own * 3.0, "frame {n} is as much like the next: {own} and {next}");
    }
    let mut sound = SoundReader::open(&path).unwrap();
    let mut back = vec![0.0; 48_000 * 2];
    sound.read(4800, &mut back).unwrap();
    let off = back.chunks(2).enumerate().map(|(i, s)| (s[0] - tone(4800 + i)).abs().max(s[1].abs()));
    assert!(off.fold(0.0, f32::max) < 0.05, "the sound stands where it stood");
}

#[test]
fn a_check_that_is_stopped_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("film.mov");
    let mut film = FilmWriter::create(&path, &spec(FilmKind::Prores422), true).unwrap();
    (0..4).for_each(|n| film.push(&picture([192, 108], n)).unwrap());
    let stop = film.finish_checked(&mut |n| if n < 2 { Ok(()) } else { Err(MediaError::Canceled) });
    assert_eq!(stop, Err(MediaError::Canceled));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
