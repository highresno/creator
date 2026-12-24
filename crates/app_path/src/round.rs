use crate::contour::{as_side, contour_outline, push_side, segments};
use crate::points::is_smooth;
use app_project::content::Contour;
use kurbo::{BezPath, CubicBez, ParamCurve, ParamCurveArclen, PathSeg, Point, Vec2};
use std::f64::consts::PI;

const ACCURATE: f64 = 1e-3;
/// Shorter than this is no side: a shape scaled to nothing, or two points on the same spot.
const NOTHING: f64 = 1e-6;

/// What is cut away at a corner: how far along both sides, and how long the handles of the arc are.
#[derive(Clone, Copy)]
struct Cut {
    away: f64,
    handle: f64,
}

/// Every sharp corner becomes a part of a circle that touches both sides. Where a side is too short, the two corners
/// share it.
pub fn rounded(contour: &Contour, radius: f64, out: &mut BezPath) {
    let (points, sides) = (contour.points.len(), segments(contour).map(as_side).collect::<Vec<_>>());
    if radius <= 0.0 || points < 3 {
        return contour_outline(contour, out);
    }
    let lengths: Vec<f64> = sides.iter().map(|s| s.arclen(ACCURATE)).collect();
    let cut_at = |i: usize| -> Option<Cut> {
        let i = i % points;
        let end = !contour.closed && (i == 0 || i == points - 1);
        if end || contour.points.get(i).is_none_or(is_smooth) {
            return None;
        }
        let into = (i + points - 1) % points;
        let shortest = lengths.get(into)?.min(*lengths.get(i)?);
        if shortest < NOTHING {
            return None;
        }
        cut(sides.get(into)?, sides.get(i)?, shortest, radius)
    };
    let mut start = None;
    for (i, side) in sides.iter().enumerate() {
        let (first, last) = (cut_at(i), cut_at(i + 1));
        let length = lengths.get(i).copied().unwrap_or_default();
        let from = first.map_or(0.0, |c| side.inv_arclen(c.away, ACCURATE));
        let to = last.map_or(1.0, |c| side.inv_arclen(length - c.away, ACCURATE));
        let left = side.subsegment(from..to.max(from));
        match (start, first) {
            (None, _) => {
                out.move_to(left.start());
                start = Some((left, first));
            }
            (_, Some(cut)) => arc(out, cut, &left),
            _ => {}
        }
        push_side(out, left);
    }
    if contour.closed {
        if let Some((side, Some(cut))) = start {
            arc(out, cut, &side);
        }
        out.close_path();
    }
}

/// From where the outline is now to the start of the next side.
fn arc(out: &mut BezPath, cut: Cut, next: &PathSeg) {
    let Some(PathEnd { at, along }) = path_end(out) else { return };
    out.curve_to(at + along * cut.handle, next.start() - leaves(next) * cut.handle, next.start());
}

struct PathEnd {
    at: Point,
    along: Vec2,
}

fn path_end(path: &BezPath) -> Option<PathEnd> {
    let last = path.segments().last()?;
    Some(PathEnd { at: last.end(), along: leaves(&last.reverse()) * -1.0 })
}

/// The direction a side starts in, length 1.
fn leaves(side: &PathSeg) -> Vec2 {
    let CubicBez { p0, p1, p2, p3 } = side.to_cubic();
    let way = [p1, p2, p3].into_iter().map(|p| p - p0).find(|v| v.hypot() > 1e-9);
    way.map_or(Vec2::ZERO, Vec2::normalize)
}

fn cut(before: &PathSeg, after: &PathSeg, shortest: f64, radius: f64) -> Option<Cut> {
    let (back, on) = (leaves(&before.reverse()), leaves(after));
    let angle = back.dot(on).clamp(-1.0, 1.0).acos();
    // As good as straight on, or a spike without room for a circle.
    if !(1e-3..=PI - 0.02).contains(&angle) {
        return None;
    }
    let half = (angle / 2.0).tan();
    let away = (radius / half).min(shortest / 2.0 * 0.999);
    Some(Cut { away, handle: 4.0 / 3.0 * ((PI - angle) / 4.0).tan() * away * half })
}
