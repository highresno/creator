//! Positions and matrices. x to the right, y down, angles clockwise in degrees, as on screen.

pub mod area;
pub mod draw;

pub type Point = [f64; 2];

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
}
