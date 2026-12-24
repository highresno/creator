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

/// The way things go when one of their `sides` catches on a line of the comp. A way they do not go at all stays shut.
pub(super) fn caught(
    app: &crate::App,
    sides: &[Vec<f64>; 2],
    [x, y]: Point,
    pixel: f64,
    guides: &mut Vec<GuideLine>,
) -> Point {
    let [standing, lying] = app.lines_to_snap();
    let nearest = |sides: &[f64], lines: &[f64], by: f64| {
        let all = sides.iter().flat_map(|side| lines.iter().map(move |line| (line - side, *line)));
        let near = all.filter(|(to, _)| by != 0.0 && (to - by).abs() <= REACH * pixel);
        near.min_by(|a, b| (a.0 - by).abs().total_cmp(&(b.0 - by).abs()))
    };
    let (to_x, to_y) = (nearest(&sides[0], &standing, x), nearest(&sides[1], &lying, y));
    guides.extend(to_x.map(|(_, line)| GuideLine::X(line)));
    guides.extend(to_y.map(|(_, line)| GuideLine::Y(line)));
    [to_x.map_or(x, |(by, _)| by), to_y.map_or(y, |(by, _)| by)]
}
