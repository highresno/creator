//! The handles around what is picked. What is not drawn can not be grabbed: `Fit` decides both.

use super::lines::{DASH, Line, box_points, dashes, ring};
use super::stage::Stage;
use super::transform::{Action, Handle, Kind};
use app_commands::places::Held;
use app_geom::Point;
use app_ui_kit::cursors;
use app_ui_kit::paint::{arc, frame, text, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Color32, Context, Id, Order, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};

const CORNER_REACH: f32 = 7.0;
const SIDE_REACH: f32 = 5.0;
/// Under this only a thin frame is drawn, a little outside the layer and never smaller than `FRAME`.
const TINY: f32 = 24.0;
const FRAME: f32 = 16.0;
const FRAME_ROOM: f32 = 3.0;
const PILL: Vec2 = Vec2::new(18.0, 6.0);
const SWEEP: f32 = 96.0;
/// The arrows of the anchor while something is moved, and where they begin.
const ARROW: f32 = 26.0;
const ARROW_FROM: f32 = 7.0;
const ARROW_HEAD: f32 = 5.0;
const HEAD_TURN: f32 = 2.6;
/// The box with the numbers, from the pointer.
const NUMBERS_AT: Vec2 = Vec2::new(18.0, 18.0);
const NUMBERS_HEIGHT: f32 = 22.0;
const NUMBERS_ROOM: f32 = 7.0;
const CHANGE: char = '\u{394}';
const CHANGE_WIDTH: f32 = 9.0;

/// How much there is room for: a small layer must not turn into a clump of handles.
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    corners: [Pos2; 4],
    sides: [f32; 4],
    size: f32,
}

/// From 0 to 1 between two sizes.
fn ramp(n: f32, from: f32, to: f32) -> f32 {
    ((n - from) / (to - from)).clamp(0.0, 1.0)
}

fn at<T: Copy + Default>(all: &[T; 4], i: usize) -> T {
    all.get(i % 4).copied().unwrap_or_default()
}

impl Fit {
    pub fn new(corners: [Pos2; 4]) -> Self {
        let sides = std::array::from_fn(|i| at(&corners, i).distance(at(&corners, i + 1)));
        let (w, h) = (at(&sides, 0).max(at(&sides, 2)), at(&sides, 1).max(at(&sides, 3)));
        // A long thin box still has room along its length.
        Self { corners, sides, size: w.min(h).max((w.max(h) * 0.4).min(64.0)) }
    }

    pub fn is_tiny(&self) -> bool {
        self.size < TINY
    }

    /// The frame around something tiny.
    pub fn frame(&self) -> Rect {
        let around = Rect::from_points(&self.corners);
        let size = (around.size() + Vec2::splat(2.0 * FRAME_ROOM)).max(Vec2::splat(FRAME));
        Rect::from_center_size(around.center(), size)
    }

    /// How clearly the mark on a side is seen; 0 = it is not there.
    fn side(&self, i: usize) -> f32 {
        ramp(at(&self.sides, i), 56.0, 80.0) * ramp(at(&self.sides, i + 1), 8.0, 20.0)
    }

    fn arm(&self, i: usize) -> f32 {
        (at(&self.sides, i) * 0.22).min(11.0)
    }

    fn wide(&self) -> f32 {
        1.75 + 1.75 * ramp(self.size, 24.0, 64.0)
    }

    fn ring(&self) -> f32 {
        3.0 + 2.0 * ramp(self.size, 24.0, 64.0)
    }
}

/// `pointer`, and whether Alt is held: only then is the anchor there to grab, and it wins over a handle under it.
pub fn under(stage: &Stage, held: &Held, pointer: Pos2, alt: bool) -> Option<Kind> {
    let fit = Fit::new(held.corners().map(|p| stage.to_screen(p)));
    if fit.is_tiny() || !fit.size.is_finite() {
        return None;
    }
    if alt && held.has_anchor && stage.to_screen(held.pivot()).distance(pointer) <= (fit.size * 0.25).min(12.0) {
        return Some(Kind::Anchor);
    }
    let corner = (0..4).find(|i| at(&fit.corners, *i).distance(pointer) <= CORNER_REACH);
    if let Some(corner) = corner {
        return Some(Kind::Scale(Some(Handle::Corner(corner))));
    }
    // The whole side can be grabbed, the mark only shows it.
    let side = (0..4).find(|i| {
        let (a, b) = (at(&fit.corners, *i), at(&fit.corners, i + 1));
        fit.side(*i) > 0.0 && from_line(pointer, a, b) <= SIDE_REACH
    });
    if let Some(side) = side {
        return Some(Kind::Scale(Some(Handle::Side(side))));
    }
    let [x0, y0, x1, y1] = held.bounds;
    let inside = held.matrix.inverse().is_some_and(|m| {
        let [x, y] = m.point(stage.to_comp(pointer));
        (x0..x1).contains(&x) && (y0..y1).contains(&y)
    });
    let outside = || fit.corners.iter().any(|c| c.distance(pointer) <= (fit.size * 0.5).min(24.0));
    (!inside && outside()).then_some(Kind::Turn)
}

fn from_line(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let part = ((p - a).dot(along) / along.length_sq().max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
    p.distance(a + along * part)
}

/// The sign of the pointer over a handle: which way it goes, seen from the middle of the layer.
pub fn cursor(ctx: &Context, stage: &Stage, held: &Held, kind: Kind, pointer: Pos2) {
    let middle = |[x0, y0, x1, y1]: [f64; 4]| held.matrix.point([f64::midpoint(x0, x1), f64::midpoint(y0, y1)]);
    let middle = stage.to_screen(middle(held.bounds));
    let angle = |to: Pos2| f64::from((to - middle).angle().to_degrees());
    let place = |handle: Handle| stage.to_screen(held.matrix.point(handle.place(held.bounds)));
    match kind {
        Kind::Scale(Some(handle)) => cursors::scale(ctx, cursors::Along::from_angle(angle(place(handle)))),
        Kind::Turn => {
            let corner = (0..4).map(|i| place(Handle::Corner(i)));
            let nearest = corner.min_by(|a, b| a.distance(pointer).total_cmp(&b.distance(pointer)));
            cursors::turn(ctx, angle(nearest.unwrap_or(pointer)));
        }
        _ => {}
    }
}

pub struct Gizmo<'a> {
    pub stage: &'a Stage,
    /// As it is now.
    pub held: &'a Held,
    /// What the pointer is over.
    pub hot: Option<Kind>,
    pub action: Option<&'a Action>,
}

impl Gizmo<'_> {
    fn screen(&self, points: &[Point]) -> Vec<Pos2> {
        points.iter().map(|p| self.stage.to_screen(*p)).collect()
    }

    pub fn draw(&self, painter: &Painter) {
        let (stage, corners) = (self.stage, self.held.corners().map(|p| self.stage.to_screen(p)));
        if !corners.iter().all(|c| c.is_finite()) {
            return;
        }
        let kind = self.action.map(|a| a.kind);
        if let Some(action) = self.action {
            ghost(painter, &self.screen(&action.held.corners()));
        }
        let fit = Fit::new(corners);
        if fit.is_tiny() && matches!(kind, None | Some(Kind::Move)) {
            tiny_frame(painter, stage, &fit, tokens::ACCENT);
            return;
        }
        Line::new(1.0, tokens::ACCENT).edge(1.5).closed(painter, &corners.map(|p| stage.sharp(p)));
        if !matches!(kind, Some(Kind::Move | Kind::Anchor)) {
            self.handles(painter, &fit);
        }
        if let Some(action) = self.action.filter(|a| a.kind == Kind::Turn) {
            self.sweep(painter, action);
        }
        if let Some(action) = self.action.filter(|a| a.kind == Kind::Anchor) {
            for catch in action.catches() {
                let center = stage.to_screen(self.held.matrix.point(catch));
                painter.circle(center, 2.5, tokens::HALO, Stroke::new(tokens::HAIRLINE, tokens::ACCENT));
            }
        }
        if self.held.has_anchor {
            self.anchor(painter, &fit);
        }
    }

    fn is_hot(&self, handle: Handle) -> bool {
        self.action.map(|a| a.kind).or(self.hot) == Some(Kind::Scale(Some(handle)))
    }

    fn handles(&self, painter: &Painter, fit: &Fit) {
        for i in 0..4 {
            let (from, to, hot) = (at(&fit.corners, i), at(&fit.corners, i + 1), self.is_hot(Handle::Side(i)));
            let seen = if hot { 1.0 } else { fit.side(i) };
            if seen > 0.0 {
                let (along, middle) = ((to - from).normalized() * (PILL.x - PILL.y) / 2.0, from.lerp(to, 0.5));
                let color = if hot { tokens::OVERLAY_LINE } else { tokens::ACCENT };
                for (more, color) in [(1.0, tokens::HALO), (0.0, color)] {
                    pill(painter, [middle - along, middle + along], PILL.y / 2.0 + more, tokens::faded(color, seen));
                }
            }
        }
        for i in 0..4 {
            let corner = at(&fit.corners, i);
            let arm = |to: usize, long: f32| corner + (at(&fit.corners, to) - corner).normalized() * long;
            let points = [arm(i + 1, fit.arm(i)), corner, arm(i + 3, fit.arm(i + 3))];
            let color = if self.is_hot(Handle::Corner(i)) { tokens::OVERLAY_LINE } else { tokens::ACCENT };
            Line::new(fit.wide(), color).open(painter, &points);
        }
    }

    /// From where the turning began to where it is.
    fn sweep(&self, painter: &Painter, action: &Action) {
        let center = self.stage.to_screen(self.held.pivot());
        let from = (self.stage.to_screen(action.from) - center).angle().to_degrees();
        let to = from + (self.held.turn - action.held.turn) as f32;
        let round = arc(center, SWEEP, [from, from + (to - from).clamp(-360.0, 360.0)]);
        // Thin slices: a whole pie can be hollow, and that shape can not be filled in one go.
        for pair in round.windows(2) {
            let slice = [&[center], pair].concat();
            let tint = tokens::faded(tokens::ACCENT, tokens::TINT);
            painter.add(Shape::convex_polygon(slice, tint, Stroke::NONE));
        }
        Line::new(1.5, tokens::ACCENT).open(painter, &round);
        let ray = |degrees: f32, long: f32| [center, center + Vec2::angled(degrees.to_radians()) * long];
        Line::new(1.0, tokens::OVERLAY_LINE).dashed(painter, &ray(from, SWEEP), [3.0, 3.0]);
        Line::new(1.5, tokens::ACCENT).open(painter, &ray(to, SWEEP + 10.0));
    }

    /// A ring, with the layer's own x and y as arrows.
    fn anchor(&self, painter: &Painter, fit: &Fit) {
        let [x, y] = self.held.anchor;
        let place = |point: Point| self.stage.to_screen(self.held.matrix.point(point));
        let (center, busy) = (place(self.held.anchor), self.action.is_some());
        let (long, seen) = if busy { (ARROW, 1.0) } else { ((fit.size * 0.3).min(ARROW), ramp(fit.size, 44.0, 64.0)) };
        if seen > 0.0 {
            for (toward, color) in [([x + 1.0, y], tokens::ACCENT), ([x, y + 1.0], tokens::OVERLAY_LINE)] {
                let way = (place(toward) - center).normalized();
                let (tip, head) = (center + way * long, ARROW_HEAD * (long / 20.0).min(1.0));
                let side = |turn: f32| tip + Vec2::angled(way.angle() + turn) * head;
                let line = Line::new(1.5 * seen.max(0.7), color);
                line.open(painter, &[center + way * ARROW_FROM, tip]);
                line.open(painter, &[side(HEAD_TURN), tip, side(-HEAD_TURN)]);
                Line { edge: 0.0, ..line }.open(painter, &[center + way * ARROW_FROM, tip]);
            }
        }
        let own = matches!(self.action.map(|a| a.kind).or(self.hot), Some(Kind::Anchor));
        let radius = if own {
            7.0
        } else if busy {
            5.0
        } else {
            fit.ring()
        };
        painter.circle(center, radius, tokens::HALO, Stroke::new(3.5, tokens::HALO));
        painter.circle_stroke(center, radius, Stroke::new(1.5, tokens::ACCENT));
        let caught = self.action.is_some_and(|a| a.kind == Kind::Anchor && !a.caught.is_empty());
        painter.circle_filled(center, 1.6, if caught { tokens::OVERLAY_LINE } else { tokens::ACCENT });
    }

    /// The numbers it has come to.
    pub fn numbers(&self) -> Option<String> {
        let action = self.action?;
        let (now, was) = (self.held, &action.held);
        let sign = |n: f64| if n == 0.0 { 0.0 } else { n };
        Some(match action.kind {
            Kind::Move => {
                let ([x, y], [x0, y0]) = (now.pivot(), was.pivot());
                pixels("viewer.moved_by", [x - x0, y - y0])
            }
            Kind::Turn => {
                format!("{:.1}\u{b0}  (\u{394} {:.1}\u{b0})", sign(now.turn), sign(now.turn - was.turn))
            }
            Kind::Scale(_) => format!("{:.1} %  {:.1} %", now.scale[0], now.scale[1]),
            Kind::Anchor => pixels("viewer.place", now.anchor),
        })
    }
}

fn pixels(label: &str, [x, y]: Point) -> String {
    let whole = |n: f64| (n.round() as i64).to_string();
    app_labels::text(label).replace("{x}", &whole(x)).replace("{y}", &whole(y))
}

fn pill(painter: &Painter, ends: [Pos2; 2], radius: f32, color: Color32) {
    let along = ends[1] - ends[0];
    let turn = along.angle().to_degrees();
    let mut points = arc(ends[1], radius, [turn - 90.0, turn + 90.0]);
    points.extend(arc(ends[0], radius, [turn + 90.0, turn + 270.0]));
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// Where it was: the one look for that in the whole app.
fn ghost(painter: &Painter, corners: &[Pos2]) {
    let tint = tokens::faded(tokens::ACCENT, tokens::TINT);
    painter.add(Shape::convex_polygon(corners.to_vec(), tint, Stroke::NONE));
    dashes(painter, &ring(corners), Stroke::new(tokens::HAIRLINE, tokens::ACCENT), DASH);
}

fn tiny_frame(painter: &Painter, stage: &Stage, fit: &Fit, color: Color32) {
    let Rect { min, max } = fit.frame();
    let rect = Rect::from_min_max(stage.sharp(min), stage.sharp(max));
    for (wide, color) in [(2.75, tokens::HALO), (1.25, color)] {
        painter.rect_stroke(rect, tokens::RADIUS, Stroke::new(wide, color), StrokeKind::Middle);
    }
}

/// A thin line around a layer that shows no handles.
pub fn outline(painter: &Painter, stage: &Stage, layer: [Point; 4], color: Color32, dashed: bool) {
    let corners = layer.map(|p| stage.to_screen(p));
    if !corners.iter().all(|c| c.is_finite()) {
        return;
    }
    let (fit, stroke) = (Fit::new(corners), Stroke::new(tokens::HAIRLINE, color));
    let points = if fit.is_tiny() { box_points(fit.frame()) } else { corners }.map(|p| stage.sharp(p));
    if dashed {
        dashes(painter, &ring(&points), stroke, DASH);
    } else {
        painter.add(Shape::closed_line(points.to_vec(), stroke));
    }
}

/// Numbers beside the pointer while something is moved.
pub fn beside_pointer(ctx: &Context, words: &str) {
    let Some(at) = ctx.pointer_latest_pos() else { return };
    let painter = ctx.layer_painter(app_ui_kit::LayerId::new(Order::Tooltip, Id::unique("numbers_beside_pointer")));
    // Our fonts have no sign for a change, so it is drawn.
    let pieces: Vec<_> = words.split(CHANGE).map(|p| (p, width(&painter, p, Type::Number))).collect();
    let long = pieces.iter().map(|(_, w)| w).sum::<f32>() + (pieces.len() - 1) as f32 * CHANGE_WIDTH;
    let size = vec2(long + 2.0 * NUMBERS_ROOM, NUMBERS_HEIGHT);
    let rect = Rect::from_min_size((at + NUMBERS_AT).round(), size);
    painter.rect_filled(rect, tokens::RADIUS_FLOATING, tokens::floating());
    frame(&painter, rect, tokens::RADIUS_FLOATING, tokens::border());
    let mut at = pos2(rect.left() + NUMBERS_ROOM, rect.center().y);
    for (i, (piece, wide)) in pieces.into_iter().enumerate() {
        if i > 0 {
            let (half, high) = (CHANGE_WIDTH / 2.0 - 0.75, 4.0);
            let top = at + vec2(CHANGE_WIDTH / 2.0, -high);
            let points = vec![top, at + vec2(CHANGE_WIDTH / 2.0 + half, high), at + vec2(0.75, high)];
            painter.add(Shape::closed_line(points, Stroke::new(1.25, tokens::TEXT)));
            at.x += CHANGE_WIDTH;
        }
        text(&painter, at, Align2::LEFT_CENTER, piece, Type::Number, tokens::TEXT);
        at.x += wide;
    }
}

/// The frame a tiny layer is caught in, on the screen.
pub fn catch_frame(stage: &Stage, layer: [Point; 4]) -> Option<Rect> {
    let fit = Fit::new(layer.map(|p| stage.to_screen(p)));
    fit.is_tiny().then(|| fit.frame())
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::places::corners;
    use app_geom::Mat3;
    use std::rc::Rc;

    fn stage(zoom: f64) -> Stage {
        let body = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1000.0));
        Stage { body, open: body, corner: Pos2::ZERO, zoom, pixels_per_point: 1.0 }
    }

    /// 200 x 100 with its corner at 300, 300.
    fn held() -> Held {
        let matrix = Mat3::moved([300.0, 300.0]);
        let bounds = [0.0, 0.0, 200.0, 100.0];
        let put = Rc::new(|_: &mut app_project::Edit<'_>, _| Ok(()));
        let axes = Mat3::moved([400.0, 350.0]);
        let layer = super::super::transform::tests::a_layer();
        Held { layer, axes, bounds, matrix, anchor: [100.0, 50.0], scale: [100.0; 2], turn: 0.0, has_anchor: true, put }
    }

    #[test]
    fn what_the_pointer_takes_hold_of() {
        let at = |x: f32, y: f32, alt: bool| under(&stage(1.0), &held(), pos2(x, y), alt);
        assert_eq!(at(303.0, 298.0, false), Some(Kind::Scale(Some(Handle::Corner(0)))));
        assert_eq!(at(503.0, 330.0, false), Some(Kind::Scale(Some(Handle::Side(1)))));
        assert_eq!(at(285.0, 290.0, false), Some(Kind::Turn));
        assert_eq!(at(315.0, 315.0, false), None, "inside near a corner is the layer itself");
        assert_eq!(at(400.0, 350.0, false), None, "the anchor needs Alt");
        assert_eq!(at(405.0, 350.0, true), Some(Kind::Anchor));
        assert_eq!(at(430.0, 350.0, true), None);
    }

    #[test]
    fn a_tiny_layer_has_no_handles() {
        let small = stage(0.05);
        assert_eq!(under(&small, &held(), pos2(15.0, 15.0), false), None);
        let frame = catch_frame(&small, held().corners()).unwrap();
        assert_eq!(frame.size(), vec2(16.0, 16.0));
        assert_eq!(catch_frame(&stage(1.0), held().corners()), None);
    }

    #[test]
    fn a_thin_long_box_has_no_marks_on_its_short_sides() {
        let corners = [[0.0, 0.0], [200.0, 0.0], [200.0, 10.0], [0.0, 10.0]].map(|[x, y]| pos2(x, y));
        let fit = Fit::new(corners);
        assert!(fit.side(0) > 0.0 && fit.side(1) == 0.0);
        assert!(!fit.is_tiny());
    }

    #[test]
    fn corners_are_where_the_box_ends() {
        assert_eq!(corners(&held().matrix, held().bounds)[2], [500.0, 400.0]);
    }
}
