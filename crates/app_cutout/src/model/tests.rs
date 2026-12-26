//! With the real models, so only where they are: `CUTOUT_TEST` is a folder with `runtime`, `models`, a film `film.mp4`,
//! and what the original gave for it. How it is made: `docs/decisions/0023-cutouts.md`.
//! `CUTOUT_TEST=... cargo test --release -p app_cutout -- --nocapture`

use super::follow::{COARSE, Follower, Trail};
use super::hair::Hair;
use super::net::Runtime;
use crate::film::Film;
use crate::order::tests::{order, stroke};
use crate::order::{Edge, Order, Way};
use crate::pixels::Plane;
use std::path::{Path, PathBuf};

fn folder() -> Option<PathBuf> {
    std::env::var_os("CUTOUT_TEST").map(PathBuf::from)
}

fn film(folder: &Path) -> (Order, Film) {
    let order = order(&folder.join("film.mp4"), vec![stroke(0, false, &[[210.0, 350.0]])], Edge::Hair);
    let film = Film::open(&order, 960).unwrap();
    (order, film)
}

/// The numbers in a file of numpy.
fn numbers(folder: &Path, name: &str) -> Vec<f32> {
    let bytes = std::fs::read(folder.join(name)).unwrap();
    let head = 10 + usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    bytes[head..].as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// How much of what one of them has the other has too.
fn same(a: impl Iterator<Item = bool>, b: impl Iterator<Item = bool>) -> f32 {
    let (both, any) = a.zip(b).fold((0, 0), |(both, any), (a, b)| (both + u32::from(a && b), any + u32::from(a || b)));
    both as f32 / any.max(1) as f32
}

#[test]
fn it_follows_as_the_original_does() {
    let Some(folder) = folder() else { return };
    let runtime = Runtime::open(&folder.join("runtime")).unwrap();
    let mut follower = Follower::load(&runtime, &folder.join("models")).unwrap();
    let (_, mut film) = film(&folder);
    let mut trail = Trail::default();
    let points = [([210.0 / 960.0, 350.0 / 540.0], true), ([250.0 / 960.0, 220.0 / 540.0], true)];
    for (step, original) in numbers(&folder, "follow.npy").as_chunks::<{ COARSE * COARSE }>().0.iter().enumerate() {
        let photo = film.photo(step as i64, Way::Forward).unwrap();
        let paint = (points.as_slice(), &(|_: &mut Plane| {}) as &dyn Fn(&mut Plane));
        let found = follower.follow(&mut trail, step, &photo, (step == 0).then_some(paint)).unwrap();
        let same = same(found.plane().data.iter().map(|v| *v > 0.0), original.iter().map(|v| *v > 0.0));
        println!("{step}: {same}");
        assert!(same > 0.97);
    }
}

#[test]
fn hair_is_as_in_the_original() {
    let Some(folder) = folder() else { return };
    let runtime = Runtime::open(&folder.join("runtime")).unwrap();
    let mut hair = Hair::load(&runtime, &folder.join("models")).unwrap();
    let (_, mut film) = film(&folder);
    let [width, height] = film.size();
    let mask = Plane::new(film.size(), numbers(&folder, "hair_mask.npy"));
    let mut strand = None;
    for (frame, original) in numbers(&folder, "hair.npy").chunks_exact(width * height).enumerate() {
        let photo = film.photo(frame as i64, Way::Forward).unwrap();
        let edge = match &mut strand {
            None => {
                let (first, edge) = hair.begin(&photo, &mask).unwrap();
                strand = Some(first);
                edge
            }
            Some(strand) => hair.next(strand, &photo).unwrap(),
        };
        let off: f32 = edge.data.iter().zip(original).map(|(a, b)| (a - b).abs()).sum::<f32>() / original.len() as f32;
        println!("{frame}: {off}");
        assert!(off < 0.002);
    }
}
