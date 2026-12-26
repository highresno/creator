//! Finds hundreds of points in a film by itself and follows them from frame to frame.

use crate::gray::{Gray, Steps};
use rayon::prelude::*;

/// Where one point is in one frame, in pixels from the corner of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub point: u32,
    pub at: [f64; 2],
}

/// Which pixels no point may be on: people, and what else moves by itself.
pub trait LeaveOut {
    fn is_out(&self, at: [f64; 2]) -> bool;
}

/// Nothing is left out.
impl LeaveOut for () {
    fn is_out(&self, _: [f64; 2]) -> bool {
        false
    }
}

impl<F: Fn([f64; 2]) -> bool> LeaveOut for F {
    fn is_out(&self, at: [f64; 2]) -> bool {
        self(at)
    }
}

/// How far to each side of a point is looked at.
const REACH: i32 = 10;
/// How many pixels it may miss when it is followed back again.
const ROUND_TRIP: f32 = 0.4;
/// The weakest corner that is used, beside the strongest in the picture.
const WEAKEST: f32 = 0.002;

/// Takes one frame at a time, in the order of the film.
#[derive(Debug)]
pub struct Follower {
    wanted: usize,
    next: u32,
    now: Vec<Seen>,
    before: Option<Steps>,
}

impl Follower {
    /// `wanted` = about how many points each frame has. 800 is fine for most films.
    pub fn new(wanted: usize) -> Self {
        Self { wanted: wanted.clamp(50, 4000), next: 0, now: Vec::new(), before: None }
    }

    /// The next frame. Gives the points seen in it.
    pub fn push(&mut self, picture: Gray, out: &(dyn LeaveOut + Sync)) -> &[Seen] {
        let steps = Steps::of(picture);
        if let Some(before) = &self.before {
            self.now = self
                .now
                .par_iter()
                .filter_map(|seen| {
                    let at = follow_both_ways(before, &steps, seen.at)?;
                    (!out.is_out(at)).then_some(Seen { point: seen.point, at })
                })
                .collect();
        }
        if self.now.len() * 5 < self.wanted * 4 {
            self.find_more(&steps, out);
        }
        self.before = Some(steps);
        &self.now
    }

    /// The best corner of each square that has no point yet, so that they lie all over the picture.
    fn find_more(&mut self, steps: &Steps, out: &(dyn LeaveOut + Sync)) {
        let Some(picture) = steps.full() else { return };
        let [width, height] = picture.size();
        let square = (((width * height) as f64 / self.wanted as f64).sqrt() * 0.9).max(8.0);
        let (across, down) = ((width as f64 / square) as usize + 1, (height as f64 / square) as usize + 1);
        let cell = |at: [f64; 2]| (at[1] / square) as usize * across + (at[0] / square) as usize;
        let mut taken = vec![false; across * down];
        for seen in &self.now {
            if let Some(cell) = taken.get_mut(cell(seen.at)) {
                *cell = true;
            }
        }
        let strength = corners(picture);
        let strongest = strength.iter().copied().fold(0.0, f32::max);
        let edge = REACH as usize + 2;
        let mut best: Vec<Option<(f32, [usize; 2])>> = vec![None; across * down];
        for y in edge..height - edge {
            for x in edge..width - edge {
                let here = strength.get(y * width + x).copied().unwrap_or(0.0);
                let at = [x as f64 + 0.5, y as f64 + 0.5];
                let cell = cell(at);
                let (Some(false), Some(best)) = (taken.get(cell), best.get_mut(cell)) else { continue };
                let is_better = here > strongest * WEAKEST && best.is_none_or(|(most, _)| here > most);
                if is_better && !out.is_out(at) {
                    *best = Some((here, [x, y]));
                }
            }
        }
        let least = square * 0.5;
        for (_, [x, y]) in best.into_iter().flatten() {
            let at = [x as f64 + 0.5, y as f64 + 0.5];
            let is_near = |s: &Seen| (s.at[0] - at[0]).hypot(s.at[1] - at[1]) < least;
            if !self.now.iter().any(is_near) {
                self.now.push(Seen { point: self.next, at });
                self.next += 1;
            }
        }
    }
}

/// How good each pixel is to follow: how much the picture changes there in the direction it changes the least.
fn corners(picture: &Gray) -> Vec<f32> {
    let [width, height] = picture.size();
    let slopes: Vec<[f32; 3]> = (0..height)
        .into_par_iter()
        .flat_map_iter(|y| {
            (0..width).map(move |x| {
                if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
                    return [0.0; 3];
                }
                let dx = picture.value(x + 1, y) - picture.value(x - 1, y);
                let dy = picture.value(x, y + 1) - picture.value(x, y - 1);
                [dx * dx, dx * dy, dy * dy]
            })
        })
        .collect();
    let slopes = &slopes;
    (0..height)
        .into_par_iter()
        .flat_map_iter(|y| {
            (0..width).map(move |x| {
                if x < 3 || y < 3 || x + 3 >= width || y + 3 >= height {
                    return 0.0;
                }
                let mut sum = [0.0_f32; 3];
                for row in y - 3..=y + 3 {
                    for slope in slopes.get(row * width + x - 3..=row * width + x + 3).unwrap_or(&[]) {
                        sum.iter_mut().zip(slope).for_each(|(s, v)| *s += v);
                    }
                }
                let [a, b, c] = sum;
                (a + c) / 2.0 - (((a - c) / 2.0).powi(2) + b * b).sqrt()
            })
        })
        .collect()
}

impl Steps {
    /// Where a point of this picture is in the next one. `None` = it does not find its way back.
    pub fn follow(&self, next: &Self, at: [f64; 2]) -> Option<[f64; 2]> {
        follow_both_ways(self, next, at)
    }
}

fn follow_both_ways(from: &Steps, to: &Steps, at: [f64; 2]) -> Option<[f64; 2]> {
    let start = at.map(|v| v as f32 - 0.5);
    let there = follow(from, to, start)?;
    let back = follow(to, from, there)?;
    let missed = (back[0] - start[0]).hypot(back[1] - start[1]);
    (missed < ROUND_TRIP).then(|| there.map(|v| f64::from(v) + 0.5))
}

/// From the smallest picture to the full one, each time from where the one before ended.
fn follow(from: &Steps, to: &Steps, at: [f32; 2]) -> Option<[f32; 2]> {
    let mut moved = [0.0_f32; 2];
    for (step, (old, new)) in from.all().iter().zip(to.all()).enumerate().rev() {
        let small = 0.5_f32.powi(step as i32);
        let here = at.map(|v| (v + 0.5) * small - 0.5);
        moved = moved.map(|v| v * 2.0);
        match nudge(old, new, here, moved) {
            Some(better) => moved = better,
            // Too near the edge of a small picture says nothing about the full one.
            None if step == 0 => return None,
            None => {}
        }
    }
    Some([at[0] + moved[0], at[1] + moved[1]])
}

/// Lucas and Kanade: what lies around the point is moved until it looks the same. How bright it is as a whole is left out.
fn nudge(old: &Gray, new: &Gray, at: [f32; 2], mut moved: [f32; 2]) -> Option<[f32; 2]> {
    const SIDE: usize = (2 * REACH + 1) as usize;
    let places = || (-REACH..=REACH).flat_map(|y| (-REACH..=REACH).map(move |x| (x as f32, y as f32)));
    let mut patch = Vec::with_capacity(SIDE * SIDE);
    for (x, y) in places() {
        let (x, y) = (at[0] + x, at[1] + y);
        let dx = (old.between(x + 1.0, y)? - old.between(x - 1.0, y)?) / 2.0;
        let dy = (old.between(x, y + 1.0)? - old.between(x, y - 1.0)?) / 2.0;
        patch.push([old.between(x, y)?, dx, dy]);
    }
    let count = patch.len() as f32;
    let mean = [0, 1, 2].map(|i| patch.iter().filter_map(|p: &[f32; 3]| p.get(i)).sum::<f32>() / count);
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    for [value, dx, dy] in &mut patch {
        *value -= mean[0];
        *dx -= mean[1];
        *dy -= mean[2];
        a += *dx * *dx;
        b += *dx * *dy;
        c += *dy * *dy;
    }
    let whole = a * c - b * b;
    if whole <= 1e-9 {
        return None;
    }
    for _ in 0..20 {
        let mut seen = [0.0_f32; SIDE * SIDE];
        for ((x, y), seen) in places().zip(&mut seen) {
            *seen = new.between(at[0] + x + moved[0], at[1] + y + moved[1])?;
        }
        let bright = seen.iter().sum::<f32>() / count;
        let (mut p, mut q) = (0.0, 0.0);
        for ([value, dx, dy], seen) in patch.iter().zip(&seen) {
            let missing = value - (seen - bright);
            p += missing * dx;
            q += missing * dy;
        }
        let step = [(c * p - b * q) / whole, (a * q - b * p) / whole];
        moved = [moved[0] + step[0], moved[1] + step[1]];
        if step[0].hypot(step[1]) < 0.005 {
            break;
        }
    }
    moved.iter().all(|v| v.is_finite()).then_some(moved)
}
