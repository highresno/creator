//! The small films in `files/` have a number in each picture (`files/make.sh`).

use app_media::{Picture, PictureReader, look_into};
use app_time::Frame;
use std::path::PathBuf;

pub fn film(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

pub fn reader(name: &str) -> PictureReader {
    let path = film(name);
    PictureReader::open(&path, look_into(&path).unwrap().facts.fps.unwrap()).unwrap()
}

/// Sound in the films: a tick at each whole second. Left goes up and right goes down.
pub fn first_tick(sound: &[f32], width: usize) -> usize {
    sound.chunks(width).position(|m| m[0] > 0.5).unwrap()
}

/// The number that is drawn in the picture: 8 blocks along the top, white for a 1.
pub fn number(picture: &Picture) -> i64 {
    let plane = picture.plane(0).unwrap();
    let each = picture.bytes_each();
    let block = plane.size[0] as usize / 8;
    let height = plane.size[1] as usize * 32 / 112;
    let light = |bit: usize| {
        let mut sum = 0.0;
        for y in height / 4..height * 3 / 4 {
            let row = plane.row(y, each);
            for x in bit * block + block / 4..(bit + 1) * block - block / 4 {
                sum += match each {
                    1 => f64::from(row[x]) / 255.0,
                    _ => f64::from(u16::from_le_bytes([row[x * 2], row[x * 2 + 1]])),
                };
            }
        }
        sum
    };
    let lights: Vec<f64> = (0..8).map(light).collect();
    // Picture 255 and 0 do not come in the films, so there is always both light and dark, or all dark for 0.
    let top = if each == 1 { 0.5 } else { 512.0 };
    let samples = ((height * 3 / 4 - height / 4) * (block - block / 4 * 2)) as f64;
    lights.iter().enumerate().map(|(bit, l)| if l / samples > top { 1 << bit } else { 0 }).sum()
}

/// The picture that is on screen at a frame.
fn expected(name: &str, frame: i64) -> i64 {
    match (name, frame) {
        // The phone did not take these: the one before stays on.
        ("uneven.mp4", 10..=19) => 9,
        ("uneven.mp4", 33) => 32,
        _ => frame,
    }
}

/// Asks for these frames, in this order.
pub fn check(name: &str, reader: &mut PictureReader, order: impl IntoIterator<Item = i64>) {
    let mut before = None;
    for frame in order {
        let got = number(&reader.picture(Frame(frame)).unwrap());
        assert_eq!(got, expected(name, frame), "{name}: frame {frame} after {before:?}");
        before = Some(frame);
    }
}

/// Always the same "random" order, so a fault comes back.
pub fn shuffled(count: i64) -> Vec<i64> {
    let mut all: Vec<i64> = (0..count).collect();
    let mut seed = 7_u64;
    for i in (1..all.len()).rev() {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        all.swap(i, (seed >> 33) as usize % (i + 1));
    }
    all
}
