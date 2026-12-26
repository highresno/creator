//! It has been out of sight and may have gone far, so what is seen close by does not help: a small picture of the whole of
//! it is laid everywhere around.

use crate::fit::one;
use crate::gray::Gray;
use crate::surface::{Reference, Sight, Surface};
use app_geom::Mat3;
use rayon::prelude::*;

/// The longest side of the small picture.
const SMALL: f64 = 40.0;
/// 1 = every light and dark spot is where it should be.
const FITS: f64 = 0.6;

/// All of it, a few pixels wide.
pub(crate) struct Small {
    light: Gray,
    /// 1 = on what is followed, and seen.
    counts: Gray,
    /// So many pixels of the straightened picture are in one of these.
    scale: f64,
}

impl Small {
    pub(crate) fn of(surface: &Surface, sight: &Sight, pose: &Mat3) -> Self {
        let scale = (surface.size.map(|n| n as f64).into_iter().fold(0.0, f64::max) / SMALL).max(1.0);
        let size = surface.size.map(|n| (n as f64 / scale).ceil() as usize);
        let to_film = pose.after(&surface.to_base).after(&Mat3::scaled([scale; 2]));
        let (light, seen) = seen(sight, &to_film, size);
        // Only places of his own, and no area: then all around them.
        let has_area = surface.inside.data.iter().any(|v| *v > 0.5);
        let on = |x: usize, y: usize| {
            let [u, v] = [x, y].map(|n| ((n as f64 + 0.5) * scale) as f32);
            if has_area { surface.inside.at(u, v) } else { 1.0 }
        };
        Self { light, counts: seen.with(&Gray::from_fn(size, on), |a, b| a * b), scale }
    }

    /// How well it fits with its corner here, -1 to 1, whatever the light. Half of it must be seen.
    fn fit(&self, light: &Gray, seen: &Gray, [left, top]: [usize; 2]) -> f64 {
        let [w, _] = self.light.size;
        let (mut all, mut sums, mut squares, mut both, mut most) = (0.0, [0.0; 2], [0.0; 2], 0.0, 0.0);
        for (y, (own, counts)) in self.light.data.chunks(w).zip(self.counts.data.chunks(w)).enumerate() {
            let begin = (top + y) * light.size[0] + left;
            let (Some(there), Some(seen)) = (light.data.get(begin..begin + w), seen.data.get(begin..begin + w)) else {
                return -1.0;
            };
            for (((a, count), b), seen) in own.iter().zip(counts).zip(there).zip(seen) {
                let (a, b, weight) = (f64::from(*a), f64::from(*b), f64::from(count * seen));
                most += f64::from(*count);
                all += weight;
                sums = [sums[0] + a * weight, sums[1] + b * weight];
                squares = [squares[0] + a * a * weight, squares[1] + b * b * weight];
                both += a * b * weight;
            }
        }
        if all < 0.5 * most || all < 1.0 {
            return -1.0;
        }
        let spread = |i: usize| (squares[i] - sums[i] * sums[i] / all).max(0.0);
        (both - sums[0] * sums[1] / all) / (spread(0) * spread(1)).sqrt().max(1e-6)
    }
}

/// The film straightened out, and 1 where there is something to see of it.
fn seen(sight: &Sight, to_film: &Mat3, size: [usize; 2]) -> (Gray, Gray) {
    let [w, h] = sight.film.size();
    let hidden = sight.hidden.as_ref().map(|h| h.seen(to_film, size));
    let counts = Gray::from_fn(size, |x, y| {
        let at = [x as f64 + 0.5, y as f64 + 0.5];
        let [u, v] = to_film.point(at);
        let is_there = to_film.depth(at) > 0.0 && u >= 0.0 && v >= 0.0 && u <= w && v <= h;
        let hidden = hidden.as_ref().and_then(|h| h.data.get(y * size[0] + x)).copied().unwrap_or_default();
        f32::from(u8::from(is_there && hidden < 0.5))
    });
    (sight.film.seen(to_film, size), counts)
}

impl Surface {
    /// About where it is, as far away from `guess` as it is long. Only from place to place.
    pub(crate) fn searched(&self, by: &Reference, sight: &Sight, guess: Mat3) -> Option<Mat3> {
        let small = &by.small;
        let [w, h] = small.light.size;
        let back = Mat3::moved([w, h].map(|n| -(n as f64)));
        let to_film = guess.after(&self.to_base).after(&Mat3::scaled([small.scale; 2])).after(&back);
        let (light, seen) = seen(sight, &to_film, [w, h].map(|n| n * 3));
        let places: Vec<_> = (0..=2 * h).flat_map(|y| (0..=2 * w).map(move |x| [x, y])).collect();
        let fits = places.par_iter().map(|at| (*at, small.fit(&light, &seen, *at)));
        let ([x, y], fit) = fits.max_by(|a, b| a.1.total_cmp(&b.1))?;
        let moved = Mat3::moved([x as f64 - w as f64, y as f64 - h as f64].map(|n| n * small.scale));
        let there = guess.after(&self.to_base).after(&moved).after(&self.to_base.inverse()?);
        (fit > FITS).then(|| one(there))
    }
}
