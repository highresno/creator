//! Pictures as the tracker sees them: only how bright they are, in floats.

use app_color::BRIGHTNESS;
use app_geom::Mat3;
use app_media::{Layout, Picture, to_rgba};
use rayon::prelude::*;

/// One number for each pixel, row by row. A pixel's middle is at a half: the first one lies at (0.5, 0.5).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gray {
    pub size: [usize; 2],
    pub data: Vec<f32>,
}

impl Gray {
    pub fn even(size: [usize; 2], value: f32) -> Self {
        Self { size, data: vec![value; size[0] * size[1]] }
    }

    pub fn from_fn(size: [usize; 2], value: impl Fn(usize, usize) -> f32 + Sync) -> Self {
        let mut out = Self::even(size, 0.0);
        out.data.par_chunks_mut(size[0].max(1)).enumerate().for_each(|(y, row)| {
            row.iter_mut().enumerate().for_each(|(x, v)| *v = value(x, y));
        });
        out
    }

    /// How bright a decoded picture is, black 0 and white about 255.
    pub fn of(picture: &Picture) -> Self {
        let size = picture.size().map(|n| n as usize);
        if let Layout::Yuv { bits, .. } = picture.layout()
            && let Some(plane) = picture.plane(0)
        {
            let to_byte = 1.0 / f32::from(1_u16 << (bits - 8));
            let mut out = Self::even(size, 0.0);
            out.data.par_chunks_mut(size[0].max(1)).enumerate().for_each(|(y, row)| {
                if bits == 8 {
                    row.iter_mut().zip(plane.row(y, 1)).for_each(|(v, b)| *v = f32::from(*b));
                } else {
                    let pairs = plane.row(y, 2).chunks_exact(2);
                    row.iter_mut().zip(pairs).for_each(|(v, b)| {
                        if let [low, high] = b {
                            *v = f32::from(u16::from_le_bytes([*low, *high])) * to_byte;
                        }
                    });
                }
            });
            return out;
        }
        let image = to_rgba(picture);
        let light = |p: &[u16; 4]| {
            let all = p.iter().zip(BRIGHTNESS).map(|(n, share)| f64::from(*n) * share).sum::<f64>();
            (all / 257.0) as f32
        };
        Self { size, data: image.pixels.iter().map(light).collect() }
    }

    /// Straight lines between the pixels. Outside it is as at the nearest edge.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let [w, h] = self.size;
        let (x, y) = ((x - 0.5).clamp(0.0, (w - 1) as f32), (y - 0.5).clamp(0.0, (h - 1) as f32));
        let (left, top) = (x as usize, y as usize);
        let (fx, fy) = (x - left as f32, y - top as f32);
        let (right, below) = ((left + 1).min(w - 1), (top + 1).min(h - 1) * w);
        let top = top * w;
        let get = |i: usize| self.data.get(i).copied().unwrap_or_default();
        let upper = get(top + left) * (1.0 - fx) + get(top + right) * fx;
        let lower = get(below + left) * (1.0 - fx) + get(below + right) * fx;
        upper * (1.0 - fy) + lower * fy
    }

    /// Half as large, each pixel the average of four.
    #[must_use]
    pub fn half(&self) -> Self {
        let [w, h] = self.size;
        let size = [(w / 2).max(1), (h / 2).max(1)];
        let get = |x: usize, y: usize| self.data.get(y.min(h - 1) * w + x.min(w - 1)).copied().unwrap_or_default();
        Self::from_fn(size, |x, y| {
            let (x, y) = (x * 2, y * 2);
            (get(x, y) + get(x + 1, y) + get(x, y + 1) + get(x + 1, y + 1)) / 4.0
        })
    }

    #[must_use]
    pub fn with(&self, other: &Self, join: impl Fn(f32, f32) -> f32) -> Self {
        let data = self.data.iter().zip(&other.data).map(|(a, b)| join(*a, *b)).collect();
        Self { size: self.size, data }
    }

    /// Three times the average over a box is as good as a soft blur, and takes the same time for every size.
    #[must_use]
    pub fn blurred(&self, sigma: f32) -> Self {
        let reach = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round().max(1.0) as usize;
        let mut out = self.clone();
        for _ in 0..3 {
            out = out.averaged_rows(reach).turned().averaged_rows(reach).turned();
        }
        out
    }

    fn averaged_rows(&self, reach: usize) -> Self {
        let width = self.size[0];
        let mut out = Self::even(self.size, 0.0);
        let rows = out.data.par_chunks_mut(width).zip(self.data.par_chunks(width));
        rows.for_each(|(to, from)| {
            let get = |i: i64| f64::from(from.get(i.clamp(0, width as i64 - 1) as usize).copied().unwrap_or_default());
            let reach = reach as i64;
            let mut sum: f64 = (-reach..=reach).map(get).sum();
            let all = (2 * reach + 1) as f64;
            for (x, v) in to.iter_mut().enumerate() {
                *v = (sum / all) as f32;
                sum += get(x as i64 + reach + 1) - get(x as i64 - reach);
            }
        });
        out
    }

    fn turned(&self) -> Self {
        let [w, h] = self.size;
        Self::from_fn([h, w], |x, y| self.data.get(x * w + y).copied().unwrap_or_default())
    }
}

/// The same picture smaller and smaller, so that what is seen far away does not flicker.
#[derive(Debug, Clone, PartialEq)]
pub struct Film {
    /// Of the film in its own pixels: the picture may be a lighter copy.
    size: [f64; 2],
    levels: Vec<Gray>,
}

impl Film {
    pub fn new(picture: Gray, size: [f64; 2]) -> Self {
        let mut levels = vec![picture];
        while let Some(last) = levels.last().filter(|l| levels.len() < 5 && l.size.iter().all(|n| *n >= 64)) {
            levels.push(last.half());
        }
        Self { size, levels }
    }

    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// What is seen through `to_film`, which leads from the pixels of the result to those of the film.
    pub fn seen(&self, to_film: &Mat3, size: [usize; 2]) -> Gray {
        let middle = size.map(|n| n as f64 / 2.0);
        let Some(first) = self.levels.first() else { return Gray::even(size, 0.0) };
        let share = first.size[0] as f64 / self.size[0].max(1.0);
        let step = to_film.grows_at(middle) * share;
        let level =
            if step.is_finite() { (step.max(1.0).log2().round() as usize).min(self.levels.len() - 1) } else { 0 };
        let Some(from) = self.levels.get(level) else { return Gray::even(size, 0.0) };
        let shrink = [0, 1].map(|i| from.size[i] as f64 / self.size[i].max(1.0));
        let matrix = Mat3::scaled(shrink).after(to_film);
        Gray::from_fn(size, |x, y| {
            let [u, v] = matrix.point([x as f64 + 0.5, y as f64 + 0.5]);
            from.at(u as f32, v as f32)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blur_keeps_how_bright_it_is_and_a_ramp_is_read_exactly() {
        let ramp = Gray::from_fn([40, 30], |x, y| (x * 2 + y) as f32);
        assert!((ramp.at(10.0, 8.5) - (19.0 + 8.0)).abs() < 1e-4);
        let soft = ramp.blurred(3.0);
        let middle = 15 * 40 + 20;
        assert!((soft.data[middle] - ramp.data[middle]).abs() < 0.01);
        assert_eq!(ramp.half().size, [20, 15]);
    }

    #[test]
    fn a_smaller_copy_is_seen_where_the_film_is() {
        let film = Film::new(Gray::from_fn([100, 50], |x, _| x as f32), [200.0, 100.0]);
        let seen = film.seen(&Mat3::moved([100.0, 20.0]), [20, 10]);
        assert!((seen.data[0] - 49.75).abs() < 0.01, "{}", seen.data[0]);
    }
}
