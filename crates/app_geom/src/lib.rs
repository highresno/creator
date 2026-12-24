//! Positions and matrices. x to the right, y down, angles clockwise in degrees, as on screen.

pub mod area;
pub mod draw;
pub mod space;

pub type Point = [f64; 2];

/// One figure after the point, as the fields count.
pub fn tenths(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

/// How far a point is from a straight line that ends in `a` and `b`. For everything he takes hold of.
pub fn from_line([x, y]: Point, [ax, ay]: Point, [bx, by]: Point) -> f64 {
    let (dx, dy) = (bx - ax, by - ay);
    let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (x - ax - along * dx).hypot(y - ay - along * dy)
}

/// Nothing closer than this share of the distance where things have their own size is seen: it would be endlessly large.
pub const NEAREST: f64 = 0.02;

/// Moves flat things around, with perspective when a camera asks for it. Rows first; a point is a column (x, y, 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3(pub [[f64; 3]; 3]);

impl Mat3 {
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    pub fn moved([x, y]: Point) -> Self {
        Self([[1.0, 0.0, x], [0.0, 1.0, y], [0.0, 0.0, 1.0]])
    }

    pub fn scaled([x, y]: Point) -> Self {
        Self([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, 1.0]])
    }

    pub fn rotated(degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self([[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]])
    }

    /// First `inner`, then this.
    #[must_use]
    pub fn after(&self, inner: &Self) -> Self {
        let Self([a, b, c]) = self;
        let Self([x, y, z]) = inner;
        let row = |r: &[f64; 3]| {
            let [p, q, s] = *r;
            std::array::from_fn(|i| match (x.get(i), y.get(i), z.get(i)) {
                (Some(x), Some(y), Some(z)) => p * x + q * y + s * z,
                _ => 0.0,
            })
        };
        Self([row(a), row(b), row(c)])
    }

    pub fn point(&self, [x, y]: Point) -> Point {
        let Self([a, b, c]) = self;
        let row = |[p, q, s]: [f64; 3]| p * x + q * y + s;
        let w = row(*c);
        [row(*a) / w, row(*b) / w]
    }

    /// `None` when it squeezes everything flat, as with scale 0.
    pub fn inverse(&self) -> Option<Self> {
        let Self([[a, b, c], [d, e, f], [g, h, i]]) = *self;
        let (p, q, r) = (e * i - f * h, f * g - d * i, d * h - e * g);
        let size = a * p + b * q + c * r;
        if !size.is_finite() || size.abs() < 1e-12 {
            return None;
        }
        let rows =
            [[p, c * h - b * i, b * f - c * e], [q, a * i - c * g, c * d - a * f], [r, b * g - a * h, a * e - b * d]];
        Some(Self(rows.map(|row| row.map(|n| n / size))))
    }

    /// Where the corners of a picture of this size end up: top left, top right, bottom right, bottom left.
    pub fn corners(&self, [w, h]: [f64; 2]) -> [Point; 4] {
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|p| self.point(p))
    }

    /// How much it turns, and how much longer it makes x and y.
    pub fn turn_and_scale(&self) -> (f64, [f64; 2]) {
        let Self([[a, b, _], [c, d, _], _]) = *self;
        let x = a.hypot(c);
        let y = if x > 0.0 { (a * d - b * c) / x } else { b.hypot(d) };
        (c.atan2(a).to_degrees(), [x, y])
    }

    /// How far away a spot is, where 1 is as far as things are their own size. Without perspective always 1.
    pub fn depth(&self, [x, y]: Point) -> f64 {
        let Self([_, _, [g, h, i]]) = self;
        g * x + h * y + i
    }

    /// The outline of an area (left, top, right, bottom) as it is seen: cut where it goes past who looks. Empty = not seen.
    pub fn outline(&self, [left, top, right, bottom]: [f64; 4]) -> Vec<Point> {
        let around = [[left, top], [right, top], [right, bottom], [left, bottom]];
        cut(&around, |p| self.depth(p) - NEAREST).into_iter().map(|p| self.point(p)).collect()
    }

    /// How much larger x and y are at a spot. With perspective it is another number everywhere.
    pub fn scale_at(&self, at: Point) -> [f64; 2] {
        let ([x, y], w) = (self.point(at), self.depth(at));
        let Self([[a, b, _], [d, e, _], [g, h, _]]) = *self;
        [((a - x * g) / w).hypot((d - y * g) / w), ((b - x * h) / w).hypot((e - y * h) / w)]
    }

    /// It turns the picture around, so left and right change places: seen from behind, or grown by less than nothing.
    pub fn is_mirrored(&self) -> bool {
        let Self([[a, b, c], [d, e, f], [g, h, i]]) = *self;
        a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g) < 0.0
    }

    /// How much larger it makes a small square at a spot: the side of one as large as what comes out.
    pub fn grows_at(&self, at: Point) -> f64 {
        let Self([[a, b, c], [d, e, f], [g, h, i]]) = *self;
        let size = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        (size / self.depth(at).powi(3)).abs().sqrt()
    }

    /// What of it ends up inside a picture, in its own pixels: left, top, right, bottom. Nothing farther out than
    /// `wanted` is counted. `None` = nothing at all.
    pub fn seen_in(&self, [left, top, right, bottom]: [f64; 4], wanted: [f64; 4]) -> Option<[f64; 4]> {
        let Self([x, y, z]) = *self;
        let line = |[a, b, c]: [f64; 3], far: f64, sign: f64| {
            let [g, h, i] = z;
            move |[u, v]: Point| sign * ((a - far * g) * u + (b - far * h) * v + c - far * i)
        };
        let [l, t, r, b] = wanted;
        let mut seen = cut(&[[l, t], [r, t], [r, b], [l, b]], |p| self.depth(p) - NEAREST);
        for side in [line(x, left, 1.0), line(x, right, -1.0), line(y, top, 1.0), line(y, bottom, -1.0)] {
            seen = cut(&seen, side);
        }
        let first = seen.first().map(|[x, y]| [*x, *y, *x, *y])?;
        Some(seen.iter().fold(first, |[l, t, r, b], [x, y]| [l.min(*x), t.min(*y), r.max(*x), b.max(*y)]))
    }

    /// The most it makes anything in an area larger: how finely that has to be drawn. 0 = it is not seen.
    pub fn most_scale(&self, [left, top, right, bottom]: [f64; 4]) -> f64 {
        let around = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let seen = cut(&around, |p| self.depth(p) - NEAREST);
        seen.into_iter().flat_map(|p| self.scale_at(p)).fold(0.0, f64::max)
    }

    /// The same without perspective, for what can only be moved, turned and stretched.
    pub fn flat(&self) -> kurbo::Affine {
        let Self([[a, c, x], [b, d, y], _]) = *self;
        kurbo::Affine::new([a, b, c, d, x, y])
    }

    /// A move at a spot: how far it is on the other side.
    pub fn moves(&self, [x, y]: Point, [dx, dy]: Point) -> Point {
        let ([ax, ay], [bx, by]) = (self.point([x, y]), self.point([x + dx, y + dy]));
        [bx - ax, by - ay]
    }
}

/// The part of an outline without holes or dents where `side` is above 0.
pub fn cut(outline: &[Point], side: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut out = Vec::with_capacity(outline.len() + 1);
    let next = outline.iter().cycle().skip(1);
    for (&[ax, ay], &[bx, by]) in outline.iter().zip(next) {
        let (a, b) = (side([ax, ay]), side([bx, by]));
        if a >= 0.0 {
            out.push([ax, ay]);
        }
        if a * b < 0.0 {
            let part = a / (a - b);
            out.push([ax + (bx - ax) * part, ay + (by - ay) * part]);
        }
    }
    if out.len() > 2 { out } else { Vec::new() }
}

impl From<kurbo::Affine> for Mat3 {
    fn from(flat: kurbo::Affine) -> Self {
        let [a, b, c, d, x, y] = flat.as_coeffs();
        Self([[a, c, x], [b, d, y], [0.0, 0.0, 1.0]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: Point) {
        assert!((a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9, "{a:?} {b:?}");
    }

    #[test]
    fn a_quarter_turn_is_clockwise() {
        near(Mat3::rotated(90.0).point([1.0, 0.0]), [0.0, 1.0]);
    }

    #[test]
    fn the_inverse_takes_it_back() {
        let m = Mat3::moved([5.0, -3.0]).after(&Mat3::rotated(33.0)).after(&Mat3::scaled([2.0, -0.5]));
        near(m.inverse().unwrap().point(m.point([7.0, 11.0])), [7.0, 11.0]);
        assert_eq!(Mat3::scaled([0.0, 1.0]).inverse(), None);
        let (turn, scale) = m.turn_and_scale();
        near([turn, scale[0]], [33.0, 2.0]);
        assert!((scale[1] + 0.5).abs() < 1e-9);
        assert_eq!(Mat3::from(m.flat()), m);
        near(m.moves([9.0, 9.0], [1.0, 0.0]), Mat3::rotated(33.0).point([2.0, 0.0]));
    }

    #[test]
    fn perspective_is_cut_where_it_goes_past_who_looks() {
        // Twice as large for each 100 to the right, and past the eye at 100.
        let m = Mat3([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-0.01, 0.0, 1.0]]);
        near(m.scale_at([50.0, 0.0]), [4.0, 2.0]);
        assert_eq!(m.outline([0.0, 0.0, 50.0, 10.0]).len(), 4);
        let seen = m.outline([0.0, 0.0, 300.0, 10.0]);
        assert!(seen.iter().all(|[x, _]| (-1e-6..=98.0 / NEAREST + 1e-6).contains(x)), "{seen:?}");
        assert!(m.outline([200.0, 0.0, 300.0, 10.0]).is_empty());
        assert_eq!(m.most_scale([200.0, 0.0, 300.0, 10.0]), 0.0);
        near([m.grows_at([50.0, 0.0]), 0.0], [8f64.sqrt(), 0.0]);
        assert_eq!(m.seen_in([0.0, 0.0, 100.0, 50.0], [-900.0, -900.0, 900.0, 900.0]), Some([0.0, 0.0, 50.0, 50.0]));
        assert_eq!(Mat3::moved([5.0, 0.0]).seen_in([0.0, 0.0, 10.0, 10.0], [20.0, 0.0, 30.0, 9.0]), None);
        assert!((Mat3::rotated(33.0).most_scale([0.0, 0.0, 9.0, 9.0]) - 1.0).abs() < 1e-9);
    }
}
