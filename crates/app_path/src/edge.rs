use crate::contour::{is_straight, segments, to_point};
use app_project::content::Contour;
use kurbo::{Affine, ParamCurve, Point, Vec2};

/// A spot on the edge of a mask with soft points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgePoint {
    pub at: Point,
    /// From here to where the mask has faded out: straight away from the shape, as long as the edge is soft here.
    pub fade: Vec2,
}

/// The edge of a closed path whose points have a soft edge of their own; between two points it goes evenly from one to
/// the other. `None` when nothing about it is soft. The engine fades from the edge out along `fade`.
pub fn soft_edge(contour: &Contour, place: Affine) -> Option<Vec<EdgePoint>> {
    if !contour.closed || contour.points.len() < 3 || contour.points.iter().all(|p| p.feather <= 0.0) {
        return None;
    }
    let scale = place.determinant().abs().sqrt();
    let next = contour.points.iter().cycle().skip(1);
    let mut spots: Vec<(Point, f64)> = Vec::new();
    for ((side, a), b) in segments(contour).zip(&contour.points).zip(next) {
        let pieces = match is_straight(&side) {
            true if a.feather == b.feather => 1,
            true => 12,
            false => 24,
        };
        for i in 0..pieces {
            let t = f64::from(i) / f64::from(pieces);
            let soft = a.feather + (b.feather - a.feather) * t * t * (3.0 - 2.0 * t);
            let at = if is_straight(&side) { to_point(a.at).lerp(to_point(b.at), t) } else { side.eval(t) };
            spots.push((place * at, soft * scale));
        }
    }
    let after = |i: usize| spots.get(i % spots.len()).map_or(Point::ZERO, |(p, _)| *p);
    let area: f64 = (0..spots.len()).map(|i| after(i).to_vec2().cross(after(i + 1).to_vec2())).sum();
    let out = |i: usize| {
        let along = after(i + 1) - after(i + spots.len() - 1);
        let away = Vec2::new(along.y, -along.x) * area.signum();
        if away.hypot() > 0.0 { away.normalize() } else { away }
    };
    Some(spots.iter().enumerate().map(|(i, (at, soft))| EdgePoint { at: *at, fade: out(i) * *soft }).collect())
}
