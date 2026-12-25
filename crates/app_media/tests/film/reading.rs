//! Every kind of file, every frame, in every order.

use crate::common::{check, film, first_tick, number, reader, shuffled};
use app_media::{Channel, Chroma, MediaError, PictureReader, SoundReader, look_into, to_rgba};
use app_project::MediaKind;
use app_time::{Fps, Frame};
use std::path::Path;

/// Film and number of frames.
const FILMS: [(&str, i64); 7] = [
    ("h264_groups.mov", 80),
    ("hevc_groups.mp4", 80),
    ("h264_intra.mxf", 80),
    ("late_pictures.ts", 80),
    ("milliseconds.mkv", 80),
    ("film_rate.mp4", 60),
    ("uneven.mp4", 60),
];

#[test]
fn every_frame_is_the_right_one_forwards() {
    for (name, count) in FILMS {
        check(name, &mut reader(name), 0..count);
    }
}

#[test]
fn a_jump_inside_a_group_goes_on_from_where_it_stands() {
    let mut reader = reader("h264_groups.mov");
    reader.picture(Frame(30)).unwrap();
    let mut on_the_way = Vec::new();
    let picture = reader.picture_with(Frame(45), |at, _| on_the_way.push(at.0)).unwrap();
    assert_eq!((number(&picture), on_the_way), (45, (31..=45).collect()));
}

#[test]
fn every_frame_is_the_right_one_backwards() {
    for (name, count) in FILMS {
        check(name, &mut reader(name), (0..count).rev());
    }
}

#[test]
fn every_frame_is_the_right_one_after_a_jump() {
    for (name, count) in FILMS {
        check(name, &mut reader(name), shuffled(count));
    }
}

#[test]
fn a_reader_that_never_read_before_finds_any_frame() {
    for (name, count) in FILMS {
        for frame in [1, 22, 23, 24, 25, 47, 48, count - 1] {
            check(name, &mut reader(name), [frame]);
        }
    }
}

#[test]
fn outside_the_film_the_nearest_picture_stays() {
    for (name, count) in FILMS {
        let mut reader = reader(name);
        assert_eq!(number(&reader.picture(Frame(count + 500)).unwrap()), count - 1, "{name}");
        assert_eq!(number(&reader.picture(Frame(-5)).unwrap()), 0, "{name}");
    }
}

#[test]
fn facts_are_what_the_file_is() {
    let facts = |name: &str| look_into(&film(name)).unwrap();
    for (name, count) in FILMS {
        let d = facts(name);
        assert_eq!(d.facts.kind, MediaKind::Video, "{name}");
        assert_eq!(d.facts.size, [192, 112], "{name}");
        assert_eq!(d.picture.unwrap().frames, count, "{name}");
    }
    let film = facts("film_rate.mp4");
    assert_eq!(film.facts.fps, Fps::new(24000, 1001).ok());
    assert!((film.facts.seconds - 2.5025).abs() < 1e-9);
    assert!(!film.facts.has_sound);
    assert_eq!(film.color_profile, Some("rec709"));

    let sony = facts("h264_intra.mxf").picture.unwrap();
    assert_eq!((sony.format.as_str(), sony.bits, sony.chroma, sony.intra), ("h264", 10, Some(Chroma::Half), true));
    let long = facts("hevc_groups.mp4").picture.unwrap();
    assert_eq!((long.format.as_str(), long.bits, long.chroma, long.intra), ("hevc", 10, Some(Chroma::Half), false));
}

#[test]
fn a_phone_held_upright_stands_upright() {
    let details = look_into(&film("upright_phone.mp4")).unwrap();
    assert_eq!(details.facts.size, [112, 192]);
    assert_eq!(details.picture.unwrap().stored_size, [192, 112]);
    let picture = reader("upright_phone.mp4").picture(Frame(5)).unwrap();
    assert_eq!(picture.size(), [112, 192]);
    // The number stood along the top; turned a quarter against the clock it stands along the left, from below.
    let plane = picture.plane(0).unwrap();
    let bits = (0..8).filter(|bit| plane.row(191 - (bit * 24 + 12), 1)[16] > 128);
    assert_eq!(bits.map(|bit| 1 << bit).sum::<usize>(), 5);
}

#[test]
fn a_film_that_is_open_can_be_renamed_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let [path, other] = ["a.mov", "b.mov"].map(|n| dir.path().join(n));
    std::fs::copy(film("h264_groups.mov"), &path).unwrap();
    let mut reader = PictureReader::open(&path, Fps::FPS_25).unwrap();
    let _sound = SoundReader::open(&path).unwrap();
    assert_eq!(number(&reader.picture(Frame(3)).unwrap()), 3);
    std::fs::rename(&path, &other).unwrap();
    assert_eq!(number(&reader.picture(Frame(60)).unwrap()), 60);
    std::fs::remove_file(&other).unwrap();
}

#[test]
fn sound_facts() {
    let facts = |name: &str| look_into(&film(name)).unwrap().sound.unwrap();
    for name in ["h264_groups.mov", "h264_intra.mxf", "hevc_groups.mp4", "milliseconds.mkv"] {
        let sound = facts(name);
        assert_eq!((sound.rate, sound.channels), (48_000, vec![Channel::Left, Channel::Right]), "{name}");
        assert!((sound.moments - 153_600).abs() <= 1, "{name}: {}", sound.moments);
    }
}

#[test]
fn sound_that_goes_on_after_the_pictures_does_not_make_the_film_longer() {
    let details = look_into(&film("long_sound.mkv")).unwrap();
    assert_eq!(details.picture.unwrap().frames, 10);
    assert!((details.sound.unwrap().moments - 153_600).abs() < 1000);
}

/// An MP3 without its length: the first second takes many times more room than the rest.
#[test]
fn a_length_that_is_only_a_guess_is_counted() {
    let path = film("no_length.mp3");
    let facts = look_into(&path).unwrap().sound.unwrap();
    assert!((facts.moments - 8 * 44_100).abs() < 4000, "{} is not 8 s", facts.moments);
    let mut whole = vec![0.0; 8 * 44_100];
    SoundReader::open(&path).unwrap().read(0, &mut whole).unwrap();
    let at = 7 * 44_100 - 2000;
    let mut late = vec![0.0; 4000];
    SoundReader::open(&path).unwrap().read(at, &mut late).unwrap();
    assert!((first_tick(&late, 1) as i64 - 2000).abs() < 1200, "the tick of the last second is there");
    let off = whole[at as usize..].iter().zip(&late).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(off < 1e-3, "and it is the same after a jump: {off}");
}

#[test]
fn a_film_of_png_keeps_its_alpha_and_one_that_loses_it_says_so() {
    let png = look_into(&film("png_in.mov")).unwrap().picture.unwrap();
    assert!((png.format.as_str(), png.alpha, png.lost_alpha, png.frames) == ("png", true, false, 10), "{png:?}");
    let [r, g, _, a] = to_rgba(&reader("png_in.mov").picture(Frame(5)).unwrap()).pixels[0];
    assert!(r > 60_000 && g < 4000 && a.abs_diff(32_768) < 600, "{r} {g} {a}");
    let webm = look_into(&film("clear.webm")).unwrap().picture.unwrap();
    assert!(!webm.alpha && webm.lost_alpha);
    assert!(!look_into(&film("h264_groups.mov")).unwrap().picture.unwrap().lost_alpha);
}

#[test]
fn sound_stands_where_the_pictures_are() {
    // The tick at second 1 is at moment 48000, whatever the file has put in front of the sound. In the last film the
    // pictures begin 0.48 s after the sound.
    for (name, at) in [
        ("h264_groups.mov", 48_000),
        ("h264_intra.mxf", 48_000),
        ("milliseconds.mkv", 48_000),
        ("hevc_groups.mp4", 48_000),
        ("late_pictures.ts", 48_000 - 23_040),
    ] {
        let mut reader = SoundReader::open(&film(name)).unwrap();
        let mut sound = vec![0.0; 40_000 * 2];
        reader.read(at - 10_000, &mut sound).unwrap();
        let tick = at - 10_000 + first_tick(&sound, 2) as i64;
        assert!((tick - at).abs() <= 30, "{name}: the tick is at {tick}, not {at}");
        assert!(sound[first_tick(&sound, 2) * 2 + 21] < -0.5, "{name}: right goes down");
    }
}

#[test]
fn sound_is_the_same_wherever_reading_begins() {
    for name in ["h264_groups.mov", "h264_intra.mxf", "milliseconds.mkv", "hevc_groups.mp4", "late_pictures.ts"] {
        let path = film(name);
        let mut whole = vec![0.0; 150_000 * 2];
        SoundReader::open(&path).unwrap().read(0, &mut whole).unwrap();
        let mut jumping = SoundReader::open(&path).unwrap();
        for i in shuffled(149) {
            let from = i * 1000 + 37;
            let mut part = vec![0.0; 1000 * 2];
            jumping.read(from, &mut part).unwrap();
            let same = &whole[from as usize * 2..][..2000.min(whole.len() - from as usize * 2)];
            let off = part.iter().zip(same).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(off < 1e-4, "{name}: from {from} it is off by {off}");
        }
    }
}

#[test]
fn outside_the_sound_it_is_quiet() {
    let mut reader = SoundReader::open(&film("h264_groups.mov")).unwrap();
    let mut part = vec![1.0; 2000];
    reader.read(-500, &mut part).unwrap();
    assert!(part[..1000].iter().all(|v| *v == 0.0) && part[1000] > 0.5, "{:?}", &part[990..1010]);
    for from in [153_600, 10_000_000, -5000] {
        part.fill(1.0);
        reader.read(from, &mut part).unwrap();
        assert!(part.iter().all(|v| *v == 0.0), "from {from}");
    }
}

#[test]
fn files_that_are_no_films_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let look = |path: &Path| look_into(path).unwrap_err();
    assert!(matches!(look(&dir.path().join("gone.mov")), MediaError::Missing(_)));
    let text = dir.path().join("text.mov");
    std::fs::write(&text, "this is not a film").unwrap();
    assert!(matches!(look(&text), MediaError::Damaged(_)), "it should have been a film");
    let note = dir.path().join("note.txt");
    std::fs::write(&note, "this is not a film").unwrap();
    assert!(matches!(look(&note), MediaError::Unknown(_)));
    let empty = dir.path().join("empty.mp4");
    std::fs::write(&empty, "").unwrap();
    assert!(matches!(look(&empty), MediaError::Empty(_)));
    assert!(matches!(SoundReader::open(&film("film_rate.mp4")), Err(MediaError::Impossible(_))));
}

#[test]
fn a_broken_film_is_shown_as_far_as_it_goes_and_never_crashes() {
    let whole = std::fs::read(film("h264_groups.mov")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for (i, step) in [3001, 997, 211].into_iter().enumerate() {
        let mut bytes = whole.clone();
        // The table at the end stays whole, the pictures get holes.
        let end = bytes.len() * 9 / 10;
        (2000..end).step_by(step).for_each(|at| bytes[at] ^= 0x5a);
        let path = dir.path().join(format!("holes_{i}.mov"));
        std::fs::write(&path, bytes).unwrap();
        let Ok(mut reader) = PictureReader::open(&path, Fps::FPS_25) else { continue };
        for frame in [0, 40, 79, 10] {
            let _ = reader.picture(Frame(frame));
        }
        if let Ok(mut sound) = SoundReader::open(&path) {
            let _ = sound.read(1000, &mut [0.0; 4000]);
        }
    }
}
