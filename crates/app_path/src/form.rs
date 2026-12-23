//! Outlines made from numbers, around 0, 0.

use app_project::content::{Contour, PathPoint};
use std::f64::consts::{FRAC_PI_2, TAU};

/// How long a handle is, for a quarter of a circle with radius 1.
const QUARTER: f64 = 0.552_284_749_8;

fn corner(x: f64, y: f64) -> PathPoint {
    PathPoint { at: [x, y], ..PathPoint::default() }
}

pub fn rectangle([w, h]: [f64; 2]) -> Contour {
    let (x, y) = (w / 2.0, h / 2.0);
    Contour { closed: true, points: vec![corner(-x, -y), corner(x, -y), corner(x, y), corner(-x, y)] }
}

/// Four points, from the top, clockwise.
pub fn ellipse([w, h]: [f64; 2]) -> Contour {
    let (x, y) = (w / 2.0, h / 2.0);
    let smooth = |at, [dx, dy]: [f64; 2]| PathPoint { at, before: [-dx, -dy], after: [dx, dy], feather: 0.0 };
    let (kx, ky) = (x * QUARTER, y * QUARTER);
    let points = vec![
        smooth([0.0, -y], [kx, 0.0]),
        smooth([x, 0.0], [0.0, ky]),
        smooth([0.0, y], [-kx, 0.0]),
        smooth([-x, 0.0], [0.0, -ky]),
    ];
    Contour { closed: true, points }
}

/// One corner straight up.
pub fn polygon(size: [f64; 2], corners: usize) -> Contour {
    around(size, corners.max(3), |_| 1.0)
}

/// `inner` = how far out the inner corners are, 0..1.
pub fn star(size: [f64; 2], tips: usize, inner: f64) -> Contour {
    around(size, tips.max(3) * 2, |i| if i % 2 == 1 { inner } else { 1.0 })
}

fn around([w, h]: [f64; 2], count: usize, reach: impl Fn(usize) -> f64) -> Contour {
    let point = |i: usize| {
        let (sin, cos) = (i as f64 / count as f64 * TAU - FRAC_PI_2).sin_cos();
        corner(cos * w / 2.0 * reach(i), sin * h / 2.0 * reach(i))
    };
    Contour { closed: true, points: (0..count).map(point).collect() }
}
