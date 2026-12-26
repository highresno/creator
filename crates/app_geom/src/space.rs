//! Flat pictures that stand in space, and where they are seen from. x to the right, y down, z away from who looks, all in
//! pixels of the comp.

use crate::{Mat3, NEAREST, Point};

/// A place or a direction in space.
pub type Spot = [f64; 3];

/// The width of the film behind the lens, in millimetres. The focal length counts with it.
pub const FILM_WIDTH: f64 = 36.0;
/// The lens nothing is bent by: used when there is no camera, and what a new camera starts with.
pub const USUAL_FOCAL: f64 = 50.0;

pub fn dot(a: Spot, b: Spot) -> f64 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    ax * bx + ay * by + az * bz
}

fn cross([ax, ay, az]: Spot, [bx, by, bz]: Spot) -> Spot {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

fn plus([ax, ay, az]: Spot, [bx, by, bz]: Spot) -> Spot {
    [ax + bx, ay + by, az + bz]
}

fn times(a: Spot, n: f64) -> Spot {
    a.map(|v| v * n)
}

pub fn minus(a: Spot, b: Spot) -> Spot {
    plus(a, times(b, -1.0))
}

pub fn length(a: Spot) -> f64 {
    dot(a, a).sqrt()
}

/// As long as 1. `None` = it points nowhere.
fn unit(a: Spot) -> Option<Spot> {
    let long = length(a);
    (long > 1e-12 && long.is_finite()).then(|| times(a, 1.0 / long))
}

/// Moves things in space: where each axis ends up, and the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Space {
    pub x: Spot,
    pub y: Spot,
    pub z: Spot,
    pub at: Spot,
}

/// What `Space` is made of, as the fields show it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    pub position: Spot,
    /// 1 = as it is.
    pub scale: Spot,
    /// Degrees around x, y and z.
    pub turn: Spot,
}

impl Space {
    pub const IDENTITY: Self = Self { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0] };

    /// Turned around its own z first, as a flat layer is, then tilted around x, then turned around y.
    pub fn turned([x, y, z]: Spot) -> Self {
        let [(b, a), (s, c), (t, k)] = [x, y, z].map(|d| d.to_radians().sin_cos());
        let column = |x: f64, y: f64| [x * c + y * b * s, y * a, y * b * c - x * s];
        Self { x: column(k, t), y: column(-t, k), z: [a * s, -b, a * c], at: [0.0; 3] }
    }

    /// Scaled and turned around `anchor`, which ends up at the position.
    pub fn placed(parts: &Parts, anchor: Spot) -> Self {
        let ([sx, sy, sz], turn) = (parts.scale, Self::turned(parts.turn));
        let new = Self { x: times(turn.x, sx), y: times(turn.y, sy), z: times(turn.z, sz), at: [0.0; 3] };
        Self { at: minus(parts.position, new.direction(anchor)), ..new }
    }

    /// The same way, with axes that are 1 long and at right angles again.
    #[must_use]
    pub fn squared(&self) -> Self {
        let Some(z) = unit(self.z) else { return Self::IDENTITY };
        let Some(x) = unit(cross(self.y, z)) else { return Self::IDENTITY };
        Self { x, y: cross(z, x), z, at: self.at }
    }

    pub fn direction(&self, [x, y, z]: Spot) -> Spot {
        plus(plus(times(self.x, x), times(self.y, y)), times(self.z, z))
    }

    pub fn point(&self, at: Spot) -> Spot {
        plus(self.direction(at), self.at)
    }

    /// First `inner`, then this.
    #[must_use]
    pub fn after(&self, inner: &Self) -> Self {
        let [x, y, z] = [inner.x, inner.y, inner.z].map(|a| self.direction(a));
        Self { x, y, z, at: self.point(inner.at) }
    }

    /// `None` when it squeezes everything flat.
    pub fn inverse(&self) -> Option<Self> {
        let (a, b, c) = (cross(self.y, self.z), cross(self.z, self.x), cross(self.x, self.y));
        let size = dot(self.x, a);
        if !size.is_finite() || size.abs() < 1e-12 {
            return None;
        }
        let ([ax, ay, az], [bx, by, bz], [cx, cy, cz]) =
            (times(a, 1.0 / size), times(b, 1.0 / size), times(c, 1.0 / size));
        let back = Self { x: [ax, bx, cx], y: [ay, by, cy], z: [az, bz, cz], at: [0.0; 3] };
        Some(Self { at: times(back.direction(self.at), -1.0), ..back })
    }

    /// Straight away from the picture's side of it. `None` = it is squeezed to a line.
    pub fn facing(&self) -> Option<Spot> {
        unit(cross(self.x, self.y))
    }

    /// The numbers that make this around `anchor`. A turn can be written in many ways: the one nearest to `old` is
    /// taken, so nothing spins round for no reason.
    pub fn parts(&self, anchor: Spot, old: Spot) -> Parts {
        let axes = [self.x, self.y, self.z];
        let [sx, mut sy, sz] = axes.map(length);
        if dot(cross(self.x, self.y), self.z) < 0.0 {
            sy = -sy;
        }
        let near = |a: Spot, n: f64| if n.abs() > 1e-12 { times(a, 1.0 / n) } else { [0.0; 3] };
        let turn = angles([near(self.x, sx), near(self.y, sy), near(self.z, sz)], old);
        Parts { position: self.point(anchor), scale: [sx, sy, sz], turn }
    }
}

/// Degrees around x, y and z for axes that stand square on each other, nearest to `old`.
fn angles([right, down, away]: [Spot; 3], old: Spot) -> Spot {
    let ([_, ry, _], [_, dy, _], [ax, ay, az]) = (right, down, away);
    let x = (-ay).clamp(-1.0, 1.0).asin();
    let (y, z) = if ax.hypot(az) > 1e-6 {
        (ax.atan2(az), ry.atan2(dy))
    } else {
        // Tilted straight up or down, the other two turn the same way: y stays as it was.
        let [_, old_y, _] = old;
        let flat = Space::turned([x.to_degrees(), old_y, 0.0]);
        (old_y.to_radians(), dot(right, flat.y).atan2(dot(right, flat.x)))
    };
    let near = |turn: Spot| {
        let mut out = turn;
        out.iter_mut().zip(old).for_each(|(n, old)| *n += ((old - *n) / 360.0).round() * 360.0);
        out
    };
    let [x, y, z] = [x, y, z].map(f64::to_degrees);
    let (one, other) = (near([x, y, z]), near([180.0 - x, y + 180.0, z + 180.0]));
    let far = |turn: Spot| turn.iter().zip(old).map(|(a, b)| (a - b).abs()).sum::<f64>();
    if far(one) <= far(other) + 1e-6 { one } else { other }
}

impl From<&Mat3> for Space {
    /// Something flat, lying in the picture.
    fn from(flat: &Mat3) -> Self {
        let [[a, c, x], [b, d, y], _] = flat.0;
        Self { x: [a, b, 0.0], y: [c, d, 0.0], z: [0.0, 0.0, 1.0], at: [x, y, 0.0] }
    }
}

/// From where space is looked at, and through which lens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub at: Spot,
    /// What is to the right, down and straight ahead for who looks. Each as long as 1, square on each other.
    right: Spot,
    down: Spot,
    ahead: Spot,
    /// How far away a thing is seen in its own size.
    pub distance: f64,
    /// The middle of the picture.
    pub middle: Point,
}

impl View {
    /// How far away a thing is its own size, through a lens on a comp this wide.
    pub fn distance_for(focal: f64, width: f64) -> f64 {
        width * focal.max(1.0) / FILM_WIDTH
    }

    /// Straight in front of the comp: what lies at depth 0 is exactly where it is without any of this.
    pub fn still(size: [f64; 2]) -> Self {
        let ([w, h], distance) = (size, Self::distance_for(USUAL_FOCAL, size[0]));
        Self::from_place(&Space { at: [w / 2.0, h / 2.0, -distance], ..Space::IDENTITY }, distance, size)
    }

    /// From a place that looks along its z. Its scale does not bend the lens.
    pub fn from_place(place: &Space, distance: f64, [w, h]: [f64; 2]) -> Self {
        let ahead = unit(place.z).unwrap_or(Space::IDENTITY.z);
        let right = unit(cross(place.y, ahead)).unwrap_or(Space::IDENTITY.x);
        let down = cross(ahead, right);
        Self { at: place.at, right, down, ahead, distance, middle: [w / 2.0, h / 2.0] }
    }

    /// The angles that look from one spot at another, upright, then rolled so many degrees.
    pub fn aimed(from: Spot, to: Spot, roll: f64) -> Option<Spot> {
        let [x, y, z] = unit(minus(to, from))?;
        Some([(-y).clamp(-1.0, 1.0).asin().to_degrees(), x.atan2(z).to_degrees(), roll])
    }

    /// Where who looks stands, as a thing in space.
    pub fn place(&self) -> Space {
        Space { x: self.right, y: self.down, z: self.ahead, at: self.at }
    }

    /// To the right, down and away, seen from here.
    pub fn from_here(&self, spot: Spot) -> Spot {
        self.along(minus(spot, self.at))
    }

    fn along(&self, way: Spot) -> Spot {
        [dot(self.right, way), dot(self.down, way), dot(self.ahead, way)]
    }

    /// How far ahead a spot is. Not above 0 = beside or behind who looks.
    pub fn depth(&self, spot: Spot) -> f64 {
        dot(self.ahead, minus(spot, self.at))
    }

    /// How something that goes a little way from a spot is seen, in the size things have there: to the right, down, and
    /// away along the line from who looks to the spot. Nothing is left of the first two when it goes straight along that.
    pub fn near(&self, spot: Spot, way: Spot) -> Spot {
        let ([x, y, away], [right, down, ahead]) = (self.from_here(spot), self.along(way));
        let sight = unit([x, y, away]).unwrap_or(Space::IDENTITY.z);
        [right - x / away * ahead, down - y / away * ahead, dot([right, down, ahead], sight)]
    }

    /// Where a spot is in the picture. `None` = behind who looks, or too close to be seen.
    pub fn project(&self, spot: Spot) -> Option<Point> {
        let ([x, y, away], [mx, my]) = (self.from_here(spot), self.middle);
        let w = away / self.distance;
        (w >= NEAREST).then(|| [mx + x / w, my + y / w])
    }

    /// From the flat picture on something in space to the picture that is seen. What stands square in front of the view
    /// has no perspective, so it is drawn as crisp as if it was flat.
    pub fn matrix(&self, thing: &Space) -> Mat3 {
        let ([mx, my], d) = (self.middle, self.distance);
        let columns = [self.along(thing.x), self.along(thing.y), self.from_here(thing.at)].map(|[x, y, away]| {
            let w = away / d;
            [mx * w + x, my * w + y, w]
        });
        let [[a, d, g], [b, e, h], [c, f, i]] = columns;
        let most = [a, b, d, e].iter().fold(0.0, |most: f64, n| most.max(n.abs()));
        // So little depth that it is less than a thousandth of a pixel across the widest picture.
        if g.abs().max(h.abs()) <= most * 1e-14 && i >= NEAREST {
            return Mat3([[a / i, b / i, c / i], [d / i, e / i, f / i], [0.0, 0.0, 1.0]]);
        }
        Mat3([[a, b, c], [d, e, f], [g, h, i]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f64; 2] = [1000.0, 500.0];

    fn near(a: &[f64], b: &[f64]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6), "{a:?} {b:?}");
    }

    fn odd() -> Space {
        let parts = Parts { position: [420.0, 200.0, 150.0], scale: [1.3, -0.7, 2.0], turn: [30.0, -40.0, 25.0] };
        Space::placed(&parts, [150.0, 100.0, 10.0])
    }

    #[test]
    fn what_lies_at_depth_0_is_where_it_was() {
        let flat = Mat3::moved([5.0, -3.0]).after(&Mat3::rotated(33.0)).after(&Mat3::scaled([2.0, 0.5]));
        let seen = View::still(SIZE).matrix(&Space::from(&flat));
        assert_eq!(seen.0[2], [0.0, 0.0, 1.0], "no perspective");
        near(&seen.point([70.0, 11.0]), &flat.point([70.0, 11.0]));
    }

    #[test]
    fn twice_as_far_away_is_half_as_large() {
        let view = View::still(SIZE);
        let back = Space { at: [0.0, 0.0, view.distance], ..Space::IDENTITY };
        near(&view.matrix(&back).point([100.0, 250.0]), &[300.0, 250.0]);
        near(&view.project([100.0, 250.0, view.distance]).unwrap(), &[300.0, 250.0]);
        assert_eq!(view.project([500.0, 250.0, -view.distance * 1.5]), None, "behind");
    }

    #[test]
    fn turned_to_the_right_its_right_side_comes_nearer() {
        let view = View::still(SIZE);
        let parts = Parts { position: [500.0, 250.0, 0.0], scale: [1.0; 3], turn: [0.0, 60.0, 0.0] };
        let place = Space::placed(&parts, [150.0, 100.0, 0.0]);
        assert!(view.depth(place.point([300.0, 100.0, 0.0])) < view.depth(place.point([0.0, 100.0, 0.0])));
        near(&place.point([150.0, 100.0, 0.0]), &[500.0, 250.0, 0.0]);
        for spot in [[0.0, 0.0], [300.0, 200.0], [40.0, 60.0]] {
            let [x, y] = spot;
            near(&view.matrix(&place).point(spot), &view.project(place.point([x, y, 0.0])).unwrap());
        }
    }

    #[test]
    fn the_inverse_and_the_numbers_take_it_back() {
        let place = odd();
        near(&place.inverse().unwrap().point(place.point([7.0, 11.0, 13.0])), &[7.0, 11.0, 13.0]);
        assert_eq!(Space { x: [0.0; 3], ..place }.inverse(), None);
        for old in [[30.0, -40.0, 25.0], [0.0; 3], [400.0, -300.0, 700.0], [150.0, 140.0, 205.0]] {
            let parts = place.parts([150.0, 100.0, 10.0], old);
            let again = Space::placed(&parts, [150.0, 100.0, 10.0]);
            for (a, b) in [(again.x, place.x), (again.y, place.y), (again.z, place.z), (again.at, place.at)] {
                near(&a, &b);
            }
        }
        near(&place.parts([150.0, 100.0, 10.0], [390.0, -40.0, 25.0]).turn, &[390.0, -40.0, 25.0]);
        let up = Space::turned([90.0, 20.0, 15.0]);
        near(&up.parts([0.0; 3], [80.0, 20.0, 0.0]).turn, &[90.0, 20.0, 15.0]);
    }

    #[test]
    fn a_view_that_is_aimed_has_it_in_the_middle() {
        let (from, to) = ([1500.0, -300.0, -900.0], [420.0, 200.0, 150.0]);
        let turn = View::aimed(from, to, 12.0).unwrap();
        let view = View::from_place(&Space { at: from, ..Space::turned(turn) }, 1400.0, SIZE);
        near(&view.project(to).unwrap(), &[500.0, 250.0]);
        assert_eq!(View::aimed(from, from, 0.0), None);
        near(&view.place().x, &Space::turned(turn).x);
    }
}
