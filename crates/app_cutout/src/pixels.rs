//! Pictures as the models want them, and the sums that are made on their answers.

use app_media::{Picture, to_rgba};
use rayon::prelude::*;

/// One number for each pixel, row by row.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Plane {
    pub size: [usize; 2],
    pub data: Vec<f32>,
}

impl Plane {
    pub fn new(size: [usize; 2], data: Vec<f32>) -> Self {
        debug_assert_eq!(size[0] * size[1], data.len());
        Self { size, data }
    }

    pub fn even(size: [usize; 2], value: f32) -> Self {
        Self { size, data: vec![value; size[0] * size[1]] }
    }

    pub fn map(&self, change: impl Fn(f32) -> f32) -> Self {
        Self { size: self.size, data: self.data.iter().map(|v| change(*v)).collect() }
    }

    /// Straight lines between the pixels when it grows, and the average of all that is covered when it shrinks.
    pub fn resized(&self, size: [usize; 2]) -> Self {
        if size == self.size {
            return self.clone();
        }
        let [width, height] = self.size;
        let across = weights(width, size[0]);
        let mut wide = vec![0.0; size[0] * height];
        wide.par_chunks_mut(size[0]).zip(self.data.par_chunks(width)).for_each(|(to, from)| {
            to.iter_mut().zip(&across).for_each(|(v, (first, shares))| {
                *v = shares.iter().zip(from.iter().skip(*first)).map(|(share, v)| share * v).sum();
            });
        });
        let down = weights(height, size[1]);
        let mut data = vec![0.0; size[0] * size[1]];
        data.par_chunks_mut(size[0]).zip(&down).for_each(|(to, (first, shares))| {
            for (row, share) in wide.chunks_exact(size[0]).skip(*first).zip(shares) {
                to.iter_mut().zip(row).for_each(|(v, from)| *v += share * from);
            }
        });
        Self { size, data }
    }

    /// A part of it. What lies outside is as the nearest edge.
    pub fn cut(&self, corner: [i64; 2], size: [usize; 2]) -> Self {
        let inside = |at: i64, length: usize| at.clamp(0, length as i64 - 1) as usize;
        let mut data = Vec::with_capacity(size[0] * size[1]);
        for y in 0..size[1] as i64 {
            let row = inside(corner[1] + y, self.size[1]) * self.size[0];
            data.extend((0..size[0] as i64).map(|x| self.data[row + inside(corner[0] + x, self.size[0])]));
        }
        Self { size, data }
    }

    /// How far each pixel is from the nearest where `is_in` holds, in pixels, a few percent wrong. Nothing is in: far away.
    pub fn distance(&self, is_in: impl Fn(f32) -> bool) -> Self {
        const FAR: f32 = 1e9;
        const ASLANT: f32 = std::f32::consts::SQRT_2;
        let [width, height] = self.size;
        let mut data: Vec<f32> = self.data.iter().map(|v| if is_in(*v) { 0.0 } else { FAR }).collect();
        // Down and to the right, then back: each time from the neighbours that are done.
        for y in 0..height {
            for x in 0..width {
                let at = y * width + x;
                let mut best = data[at];
                if x > 0 {
                    best = best.min(data[at - 1] + 1.0);
                }
                if y > 0 {
                    best = best.min(data[at - width] + 1.0);
                    if x > 0 {
                        best = best.min(data[at - width - 1] + ASLANT);
                    }
                    if x + 1 < width {
                        best = best.min(data[at - width + 1] + ASLANT);
                    }
                }
                data[at] = best;
            }
        }
        for y in (0..height).rev() {
            for x in (0..width).rev() {
                let at = y * width + x;
                let mut best = data[at];
                if x + 1 < width {
                    best = best.min(data[at + 1] + 1.0);
                }
                if y + 1 < height {
                    best = best.min(data[at + width] + 1.0);
                    if x + 1 < width {
                        best = best.min(data[at + width + 1] + ASLANT);
                    }
                    if x > 0 {
                        best = best.min(data[at + width - 1] + ASLANT);
                    }
                }
                data[at] = best;
            }
        }
        Self { size: self.size, data }
    }

    /// The corner and size of the smallest box around what is in it.
    pub fn bounds(&self, is_in: impl Fn(f32) -> bool) -> Option<([usize; 2], [usize; 2])> {
        let (mut low, mut high) = ([usize::MAX; 2], [0; 2]);
        for (y, row) in self.data.chunks_exact(self.size[0].max(1)).enumerate() {
            let Some(first) = row.iter().position(|v| is_in(*v)) else { continue };
            let last = row.iter().rposition(|v| is_in(*v)).unwrap_or(first);
            low = [low[0].min(first), low[1].min(y)];
            high = [high[0].max(last), y];
        }
        (low[1] != usize::MAX).then(|| (low, [high[0] - low[0] + 1, high[1] - low[1] + 1]))
    }
}

/// For each new pixel the first old one it takes from, and how much of each.
fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f64 / to as f64;
    let reach = step.max(1.0);
    let one = |n: usize| {
        let middle = (n as f64 + 0.5) * step - 0.5;
        let first = ((middle - reach).ceil().max(0.0)) as usize;
        let last = ((middle + reach).floor() as usize).min(from - 1);
        let shares: Vec<f64> = (first..=last).map(|at| (1.0 - (at as f64 - middle).abs() / reach).max(0.0)).collect();
        let all: f64 = shares.iter().sum();
        (first, shares.iter().map(|share| (share / all) as f32).collect())
    };
    (0..to).map(one).collect()
}

/// A picture of the film, red, green and blue from 0 to 1 as they are stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Photo {
    pub size: [usize; 2],
    pub colors: [Plane; 3],
}

impl Photo {
    pub fn of(picture: &Picture, size: [usize; 2]) -> Self {
        let small = to_rgba(picture).smaller(size[0].max(size[1]) as u32);
        let from = small.size.map(|n| n as usize);
        let color = |n: usize| {
            let data = small.pixels.iter().map(|pixel| f32::from(pixel[n]) / 65_535.0).collect();
            Plane::new(from, data).resized(size)
        };
        Self { size, colors: std::array::from_fn(color) }
    }

    /// One colour after the other, each as `(value - mean) / spread`.
    pub fn listed(&self, size: [usize; 2], mean: [f32; 3], spread: [f32; 3]) -> Vec<f32> {
        let mut out = Vec::with_capacity(size[0] * size[1] * 3);
        for ((color, mean), spread) in self.colors.iter().zip(mean).zip(spread) {
            out.extend(color.resized(size).data.into_iter().map(|v| (v - mean) / spread));
        }
        out
    }

    pub fn cut(&self, corner: [i64; 2], size: [usize; 2]) -> Self {
        Self { size, colors: std::array::from_fn(|n| self.colors[n].cut(corner, size)) }
    }
}

/// The size the work is done in: no side longer than `longest`, and both can be divided by 16, as the models want.
pub(crate) fn work_size(film: [u32; 2], longest: u32) -> [usize; 2] {
    let part = (f64::from(longest) / f64::from(film[0].max(film[1]).max(1))).min(1.0);
    film.map(|n| ((f64::from(n) * part / 16.0).round() as usize).max(2) * 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_is_no_larger_than_wished_and_fits_the_models() {
        assert_eq!(work_size([3840, 2160], 1920), [1920, 1088]);
        assert_eq!(work_size([960, 540], 1920), [960, 544]);
        assert_eq!(work_size([10, 4000], 1920), [32, 1920]);
    }

    #[test]
    fn an_even_plane_is_even_in_every_size() {
        for size in [[3, 5], [64, 48], [7, 200]] {
            assert!(Plane::even([20, 10], 0.25).resized(size).data.iter().all(|v| (v - 0.25).abs() < 1e-5));
        }
        let slope = Plane::new([4, 1], vec![0.0, 1.0, 2.0, 3.0]);
        let half = slope.resized([2, 1]).data;
        assert!(half.iter().zip([5.0 / 7.0, 16.0 / 7.0]).all(|(v, is)| (v - is).abs() < 1e-5), "{half:?}");
        assert_eq!(slope.resized([8, 1]).data[3..5], [1.25, 1.75]);
    }

    #[test]
    fn distance_is_counted_from_the_nearest() {
        let mut plane = Plane::even([5, 5], 0.0);
        plane.data[12] = 1.0;
        let far = plane.distance(|v| v > 0.5);
        assert_eq!((far.data[12], far.data[10], far.data[2]), (0.0, 2.0, 2.0));
        assert!((far.data[0] - 2.0 * std::f32::consts::SQRT_2).abs() < 1e-5);
        assert_eq!(plane.bounds(|v| v > 0.5), Some(([2, 2], [1, 1])));
        assert_eq!(plane.bounds(|v| v > 2.0), None);
    }
}
