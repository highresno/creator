//! Ctrl while drawing: to the edges and the middle of the comp, and in line with other points.

use super::ToolShape;
use app_geom::Point;
use app_path::PointAt;

/// Closer than this it snaps, in pixels on the screen.
const REACH: f64 = 8.0;

/// A line through the whole comp, shown while something stands on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuideLine {
    /// Standing, at this x.
    X(f64),
    Y(f64),
}

/// `skip` = the points that are being moved.
pub(super) fn snapped(
    at: Point,
    pixel: f64,
    comp: [u32; 2],
    others: &[ToolShape],
    skip: impl Fn(&ToolShape, PointAt) -> bool,
    guides: &mut Vec<GuideLine>,
) -> Point {
    let points = others.iter().flat_map(|s| s.points().filter(|(p, _)| !skip(s, *p)).map(|(_, at)| at));
    let points: Vec<Point> = points.collect();
    let closest = |side: usize, whole: u32, own: f64| {
        let whole = f64::from(whole);
        let lines = [0.0, whole / 2.0, whole].into_iter().chain(points.iter().filter_map(|p| p.get(side).copied()));
        let near = lines.filter(|l| (l - own).abs() <= REACH * pixel);
        near.min_by(|a, b| (a - own).abs().total_cmp(&(b - own).abs()))
    };
    let ([x, y], [w, h]) = (at, comp);
    let (to_x, to_y) = (closest(0, w, x), closest(1, h, y));
    guides.extend(to_x.map(GuideLine::X));
    guides.extend(to_y.map(GuideLine::Y));
    [to_x.unwrap_or(x), to_y.unwrap_or(y)]
}

impl crate::App {
    /// The spot, or the line close to it when Ctrl is held.
    pub(super) fn snap_point(&self, pointer: &super::Pointer, guides: &mut Vec<GuideLine>) -> Point {
        let (true, Some(comp)) = (pointer.held.ctrl, self.comp()) else { return pointer.at };
        let others = self.holder().map(|h| self.tool_shapes(h)).unwrap_or_default();
        snapped(pointer.at, pointer.pixel, comp.size, &others, |_, _| false, guides)
    }
}
