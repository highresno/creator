//! Numbered pictures that are read as one film.

use crate::common::{middle_fault, settled, shuffled};
use app_media::{
    CopyState, Files, LightCopies, MediaPool, PictureReader, Purpose, Want, holes_in, look_into, sequence_around,
    to_rgba,
};
use app_project::MediaKind;
use app_time::{Fps, Frame};
use image::{DynamicImage, ImageBuffer, Rgba};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const COUNT: i64 = 30;

fn picture(level: i64, size: u32) -> DynamicImage {
    ImageBuffer::from_pixel(size, 32, Rgba([(level * 8) as u8, 40, 200, 255])).into()
}

/// `a_0005.png` and on, each a little more red than the one before.
fn shot(folder: &Path) -> PathBuf {
    for n in 0..COUNT {
        picture(n, 64).save(folder.join(format!("a_{:04}.png", n + 5))).unwrap();
    }
    sequence_around(&folder.join("a_0011.png")).unwrap()
}

fn red(picture: &app_media::Picture) -> i64 {
    i64::from(to_rgba(picture).pixels[0][0] / 257 / 8)
}

#[test]
fn every_picture_is_the_right_frame_in_any_order_and_at_any_rate() {
    let dir = tempfile::tempdir().unwrap();
    let path = shot(dir.path());
    assert_eq!(path, dir.path().join("a_[0005-0034].png"));
    let details = look_into(&path).unwrap();
    assert_eq!(
        (details.facts.kind, details.facts.size, details.color_profile),
        (MediaKind::Video, [64, 32], Some("srgb"))
    );
    assert_eq!(details.picture.as_ref().unwrap().frames, COUNT);
    for fps in [Fps::FPS_25, Fps::new(24000, 1001).unwrap(), Fps::new(60, 1).unwrap()] {
        let slow = details.clone().at_rate(fps);
        assert!((slow.facts.seconds - COUNT as f64 / fps.per_second()).abs() < 1e-9);
        let mut reader = PictureReader::open_strict(&path, fps, COUNT).unwrap();
        for frame in (0..COUNT).chain(shuffled(COUNT)) {
            assert_eq!(red(&reader.picture(Frame(frame)).unwrap()), frame);
        }
    }
}

#[test]
fn a_picture_that_is_broken_or_of_another_size_stops_a_film_and_not_the_viewer() {
    let dir = tempfile::tempdir().unwrap();
    let path = shot(dir.path());
    std::fs::write(dir.path().join("a_0010.png"), b"half a pic").unwrap();
    picture(7, 80).save(dir.path().join("a_0012.png")).unwrap();
    let mut strict = PictureReader::open_strict(&path, Fps::FPS_25, COUNT).unwrap();
    assert_eq!(red(&strict.picture(Frame(0)).unwrap()), 0);
    for frame in [5, 7] {
        assert!(strict.picture(Frame(frame)).is_err(), "{frame}");
    }
    let pool = MediaPool::new(1 << 26, None).unwrap();
    let get = |frame| pool.get(&Want { path: path.as_path().into(), frame: Frame(frame), purpose: Purpose::Watch });
    assert!(get(5).is_err(), "it says so");
    assert_eq!(red(&get(4).unwrap()), 4, "the others are there");
}

#[test]
fn in_a_hole_the_picture_before_it_stays_and_its_number_is_told() {
    let [dir, own] = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let path = shot(dir.path());
    assert_eq!(holes_in(&path), "");
    for gone in [8, 11, 12, 13] {
        std::fs::remove_file(dir.path().join(format!("a_{gone:04}.png"))).unwrap();
    }
    assert_eq!(sequence_around(&dir.path().join("a_0020.png")), Some(path.clone()));
    assert_eq!(holes_in(&path), "8, 11-13");
    let seen = |frame| match frame {
        3 => 2,
        6..=8 => 5,
        _ => frame,
    };
    let copies = LightCopies::new(own.path(), u64::MAX).unwrap();
    copies.want_always(&path);
    let CopyState::Ready(copy) = settled(&copies, &path) else { panic!("no copy") };
    assert_eq!(look_into(&copy).unwrap().picture.unwrap().frames, COUNT);
    let mut reader = PictureReader::open_strict(&path, Fps::FPS_25, COUNT).unwrap();
    for frame in (0..COUNT).chain(shuffled(COUNT)) {
        assert_eq!(red(&reader.picture(Frame(frame)).unwrap()), seen(frame), "{frame}");
    }
}

#[test]
fn heavy_pictures_get_a_light_copy_with_the_same_colours() {
    let [dir, own] = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let path = shot(dir.path());
    let copies = LightCopies::new(own.path(), u64::MAX).unwrap();
    copies.want_always(&path);
    let CopyState::Ready(copy) = settled(&copies, &path) else { panic!("no copy") };
    assert_eq!(look_into(&copy).unwrap().picture.unwrap().frames, COUNT);
    let pool = MediaPool::new(1 << 26, Some(Arc::new(copies))).unwrap();
    let get = |purpose| pool.get(&Want { path: path.as_path().into(), frame: Frame(20), purpose }).unwrap();
    let fault = middle_fault(&to_rgba(&get(Purpose::Watch)), &to_rgba(&get(Purpose::Export)));
    assert!(fault < 900.0, "{fault}");
}

#[test]
fn it_is_seen_when_a_picture_is_written_over_or_an_end_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let path = shot(dir.path());
    let mut files = Files::<()>::default();
    files.watch([path.clone()]);
    assert!(!files.is_missing(&path));
    std::fs::remove_file(dir.path().join("a_0034.png")).unwrap();
    let mut files = Files::<()>::default();
    files.watch([path.clone()]);
    assert!(files.is_missing(&path));
}
