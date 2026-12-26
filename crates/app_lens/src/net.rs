//! A reflection as a net of rays on the film: what is under the pointer, and where its edge is.

use crate::plan::{Plan, Reflection};
use crate::trace::Path;

/// Thinner than this, in millimetres, a streak can not be hit.
const THINNEST: f64 = 0.3;

#[derive(Debug, Clone, Copy)]
struct Knot {
    at: [f64; 2],
    /// 1 = the glass or the iris cuts it here.
    edge: f64,
}

pub struct Net {
    pieces: Vec<[Knot; 3]>,
    /// How much of the front glass one piece stands for.
    piece: f64,
}

/// Twice the area.
fn twice([a, b, c]: [[f64; 2]; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
}

impl Net {
    /// `many` = pieces across and down.
    pub fn new(plan: &Plan, of: &Reflection, many: usize) -> Self {
        let shape = |at: [f64; 2]| plan.in_iris(at);
        let pair = [of.pair.0, of.pair.1].map(usize::from);
        let path = Path { lens: plan.lens, pair, iris: plan.iris, shape: &shape };
        let wide = |n: usize| of.widen[n].max(THINNEST / of.size[n].max(1e-3));
        let ([left, bottom, right, top], wide) = (of.from, [wide(0), wide(1)]);
        let [across, down] = [right - left, top - bottom].map(|n| n / many as f64);
        let knot = |n: usize| {
            let (i, j) = (n % (many + 1), n / (many + 1));
            let landed = path.follow([left + across * i as f64, bottom + down * j as f64], plan.way)?;
            let [x, y] = [0, 1].map(|n| of.middle[n] + (landed.at[n] - of.middle[n]) * wide[n]);
            Some(Knot { at: [x * plan.lens.squeeze, y], edge: landed.edge() })
        };
        let knots: Vec<_> = (0..(many + 1).pow(2)).map(knot).collect();
        let mut pieces = Vec::new();
        for (i, j) in (0..many * many).map(|n| (n % many, n / many)) {
            let (here, below) = (j * (many + 1) + i, (j + 1) * (many + 1) + i);
            for corners in [[here, here + 1, below], [here + 1, below + 1, below]] {
                let [Some(a), Some(b), Some(c)] = corners.map(|n| knots.get(n).copied().flatten()) else { continue };
                if [a, b, c].iter().any(|k| k.edge < 1.0) {
                    pieces.push([a, b, c]);
                }
            }
        }
        let more = wide[0] / of.widen[0] * wide[1] / of.widen[1];
        Self { pieces, piece: across * down / 2.0 * plan.lens.squeeze * more }
    }

    /// How much light it has gathered here, against what comes in. 0 = it is not here.
    pub fn gathered(&self, at: [f64; 2]) -> f64 {
        let mut sum = 0.0;
        for [a, b, c] in &self.pieces {
            let whole = twice([a.at, b.at, c.at]);
            if whole.abs() < 1e-9 {
                continue;
            }
            let (s, t) = (twice([a.at, at, c.at]) / whole, twice([a.at, b.at, at]) / whole);
            let edge = a.edge * (1.0 - s - t) + b.edge * s + c.edge * t;
            if s >= 0.0 && t >= 0.0 && s + t <= 1.0 && edge <= 1.0 {
                sum += self.piece / (whole.abs() / 2.0 + self.piece * 0.02);
            }
        }
        sum
    }

    /// Where the iris or the glass cuts it, as short lines.
    pub fn edge(&self) -> Vec<[[f64; 2]; 2]> {
        let cut = |a: &Knot, b: &Knot| {
            let part = (1.0 - a.edge) / (b.edge - a.edge);
            ((a.edge < 1.0) != (b.edge < 1.0)).then(|| [0, 1].map(|n| a.at[n] + (b.at[n] - a.at[n]) * part))
        };
        let line = |[a, b, c]: &[Knot; 3]| {
            let mut ends = [cut(a, b), cut(b, c), cut(c, a)].into_iter().flatten();
            Some([ends.next()?, ends.next()?])
        };
        self.pieces.iter().filter_map(line).collect()
    }
}
