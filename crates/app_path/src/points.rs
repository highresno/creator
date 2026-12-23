//! Finding and changing points. A path is never changed in place: every function gives a new one, so undo and keyframes
//! keep the old one. Changes that add or take away points go through `change_points`, which does them in every keyframe.

use crate::contour::{SAME, is_straight, moved_point, pair, segment, segment_count, segments, to_point, vec2, xy};
use app_geom::Mat3;
use app_project::content::{Contour, Path, PathPoint};
use kurbo::{Affine, ParamCurve, Point, Vec2};
use std::collections::BTreeSet;

/// Which point, or which side: the one that starts there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PointAt {
    pub contour: usize,
    pub point: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Point,
    /// The handle towards the point before.
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointHit {
    pub at: PointAt,
    pub part: Part,
}

/// The spot on a path that is closest to something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Near {
    pub side: PointAt,
    /// 0..1 along that side.
    pub t: f64,
    /// In the path's own pixels.
    pub at: [f64; 2],
    /// In the pixels that were asked in.
    pub distance: f64,
}

fn length(v: [f64; 2]) -> f64 {
    vec2(v).hypot()
}

/// Both handles lie on one line through the point.
pub fn is_smooth(point: &PathPoint) -> bool {
    let (a, b) = (vec2(point.before), vec2(point.after));
    let both = a.hypot() * b.hypot();
    a.hypot() > SAME && b.hypot() > SAME && a.cross(b).abs() < 1e-3 * both && a.dot(b) < 0.0
}

/// It has no handles.
pub fn is_corner(point: &PathPoint) -> bool {
    length(point.before) < SAME && length(point.after) < SAME
}

fn point_of(path: &Path, at: PointAt) -> Option<&PathPoint> {
    path.contours.get(at.contour)?.points.get(at.point)
}

fn with(path: &Path, contour: usize, change: impl FnOnce(&Contour) -> Contour) -> Path {
    let mut path = path.clone();
    if let Some(c) = path.contours.get_mut(contour) {
        *c = change(c);
    }
    path
}

fn with_point(path: &Path, at: PointAt, change: impl FnOnce(&mut PathPoint)) -> Path {
    let mut path = path.clone();
    if let Some(p) = path.contours.get_mut(at.contour).and_then(|c| c.points.get_mut(at.point)) {
        change(p);
    }
    path
}

/// What the pointer is on. `to_screen` takes the path to where `pointer` and `reach` are counted. The handles of
/// `picked` points can be reached, and they come before the points.
pub fn point_at(
    path: &Path,
    picked: &BTreeSet<PointAt>,
    to_screen: &Mat3,
    pointer: [f64; 2],
    reach: f64,
) -> Option<PointHit> {
    let hits = |spot: Point| to_point(to_screen.point(xy(spot))).distance(to_point(pointer)) <= reach;
    for &at in picked {
        let Some(p) = point_of(path, at) else { continue };
        for (part, handle) in [(Part::After, p.after), (Part::Before, p.before)] {
            if length(handle) > SAME && hits(to_point(p.at) + vec2(handle)) {
                return Some(PointHit { at, part });
            }
        }
    }
    let mut all =
        path.contours.iter().enumerate().flat_map(|(contour, c)| {
            c.points.iter().enumerate().map(move |(point, p)| (PointAt { contour, point }, p))
        });
    let under = all.rfind(|(_, p)| hits(to_point(p.at)));
    under.map(|(at, _)| PointHit { at, part: Part::Point })
}

/// The closest spot on the path, as seen on screen.
pub fn nearest(path: &Path, to_screen: &Mat3, pointer: [f64; 2]) -> Option<Near> {
    const LOOKS: u32 = 24;
    let mut best: Option<Near> = None;
    for (contour, c) in path.contours.iter().enumerate() {
        for (point, side) in segments(c).enumerate() {
            let look = |t: f64| {
                let at = xy(side.eval(t));
                let distance = to_point(to_screen.point(at)).distance(to_point(pointer));
                Near { side: PointAt { contour, point }, t, at, distance }
            };
            let looks = (0..=LOOKS).map(|i| look(f64::from(i) / f64::from(LOOKS)));
            let Some(mut here) = looks.min_by(|a, b| a.distance.total_cmp(&b.distance)) else { continue };
            let mut step = 0.5 / f64::from(LOOKS);
            while step > 1e-6 {
                let sides = [here.t - step, here.t + step].into_iter().filter(|t| (0.0..=1.0).contains(t)).map(look);
                match sides.min_by(|a, b| a.distance.total_cmp(&b.distance)).filter(|n| n.distance < here.distance) {
                    Some(closer) => here = closer,
                    None => step /= 2.0,
                }
            }
            if best.is_none_or(|b| here.distance < b.distance) {
                best = Some(here);
            }
        }
    }
    best
}

/// A new point on a side, at `t` 0..1. The curve keeps its form. The new point comes after the side's first one.
pub fn insert(path: &Path, side: PointAt, t: f64) -> Path {
    with(path, side.contour, |c| {
        let Some(curve) = segment(c, side.point) else { return c.clone() };
        let (first, second) = (curve.subsegment(0.0..t), curve.subsegment(t..1.0));
        let (mut points, next) = (c.points.clone(), (side.point + 1) % c.points.len());
        let mut feather = [0.0; 2];
        if let Some(p) = points.get_mut(side.point) {
            p.after = pair(first.p1 - first.p0);
            feather[0] = p.feather;
        }
        if let Some(p) = points.get_mut(next) {
            p.before = pair(second.p2 - second.p3);
            feather[1] = p.feather;
        }
        let new = PathPoint {
            at: xy(first.p3),
            before: pair(first.p2 - first.p3),
            after: pair(second.p1 - second.p0),
            feather: feather[0] + (feather[1] - feather[0]) * t,
        };
        points.insert(side.point + 1, new);
        Contour { closed: c.closed, points }
    })
}

/// Takes points away. A line with less than two left is gone; a path without lines means that the shape can go.
pub fn remove(path: &Path, gone: &BTreeSet<PointAt>) -> Path {
    let left = path.contours.iter().enumerate().filter_map(|(contour, c)| {
        let stays = |point: usize| !gone.contains(&PointAt { contour, point });
        let points: Vec<_> = c.points.iter().enumerate().filter(|(i, _)| stays(*i)).map(|(_, p)| *p).collect();
        let closed = c.closed && points.len() > 2;
        (points.len() > 1).then_some(Contour { closed, points })
    });
    Path { contours: left.collect() }
}

/// Moves, turns or stretches the picked points, handles included.
pub fn move_points(path: &Path, picked: &BTreeSet<PointAt>, by: &Affine) -> Path {
    picked.iter().fold(path.clone(), |path, at| with_point(&path, *at, |p| *p = moved_point(p, by)))
}

/// Puts the end of a handle somewhere, counted from its point. With `follow` the other handle turns along and keeps its
/// length, as a smooth point does.
pub fn set_handle(path: &Path, at: PointAt, part: Part, to: [f64; 2], follow: bool) -> Path {
    with_point(path, at, |p| {
        let (handle, other) = match part {
            Part::Point => return,
            Part::Before => (&mut p.before, &mut p.after),
            Part::After => (&mut p.after, &mut p.before),
        };
        *handle = to;
        if follow && length(to) > 0.0 {
            *other = pair(vec2(to).normalize() * -length(*other));
        }
    })
}

/// Handles along the line between its neighbours.
pub fn make_smooth(path: &Path, at: PointAt) -> Path {
    let Some(contour) = path.contours.get(at.contour) else { return path.clone() };
    let (count, Some(point)) = (contour.points.len(), contour.points.get(at.point)) else { return path.clone() };
    let here = to_point(point.at);
    let place = |i: usize| contour.points.get(i % count).map_or(here, |p| to_point(p.at));
    let before = if contour.closed || at.point > 0 { place(at.point + count - 1) } else { here };
    let after = if contour.closed || at.point + 1 < count { place(at.point + 1) } else { here };
    let along = after - before;
    let along = if along.hypot() > SAME { along.normalize() } else { Vec2::ZERO };
    with_point(path, at, |p| {
        p.before = pair(along * -(here.distance(before) / 3.0));
        p.after = pair(along * (here.distance(after) / 3.0));
    })
}

/// A corner becomes smooth, anything else a corner.
pub fn flip(path: &Path, at: PointAt) -> Path {
    if point_of(path, at).is_some_and(is_corner) {
        return make_smooth(path, at);
    }
    with_point(path, at, |p| (p.before, p.after) = ([0.0; 2], [0.0; 2]))
}

/// Drags a side by the spot at `t`. A straight one moves with both its ends, a curve bends so the spot follows.
pub fn bend(path: &Path, side: PointAt, t: f64, by: [f64; 2]) -> Path {
    let Some(contour) = path.contours.get(side.contour) else { return path.clone() };
    let Some(curve) = segment(contour, side.point) else { return path.clone() };
    let next = PointAt { point: (side.point + 1) % contour.points.len(), ..side };
    if is_straight(&curve) {
        return move_points(path, &BTreeSet::from([side, next]), &Affine::translate(vec2(by)));
    }
    // Which of the two handles does most of it depends on how close the spot is to each end.
    let t = t.clamp(0.05, 0.95);
    let half = |t: f64| ((6.0 * t - 1.0) / 2.0).max(0.0).powi(3) / 2.0;
    let second = match t {
        t if t < 1.0 / 6.0 => 0.0,
        t if t <= 0.5 => half(t),
        t if t < 5.0 / 6.0 => 1.0 - half(1.0 - t),
        _ => 1.0,
    };
    let first = (1.0 - second) / (3.0 * t * (1.0 - t) * (1.0 - t));
    let second = second / (3.0 * t * t * (1.0 - t));
    let moved = with_point(path, side, |p| p.after = pair(vec2(p.after) + vec2(by) * first));
    with_point(&moved, next, |p| p.before = pair(vec2(p.before) + vec2(by) * second))
}

/// The same line, drawn from the other end.
pub fn reverse(path: &Path) -> Path {
    let turned = |p: &PathPoint| PathPoint { before: p.after, after: p.before, ..*p };
    let contours = path.contours.iter();
    let back = |c: &Contour| Contour { closed: c.closed, points: c.points.iter().rev().map(turned).collect() };
    Path { contours: contours.map(back).collect() }
}

/// Joins the ends of every line, or opens it again.
pub fn set_closed(path: &Path, closed: bool) -> Path {
    let set = |c: &Contour| Contour { closed: closed && segment_count(c) > 0, points: c.points.clone() };
    Path { contours: path.contours.iter().map(set).collect() }
}
