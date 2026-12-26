//! How much noise there is in a film, worked out from a few frames of it. Once for each film, so the cleaning is equally
//! strong all the way and nothing pumps.

use super::{BIN_TOP, BINS, LEVELS};
use crate::read::Pixels;

/// The side of the squares that are looked at.
pub(super) const SQUARE: u32 = 96;
/// Of a block, in texels. All that is found out is found out about such blocks.
const BLOCK: usize = 8;
/// The edge of a square where a softened picture is not to be trusted.
const EDGE: usize = 2;
/// Among the blocks of one brightness this one tells how much noise there is: most of the others have something else in
/// them too.
const QUIET: f64 = 0.25;
/// What that block says of pure noise is a little too low.
const TOO_LOW: f64 = 0.84;
/// With fewer blocks nothing is said about a brightness.
const ENOUGH: usize = 24;
/// Nothing is quieter than this, or a film without noise would be divided by nothing.
const LEAST: f64 = 2e-9;
/// How much of white noise is in each size of detail, and in the first alone what one size leaves to the others.
const WHITE: [f64; LEVELS] = [0.864, 0.0483, 0.0091, 0.0021];
/// A camera takes the finest noise away itself, and colour has fewer pixels, so there may be so many times more in the
/// larger sizes. What is above that is in the scene.
const MOST_BRIGHT: f64 = 5.0;
const MOST_COLOR: f64 = 12.0;
/// The sizes overlap a little.
const OVERLAP: f64 = 1.08;

/// How bright, and two of colour.
type Three = [f64; 3];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Noise {
    /// Its square, from black to `BIN_TOP`.
    pub bins: [Three; BINS],
    /// How much of it there is in each size of detail.
    pub levels: [Three; LEVELS],
    /// How much of it is left in the average of 7 x 7 pixels, against noise where no pixel knows of the next.
    pub broad: Three,
}

/// The same squares out of two frames after each other.
pub(crate) struct Sample(pub Pixels, pub Pixels);

/// One number for each texel of a square, with the three beside each other.
struct Plane {
    side: usize,
    texels: Vec<[f32; 3]>,
}

/// What one block says.
struct Told {
    bright: f64,
    much: Three,
}

impl Noise {
    pub fn of(samples: &[Sample]) -> Self {
        let mut told: [Vec<Told>; LEVELS] = Default::default();
        for sample in samples {
            for (now, next) in squares(&sample.0).zip(squares(&sample.1)) {
                look_at(&now, &next, &mut told);
            }
        }
        let [finest, ..] = &told;
        let curve = curve(finest);
        // All sizes against the finest, whatever the brightness.
        let shares: Vec<Three> = told
            .iter()
            .zip(WHITE)
            .map(|(blocks, white)| {
                let most = white / WHITE[0];
                let [a, b, c] = share(blocks, &curve);
                [a.min(most * MOST_BRIGHT), b.min(most * MOST_COLOR), c.min(most * MOST_COLOR)]
            })
            .collect();
        let all: Three = std::array::from_fn(|c| shares.iter().map(|s| s[c]).sum::<f64>() * OVERLAP);
        let levels: [Three; LEVELS] =
            std::array::from_fn(|l| std::array::from_fn(|c| shares.get(l).map_or(0.0, |s| s[c]) / all[c].max(1e-6)));
        let broad = std::array::from_fn(|c| {
            ((levels[1][c] / WHITE[1] + levels[2][c] / WHITE[2]) / 2.0 * (WHITE.iter().sum::<f64>() * OVERLAP))
                .clamp(0.2, 20.0)
        });
        Self { bins: curve.map(|bin| std::array::from_fn(|c| (bin[c] * all[c]).max(LEAST))), levels, broad }
    }

    /// For the shaders: `parts.wgsl`. `more` = as if there was so many times more of it.
    pub fn rows(&self, more: Three) -> Vec<[f64; 4]> {
        let row = |t: &Three, m: Three| [t[0] * m[0], t[1] * m[1], t[2] * m[2], 0.0];
        let one = [1.0; 3];
        let mut rows: Vec<_> = self.bins.iter().map(|bin| row(bin, more.map(|m| m * m))).collect();
        rows.extend(self.levels.iter().map(|level| row(level, one)));
        rows.extend([row(&self.broad, one), [0.0; 4]]);
        rows
    }
}

fn squares(atlas: &Pixels) -> impl Iterator<Item = Plane> {
    let [width, height] = atlas.size;
    let side = SQUARE.min(width).min(height);
    let places = (0..height / side).flat_map(move |y| (0..width / side).map(move |x| [x * side, y * side]));
    places.map(move |[x, y]| {
        let texel = |i: u32| {
            let [a, b, c, _] = atlas.at(x + i % side, y + i / side);
            [a, b, c]
        };
        Plane { side: side as usize, texels: (0..side * side).map(texel).collect() }
    })
}

impl Plane {
    fn at(&self, x: isize, y: isize) -> [f32; 3] {
        let last = self.side as isize - 1;
        let place = y.clamp(0, last) as usize * self.side + x.clamp(0, last) as usize;
        self.texels.get(place).copied().unwrap_or_default()
    }

    fn made(side: usize, texel: impl Fn(isize, isize) -> [f32; 3]) -> Self {
        let places = (0..side as isize).flat_map(|y| (0..side as isize).map(move |x| (x, y)));
        Self { side, texels: places.map(|(x, y)| texel(x, y)).collect() }
    }

    /// As `smaller.wgsl`.
    fn half(&self) -> Self {
        const WEIGHTS: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
        let softened = |from: &Self, x: isize, y: isize, way: [isize; 2]| {
            (-2..).zip(WEIGHTS).fold([0.0; 3], |sum: [f32; 3], (i, weight)| {
                let there = from.at(x + way[0] * i, y + way[1] * i);
                std::array::from_fn(|c| sum[c] + there[c] * weight)
            })
        };
        let across = Self::made(self.side, |x, y| softened(self, x, y, [1, 0]));
        Self::made(self.side.div_ceil(2), |x, y| softened(&across, x * 2, y * 2, [0, 1]))
    }

    /// What is in this one and not in the smaller one.
    fn without(&self, half: &Self) -> Self {
        Self::made(self.side, |x, y| {
            let (own, [low, next]) = (self.at(x, y), [0, 1].map(|n| half.at(x / 2 + n * (x & 1), y / 2)));
            let [below, both] = [0, 1].map(|n| half.at(x / 2 + n * (x & 1), y / 2 + (y & 1)));
            std::array::from_fn(|c| own[c] - (low[c] + next[c] + below[c] + both[c]) / 4.0)
        })
    }

    /// In a block: the average, and the average of the squares.
    fn block(&self, x: usize, y: usize) -> (Three, Three) {
        let (mut sum, mut squares) = ([0.0; 3], [0.0; 3]);
        for i in 0..BLOCK * BLOCK {
            let there = self.at((x + i % BLOCK) as isize, (y + i / BLOCK) as isize).map(f64::from);
            for ((sum, squares), n) in sum.iter_mut().zip(&mut squares).zip(there) {
                *sum += n;
                *squares += n * n;
            }
        }
        let count = (BLOCK * BLOCK) as f64;
        (sum.map(|n| n / count), squares.map(|n| n / count))
    }
}

/// What stands still tells how much noise there is by what changes to the next frame, what is flat by what is in it. The
/// lesser of the two is nearer to the truth.
fn look_at(now: &Plane, next: &Plane, told: &mut [Vec<Told>; LEVELS]) {
    let changes = Plane::made(now.side, |x, y| {
        let (a, b) = (now.at(x, y), next.at(x, y));
        std::array::from_fn(|c| (a[c] - b[c]) * std::f32::consts::FRAC_1_SQRT_2)
    });
    let (mut own, mut change) = (Plane { side: now.side, texels: now.texels.clone() }, changes);
    for told in told.iter_mut() {
        let (own_half, change_half) = (own.half(), change.half());
        let (detail, moving) = (own.without(&own_half), change.without(&change_half));
        let last = own.side.saturating_sub(EDGE + BLOCK);
        for y in (EDGE..=last).step_by(BLOCK) {
            for x in (EDGE..=last).step_by(BLOCK) {
                let ([bright, ..], _) = own.block(x, y);
                let ((_, still), (_, moved)) = (detail.block(x, y), moving.block(x, y));
                // The same frame twice says nothing, and neither does what is of one colour: a black bar, or burnt out.
                let is_same = moved[0] < LEAST;
                if still[0] >= LEAST {
                    let much = std::array::from_fn(|c| if is_same { still[c] } else { still[c].min(moved[c]) });
                    told.push(Told { bright, much });
                }
            }
        }
        (own, change) = (own_half, change_half);
    }
}

/// The one that so many of them are below.
fn quiet(mut all: Vec<f64>) -> Option<f64> {
    all.sort_by(f64::total_cmp);
    all.get((all.len() as f64 * QUIET) as usize).map(|n| n / TOO_LOW)
}

fn place(bright: f64) -> f64 {
    (bright / BIN_TOP).clamp(0.0, 1.0) * (BINS - 1) as f64
}

/// The noise in the finest detail, from black to white. Where nothing in the film is so bright, as in the nearest.
fn curve(blocks: &[Told]) -> [Three; BINS] {
    let mut bins: [Option<Three>; BINS] = std::array::from_fn(|bin| {
        let here: Vec<_> = blocks.iter().filter(|b| (place(b.bright) - bin as f64).abs() < 0.75).collect();
        if here.len() < ENOUGH {
            return None;
        }
        let of = |c: usize| quiet(here.iter().map(|b| b.much[c]).collect()).unwrap_or(LEAST);
        Some([of(0), of(1), of(2)])
    });
    if bins.iter().all(Option::is_none) {
        let of = |c: usize| quiet(blocks.iter().map(|b| b.much[c]).collect()).unwrap_or(LEAST);
        bins = [Some([of(0), of(1), of(2)]); BINS];
    }
    // A brightness that is only in something that moves and is full of detail tells too much.
    let known = bins;
    for (n, bin) in bins.iter_mut().enumerate() {
        let beside = [n.checked_sub(1), Some(n + 1)].map(|n| known.get(n?).copied().flatten());
        if let Some(bin) = bin {
            for near in beside.into_iter().flatten() {
                *bin = std::array::from_fn(|c| bin[c].min(near[c] * 4.0));
            }
        }
    }
    std::array::from_fn(|n| {
        let near = |way: isize| {
            (0..BINS as isize).find_map(|far| {
                let bin = bins.get(usize::try_from(n as isize + far * way).ok()?).copied().flatten()?;
                Some((far as f64, bin))
            })
        };
        match (near(-1), near(1)) {
            (Some((a, before)), Some((b, after))) if a + b > 0.0 => {
                std::array::from_fn(|c| (before[c] * b + after[c] * a) / (a + b))
            }
            (Some((_, one)), _) | (_, Some((_, one))) => one,
            _ => [LEAST; 3],
        }
    })
}

fn at(curve: &[Three; BINS], bright: f64) -> Three {
    let place = place(bright);
    let low = (place as usize).min(BINS - 2);
    let (part, [a, b]) = (place - low as f64, [0, 1].map(|n| curve.get(low + n).copied().unwrap_or([LEAST; 3])));
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * part)
}

/// How much noise these have against the finest detail of the same brightness.
fn share(blocks: &[Told], curve: &[Three; BINS]) -> Three {
    let of = |c: usize| quiet(blocks.iter().map(|b| b.much[c] / at(curve, b.bright)[c].max(LEAST)).collect());
    [0, 1, 2].map(|c| of(c).unwrap_or(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that nobody can guess, the same each time: 0 in the middle, 1 = how far they are from it.
    pub fn chance(seed: u64) -> impl FnMut() -> f64 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        move || {
            // The sum of twelve even ones is as good as noise.
            (0..12).fold(-6.0, |sum, _| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                sum + (state >> 11) as f64 / (1_u64 << 53) as f64
            })
        }
    }

    /// From black to white, with this much noise.
    fn atlas(seed: u64, much: impl Fn(f64) -> f64) -> Pixels {
        let size = [SQUARE * 6, SQUARE * 4];
        let mut chance = chance(seed);
        let texels = (0..size[0] * size[1]).flat_map(|i| {
            let square = i % size[0] / SQUARE + i / size[0] / SQUARE * 6;
            let bright = f64::from(square) / 24.0;
            let noise = much(bright);
            [bright + chance() * noise, chance() * noise * 0.5, chance() * noise * 0.5, 1.0].map(|n| n as f32)
        });
        Pixels { size, rgba: texels.collect() }
    }

    #[test]
    fn it_finds_as_much_noise_as_there_is() {
        let much = |bright: f64| 0.02 - 0.015 * bright;
        let noise = Noise::of(&[Sample(atlas(1, much), atlas(2, much)), Sample(atlas(3, much), atlas(4, much))]);
        for (n, bin) in noise.bins.iter().enumerate().take(13) {
            let right = much(n as f64 / (BINS - 1) as f64 * BIN_TOP);
            for (is, right) in bin.iter().zip([right, right * 0.5, right * 0.5]) {
                let off = is.sqrt() / right;
                assert!((0.88..1.12).contains(&off), "bin {n}: {off}");
            }
        }
        for (level, white) in noise.levels.iter().zip(WHITE) {
            assert!((0.6..1.6).contains(&(level[0] / white)), "{:?}", noise.levels);
        }
        assert!((0.6..1.6).contains(&noise.broad[0]), "{:?}", noise.broad);
    }

    #[test]
    fn a_film_without_noise_has_none() {
        let noise = Noise::of(&[Sample(atlas(1, |_| 0.0), atlas(2, |_| 0.0))]);
        assert!(noise.bins.iter().flatten().all(|n| *n < 1e-7), "{:?}", noise.bins);
        assert!(Noise::of(&[]).rows([1.0; 3]).iter().flatten().all(|n| n.is_finite()));
    }
}
