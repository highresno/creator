//! A film of a made room, filmed by a camera of which it is known where it was. Used by the tests of the window too.

use app_media::{FilmColor, FilmKind, FilmSpec, FilmWriter, RgbaImage, Squeeze};
use app_time::Fps;
use std::path::{Path, PathBuf};

pub const SIZE: [u32; 2] = [480, 270];
pub const FRAMES: i64 = 30;
/// In pixels of the film.
pub const REACH: f64 = 420.0;

/// Where the camera is and how it has turned: it goes to the right and up, and turns back and down.
pub struct Stand {
    pub at: [f64; 2],
    pub turn: (f64, f64),
    pub nod: (f64, f64),
}

pub fn camera(frame: i64) -> Stand {
    let n = frame as f64;
    Stand { at: [0.05 * n, -0.02 * n], turn: (-0.012 * n).sin_cos(), nod: (0.006 * n).sin_cos() }
}

impl Stand {
    /// From the camera's own directions to those of the room.
    fn out(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let ((nod, along), (sin, cos)) = (self.nod, self.turn);
        let (y, z) = (y * along + z * nod, z * along - y * nod);
        [x * cos + z * sin, y, z * cos - x * sin]
    }
}

fn thrown(x: i64, y: i64, z: i64) -> f64 {
    let mut n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ z.wrapping_mul(2_147_483_647)) as u64;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177_441);
    ((n ^ (n >> 16)) % 1000) as f64 / 1000.0
}

/// How light it is on a surface: squares of three sizes.
fn light([u, v]: [f64; 2], surface: i64) -> f64 {
    let one = |size: f64| thrown((u / size).floor() as i64, (v / size).floor() as i64, surface);
    0.15 + 0.7 * (one(0.9) + one(0.37) + one(0.16)) / 3.0
}

/// A floor, a wall 9 away, and a box that stands on the floor.
fn seen([from, up]: [f64; 2], [x, y, z]: [f64; 3]) -> f64 {
    let mut nearest = (f64::INFINITY, 0.0);
    let mut hit = |far: f64, on: [f64; 2], surface: i64| {
        if far > 0.1 && far < nearest.0 {
            nearest = (far, light(on, surface));
        }
    };
    let floor = (1.5 - up) / y;
    hit(floor, [from + x * floor, z * floor], 1);
    let wall = 9.0 / z;
    hit(wall, [from + x * wall, up + y * wall], 2);
    let face = 5.0 / z;
    if (from + x * face - 0.8).abs() < 1.0 && up + y * face > -0.6 {
        hit(face, [from + x * face, up + y * face], 3);
    }
    nearest.1
}

fn picture(frame: i64) -> RgbaImage {
    let camera = camera(frame);
    let mut image = RgbaImage::new(SIZE);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let at = [i as u32 % SIZE[0], i as u32 / SIZE[0]].map(f64::from);
        // Four looks in each pixel, so that edges are soft as in a film.
        let looks = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].map(|[dx, dy]| {
            let [x, y] = [at[0] + dx - 240.0, at[1] + dy - 135.0].map(|n| n / REACH);
            seen(camera.at, camera.out([x, y, 1.0]))
        });
        let light = (looks.iter().sum::<f64>() / 4.0 * 65_535.0) as u16;
        *pixel = [light, light, light, u16::MAX];
    }
    image
}

pub fn write(folder: &Path) -> PathBuf {
    let path = folder.join("film.mov");
    let (kind, color, squeeze) = (FilmKind::Prores422Hq, FilmColor::Rec709, Squeeze::default());
    let spec = FilmSpec { size: SIZE, fps: Fps::FPS_25, kind, alpha: false, color, sound: None, squeeze, deep: true };
    let mut film = FilmWriter::create(&path, &spec, true).unwrap();
    (0..FRAMES).for_each(|n| film.push(&picture(n)).unwrap());
    film.finish().unwrap();
    path
}
