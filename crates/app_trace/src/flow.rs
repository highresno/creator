//! Where a small piece of one picture is in another one: looked for in small copies first, then finer and finer.

use crate::gray::Gray;
use app_geom::Point;

const LEVELS: usize = 4;
const TURNS: usize = 20;
/// A move this small, in pixels, is none.
const STILL: f32 = 0.004;
/// Less structure than this, for each pixel looked at, tells nothing of where it is.
const FLAT: f32 = 0.6;
/// So much of the piece must be seen.
const SEEN: f32 = 0.35;

/// A picture ready to be looked for things in: smaller and smaller, with how much each pixel counts.
#[derive(Debug, Clone)]
pub struct Pyramid {
    levels: Vec<Level>,
}

#[derive(Debug, Clone)]
struct Level {
    light: Gray,
    /// 0 = nothing to go by there.
    counts: Gray,
}

impl Pyramid {
    pub fn new(light: Gray, counts: Gray) -> Self {
        let mut levels = vec![Level { light, counts }];
        while let Some(last) = levels.last().filter(|l| levels.len() < LEVELS && l.light.size.iter().all(|n| *n >= 32))
        {
            levels.push(Level { light: last.light.half(), counts: last.counts.half() });
        }
        Self { levels }
    }

    pub fn holds(&self, [x, y]: Point) -> bool {
        let [w, h] = self.levels.first().map_or([0; 2], |l| l.light.size);
        x >= 0.0 && y >= 0.0 && x <= w as f64 && y <= h as f64
    }
}

/// `window` = how large a piece is looked at, from its middle to its side. `None` = it is not there, or there is nothing
/// to see.
pub fn find(from: &Pyramid, to: &Pyramid, at: Point, window: i32) -> Option<Point> {
    let [x, y] = at.map(|n| n as f32);
    let (mut dx, mut dy) = (0.0, 0.0);
    let pairs = from.levels.iter().zip(&to.levels).enumerate().rev();
    for (level, (a, b)) in pairs {
        let part = (1_u32 << level) as f32;
        let (cx, cy) = (x / part, y / part);
        (dx, dy) = (dx * 2.0, dy * 2.0);
        let piece = Piece::of(a, [cx, cy], window);
        // Nothing to hold on to when it is this small: a finer copy may have it.
        let Some(moved) = piece.and_then(|p| p.moved(b, [cx, cy], [dx, dy])) else {
            if level == 0 {
                return None;
            }
            continue;
        };
        [dx, dy] = moved;
    }
    let there = [f64::from(x + dx), f64::from(y + dy)];
    (there.iter().all(|n| n.is_finite()) && to.holds(there)).then_some(there)
}

/// There and back again: what does not come home was not the same thing.
pub fn find_surely(from: &Pyramid, to: &Pyramid, at: Point, window: i32) -> Option<Point> {
    const HOME: f64 = 0.6;
    let there = find(from, to, at, window)?;
    let [x, y] = find(to, from, there, window)?;
    ((x - at[0]).hypot(y - at[1]) < HOME).then_some(there)
}

struct Texel {
    /// From the middle.
    off: [f32; 2],
    light: f32,
    slope: [f32; 2],
    counts: f32,
}

struct Piece {
    texels: Vec<Texel>,
}

impl Piece {
    fn of(level: &Level, [cx, cy]: [f32; 2], window: i32) -> Option<Self> {
        let light = |x: f32, y: f32| level.light.at(x, y);
        let mut texels = Vec::with_capacity(((window * 2 + 1) * (window * 2 + 1)) as usize);
        let mut seen = 0.0;
        for v in -window..=window {
            for u in -window..=window {
                let off = [u as f32, v as f32];
                let (x, y) = (cx + off[0], cy + off[1]);
                let counts = level.counts.at(x, y);
                seen += counts;
                if counts <= 0.01 {
                    continue;
                }
                let slope =
                    [(light(x + 1.0, y) - light(x - 1.0, y)) / 2.0, (light(x, y + 1.0) - light(x, y - 1.0)) / 2.0];
                texels.push(Texel { off, light: light(x, y), slope, counts });
            }
        }
        let all = ((window * 2 + 1) * (window * 2 + 1)) as f32;
        (seen >= SEEN * all).then_some(Self { texels })
    }

    fn moved(&self, to: &Level, [cx, cy]: [f32; 2], mut by: [f32; 2]) -> Option<[f32; 2]> {
        let start = by;
        for _ in 0..TURNS {
            let ([mut a, mut b, mut c], [mut p, mut q]) = ([0.0_f32; 3], [0.0_f32; 2]);
            let mut all = 0.0;
            for t in &self.texels {
                let (x, y) = (cx + t.off[0] + by[0], cy + t.off[1] + by[1]);
                let counts = t.counts * to.counts.at(x, y);
                let ([gx, gy], off) = (t.slope, t.light - to.light.at(x, y));
                a += gx * gx * counts;
                b += gx * gy * counts;
                c += gy * gy * counts;
                p += gx * off * counts;
                q += gy * off * counts;
                all += counts;
            }
            // The weakest direction decides: along a straight edge nothing can be told.
            let weakest = (a + c - ((a - c).powi(2) + 4.0 * b * b).sqrt()) / 2.0;
            if all < self.texels.len() as f32 * SEEN / 2.0 || weakest < FLAT * all {
                return None;
            }
            let size = a * c - b * b;
            let step = [(c * p - b * q) / size, (a * q - b * p) / size];
            by = [by[0] + step[0], by[1] + step[1]];
            if step[0].hypot(step[1]) < STILL {
                break;
            }
        }
        let far = (by[0] - start[0]).hypot(by[1] - start[1]);
        (far.is_finite() && far < 40.0).then_some(by)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waves(x: f32, y: f32) -> f32 {
        128.0 + 40.0 * (x * 0.31).sin() * (y * 0.23).cos() + 30.0 * ((x + 2.0 * y) * 0.07).sin()
    }

    fn picture(by: [f32; 2]) -> Pyramid {
        let size = [200, 140];
        let light = Gray::from_fn(size, |x, y| waves(x as f32 + 0.5 - by[0], y as f32 + 0.5 - by[1]));
        Pyramid::new(light, Gray::even(size, 1.0))
    }

    #[test]
    fn a_piece_is_found_far_better_than_a_pixel() {
        let [x, y] = find_surely(&picture([0.0; 2]), &picture([5.3, -3.6]), [90.0, 70.0], 12).unwrap();
        assert!((x - 95.3).hypot(y - 66.4) < 0.03, "{x} {y}");
    }

    #[test]
    fn nothing_is_found_where_there_is_nothing_to_see() {
        let flat = Pyramid::new(Gray::even([200, 140], 90.0), Gray::even([200, 140], 1.0));
        assert_eq!(find(&flat, &flat, [90.0, 70.0], 12), None);
        let mut hidden = picture([0.0; 2]);
        hidden.levels.iter_mut().for_each(|l| l.counts.data.fill(0.0));
        assert_eq!(find(&picture([0.0; 2]), &hidden, [90.0, 70.0], 12), None);
    }
}
