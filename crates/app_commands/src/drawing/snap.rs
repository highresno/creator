//! Ctrl while drawing: to the edges and the middle of the comp, and in line with other points.

use super::ToolShape;
use app_geom::Point;
use app_path::PointAt;
use app_project::Axis;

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
    lines: &[Vec<f64>; 2],
    others: &[ToolShape],
    skip: impl Fn(&ToolShape, PointAt) -> bool,
    guides: &mut Vec<GuideLine>,
) -> Point {
    let points = others.iter().flat_map(|s| s.points().filter(|(p, _)| !skip(s, *p)).map(|(_, at)| at));
    let points: Vec<Point> = points.collect();
    let closest = |side: usize, lines: &[f64], own: f64| {
        let lines = lines.iter().copied().chain(points.iter().filter_map(|p| p.get(side).copied()));
        let near = lines.filter(|l| (l - own).abs() <= REACH * pixel);
        near.min_by(|a, b| (a - own).abs().total_cmp(&(b - own).abs()))
    };
    let ([x, y], [standing, lying]) = (at, lines);
    let (to_x, to_y) = (closest(0, standing, x), closest(1, lying, y));
    guides.extend(to_x.map(GuideLine::X));
    guides.extend(to_y.map(GuideLine::Y));
    [to_x.unwrap_or(x), to_y.unwrap_or(y)]
}

impl crate::App {
    /// Along x and along y: the edges and the middle of the comp, and the ruler guides that are seen.
    pub(super) fn lines_to_snap(&self) -> [Vec<f64>; 2] {
        let Some(comp) = self.comp() else { return [Vec::new(), Vec::new()] };
        [Axis::X, Axis::Y].map(|axis| {
            let whole = f64::from(axis.of(comp.size));
            let guides = comp.ruler_guides.iter().filter(|g| self.session.view.ruler_guides && g.axis == axis);
            [0.0, whole / 2.0, whole].into_iter().chain(guides.map(|g| f64::from(g.at))).collect()
        })
    }

    /// The spot, or the line close to it when Ctrl is held.
    pub(super) fn snap_point(&self, pointer: &super::Pointer, guides: &mut Vec<GuideLine>) -> Point {
        if !pointer.held.ctrl {
            return pointer.at;
        }
        let others = self.holder().map(|h| self.tool_shapes(h)).unwrap_or_default();
        snapped(pointer.at, pointer.pixel, &self.lines_to_snap(), &others, |_, _| false, guides)
    }
}
