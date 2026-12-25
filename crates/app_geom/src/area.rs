//! Outlines as rings of straight pieces, and putting pieces together. Everything fills non-zero, as on screen.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::float::simplify::SimplifyShape;
use kurbo::{BezPath, PathEl, Point};

pub type Ring = Vec<[f64; 2]>;

/// Pieces that lie over each other become one outline. An edge that several share would else count several times where it
/// covers only a part of a texel.
pub fn one_area(pieces: &BezPath, tolerance: f64) -> BezPath {
    from_rings(rings(pieces, tolerance).simplify_shape(FillRule::NonZero).into_iter().flatten())
}

/// Further out nothing is a picture any more, and the library that combines areas gives up.
const FARTHEST: f64 = 1e9;

/// The lines of an outline as straight pieces.
pub fn rings(path: &BezPath, tolerance: f64) -> Vec<Ring> {
    let mut out: Vec<Ring> = Vec::new();
    kurbo::flatten(path.iter(), tolerance, |el| match el {
        PathEl::MoveTo(p) => out.push(vec![[p.x, p.y]]),
        PathEl::LineTo(p) => out.iter_mut().last().into_iter().for_each(|ring| ring.push([p.x, p.y])),
        _ => {}
    });
    // A number that is not one fails the comparison too.
    let is_fine = |ring: &Ring| ring.len() > 2 && ring.iter().flatten().all(|n| n.abs() < FARTHEST);
    out.retain(is_fine);
    out
}

pub fn from_rings(rings: impl Iterator<Item = Ring>) -> BezPath {
    let mut out = BezPath::new();
    for ring in rings {
        let mut points = ring.into_iter().map(|[x, y]| Point::new(x, y));
        let Some(first) = points.next() else { continue };
        out.move_to(first);
        points.for_each(|p| out.line_to(p));
        out.close_path();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    #[test]
    fn a_triangle_is_an_outline_too() {
        let mut path = BezPath::from_svg("M0 0 L10 0 L0 10 Z").unwrap();
        path.extend(kurbo::Rect::new(20.0, 0.0, 30.0, 10.0).path_elements(0.1));
        assert!((one_area(&path, 0.1).area().abs() - 150.0).abs() < 0.1);
    }
}
