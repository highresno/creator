//! The handles around what is picked. What is not drawn can not be grabbed: `Fit` decides both.

use super::lines::{DASH, Line, box_points, dashes, ring};
use super::stage::Stage;
use super::transform::{Action, Handle, Kind};
use app_commands::Way;
use app_commands::holding::Held;
use app_geom::Point;
use app_geom::space::{Spot, minus};
use app_ui_kit::cursors;
use app_ui_kit::paint::{arc, around, frame, text, width};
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
/// The arrows of something in space: they can be taken hold of, from a little outside the anchor to past the tip.
const LONG_ARROW: f32 = 46.0;
const LONG_ARROW_FROM: f32 = 8.0;
const LONG_ARROW_HEAD: f32 = 7.0;
const ARROW_GRIP_FROM: f32 = 14.0;
const ARROW_GRIP_PAST: f32 = 6.0;
const ARROW_REACH: f32 = 6.0;
/// The letter of the axis, from the tip.
const LETTER_FROM: f32 = 11.0;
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

    /// `None` = it has no box, or a part of it is behind who looks.
    fn of(stage: &Stage, held: &Held) -> Option<Self> {
        let fit = held.has_box.then(|| Self::new(held.corners().map(|p| stage.to_screen(p))));
        fit.filter(|f| f.size.is_finite())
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

/// The arrow of an axis of something in space.
struct Arrow {
    way: Way,
    from: Pos2,
    toward: Vec2,
    long: f32,
}

/// Shorter on a small layer, and gone on a tiny one.
fn arrows(stage: &Stage, held: &Held, is_moving: bool) -> Vec<Arrow> {
    let Some(deep) = held.deep.filter(|d| d.has_arrows) else { return Vec::new() };
    let fit = Fit::of(stage, held).filter(|_| !is_moving);
    if fit.is_some_and(|f| arrows_seen(&f) <= 0.0) {
        return Vec::new();
    }
    let long = LONG_ARROW * fit.map_or(1.0, |f| (f.size / 90.0).clamp(0.5, 1.0));
    let from = stage.to_screen(deep.pivot());
    let one = |way: Way| {
        let [x, y] = deep.run(way).by;
        Arrow { way, from, toward: vec2(x as f32, y as f32).normalized(), long }
    };
    Way::ALL.map(one).into()
}

fn arrows_seen(fit: &Fit) -> f32 {
    ramp(fit.size, 44.0, 64.0)
}

impl Arrow {
    fn at(&self, far: f32) -> Pos2 {
        self.from + self.toward * far
    }

    fn is_near(&self, pointer: Pos2) -> bool {
        let ends = (self.at(ARROW_GRIP_FROM), self.at(self.long + ARROW_GRIP_PAST));
        from_line(pointer, ends.0, ends.1) <= ARROW_REACH
    }

    fn draw(&self, painter: &Painter, is_hot: bool) {
        let color = match self.way {
            Way::X => tokens::accent(),
            Way::Y => tokens::OVERLAY_LINE,
            Way::Z => tokens::TEXT_MUTED,
        };
        let (color, wide) = if is_hot { (tokens::TEXT, 3.0) } else { (color, 1.75) };
        let tip = self.at(self.long);
        let side = |turn: f32| tip + Vec2::angled(self.toward.angle() + turn) * LONG_ARROW_HEAD;
        let line = Line::new(wide, color);
        let (shaft, head) = ([self.at(LONG_ARROW_FROM), tip], [side(HEAD_TURN), tip, side(-HEAD_TURN)]);
        line.open(painter, &shaft);
        line.open(painter, &head);
        Line { edge: 0.0, ..line }.open(painter, &shaft);
        let (at, words) = (self.at(self.long + LETTER_FROM), app_labels::text(letter(self.way)));
        for way in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
            text(painter, at + way, Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::HALO);
        }
        text(painter, at, Align2::CENTER_CENTER, words, Type::NumberSmall, color);
    }
}

/// `pointer`, and whether Alt is held: only then is the anchor there to grab, and it wins over a handle under it.
pub fn under(stage: &Stage, held: &Held, pointer: Pos2, alt: bool) -> Option<Kind> {
    if let Some(arrow) = arrows(stage, held, false).into_iter().find(|a| a.is_near(pointer)) {
        return Some(Kind::Arrow(arrow.way));
    }
    let fit = Fit::of(stage, held).filter(|f| !f.is_tiny())?;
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
    let is_from_behind = |p: Point| held.matrix.depth(p) <= 0.0;
    let inside = held.matrix.inverse().is_some_and(|m| {
        let [x, y] = m.point(stage.to_comp(pointer));
        (x0..x1).contains(&x) && (y0..y1).contains(&y) && !is_from_behind([x, y])
    });
    let outside = || fit.corners.iter().any(|c| c.distance(pointer) <= (fit.size * 0.5).min(24.0));
    (!inside && outside()).then_some(Kind::Turn)
}

fn from_line(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let [p, a, b] = [p, a, b].map(|p| [f64::from(p.x), f64::from(p.y)]);
    app_geom::from_line(p, a, b) as f32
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
        let kind = self.action.map(|a| a.kind);
        let Some(fit) = Fit::of(self.stage, self.held) else {
            self.arrows(painter);
            return self.sweep_of(painter);
        };
        let (stage, corners) = (self.stage, fit.corners);
        if let Some(action) = self.action.filter(|a| a.held.has_box) {
            ghost(painter, &self.screen(&action.held.corners()));
        }
        if fit.is_tiny() && matches!(kind, None | Some(Kind::Move)) {
            tiny_frame(painter, stage, &fit, tokens::accent());
            return;
        }
        Line::thin(stage, tokens::accent()).closed(painter, &corners.map(|p| stage.sharp(p)));
        if !matches!(kind, Some(Kind::Move | Kind::Anchor)) {
            self.handles(painter, &fit);
        }
        self.sweep_of(painter);
        if let Some(action) = self.action.filter(|a| a.kind == Kind::Anchor) {
            for catch in action.catches() {
                let center = stage.to_screen(self.held.matrix.point(catch));
                painter.circle(center, 2.5, tokens::HALO, Stroke::new(tokens::HAIRLINE, tokens::accent()));
            }
        }
        if self.held.has_anchor {
            self.anchor(painter, &fit);
        }
        self.arrows(painter);
    }

    fn arrows(&self, painter: &Painter) {
        let hot = match self.action {
            Some(action) => action.axis.filter(|_| action.kind == Kind::Move),
            None => self.hot.and_then(|h| if let Kind::Arrow(way) = h { Some(way) } else { None }),
        };
        for arrow in arrows(self.stage, self.held, self.action.is_some()) {
            arrow.draw(painter, hot == Some(arrow.way));
        }
    }

    fn sweep_of(&self, painter: &Painter) {
        if let Some(action) = self.action.filter(|a| a.kind == Kind::Turn) {
            self.sweep(painter, action);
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
                let color = if hot { tokens::OVERLAY_LINE } else { tokens::accent() };
                for (more, color) in [(1.0, tokens::HALO), (0.0, color)] {
                    pill(painter, [middle - along, middle + along], PILL.y / 2.0 + more, tokens::faded(color, seen));
                }
            }
        }
        for i in 0..4 {
            let corner = at(&fit.corners, i);
            let arm = |to: usize, long: f32| corner + (at(&fit.corners, to) - corner).normalized() * long;
            let points = [arm(i + 1, fit.arm(i)), corner, arm(i + 3, fit.arm(i + 3))];
            let color = if self.is_hot(Handle::Corner(i)) { tokens::OVERLAY_LINE } else { tokens::accent() };
            Line::new(fit.wide(), color).open(painter, &points);
        }
    }

    /// From where the turning began to where it is.
    fn sweep(&self, painter: &Painter, action: &Action) {
        let center = self.stage.to_screen(self.held.pivot());
        let from = (self.stage.to_screen(action.from) - center).angle().to_degrees();
        let (now, was) = (turned(self.held, action.axis), turned(&action.held, action.axis));
        // Seen from behind it goes the other way round.
        let is_other = action.held.is_mirrored && !matches!(action.axis, Some(Way::X | Way::Y));
        let to = from + if is_other { was - now } else { now - was } as f32;
        let round = arc(center, SWEEP, [from, from + (to - from).clamp(-360.0, 360.0)]);
        // Thin slices: a whole pie can be hollow, and that shape can not be filled in one go.
        for pair in round.windows(2) {
            let slice = [&[center], pair].concat();
            let tint = tokens::faded(tokens::accent(), tokens::TINT);
            painter.add(Shape::convex_polygon(slice, tint, Stroke::NONE));
        }
        Line::new(1.5, tokens::accent()).open(painter, &round);
        let ray = |degrees: f32, long: f32| [center, center + Vec2::angled(degrees.to_radians()) * long];
        Line::new(1.0, tokens::OVERLAY_LINE).dashed(painter, &ray(from, SWEEP), [3.0, 3.0]);
        Line::new(1.5, tokens::accent()).open(painter, &ray(to, SWEEP + 10.0));
    }

    /// A ring, with the layer's own x and y as arrows. Something in space has its own.
    fn anchor(&self, painter: &Painter, fit: &Fit) {
        let [x, y] = self.held.anchor;
        let place = |point: Point| self.stage.to_screen(self.held.matrix.point(point));
        let (center, busy) = (place(self.held.anchor), self.action.is_some());
        let (long, seen) = if busy { (ARROW, 1.0) } else { ((fit.size * 0.3).min(ARROW), arrows_seen(fit)) };
        if seen > 0.0 && self.held.deep.is_none() {
            for (toward, color) in [([x + 1.0, y], tokens::accent()), ([x, y + 1.0], tokens::OVERLAY_LINE)] {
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
        painter.circle_stroke(center, radius, Stroke::new(1.5, tokens::accent()));
        let caught = self.action.is_some_and(|a| a.kind == Kind::Anchor && !a.caught.is_empty());
        painter.circle_filled(center, 1.6, if caught { tokens::OVERLAY_LINE } else { tokens::accent() });
    }

    /// The numbers it has come to.
    pub fn numbers(&self) -> Option<String> {
        let action = self.action?;
        let (now, was) = (self.held, &action.held);
        if action.refused.is_some() {
            let is_tilt = matches!(action.kind, Kind::Turn) && was.deep.is_some();
            let is_deep = matches!(action.kind, Kind::Scale(_)) && was.deep.is_some();
            let why = if is_tilt {
                "viewer.is_aimed"
            } else if is_deep {
                "viewer.no_depth"
            } else {
                "viewer.is_flat"
            };
            return Some(app_labels::text(why).to_owned());
        }
        let sign = |n: f64| if n == 0.0 { 0.0 } else { n };
        let way = action.axis.filter(|_| now.deep.is_some());
        Some(match action.kind {
            Kind::Move | Kind::Arrow(_) => {
                if let Some((now, was)) = now.deep.zip(was.deep) {
                    return Some(spot("viewer.moved_in_space", minus(now.parts.position, was.parts.position)));
                }
                let ([x, y], [x0, y0]) = (now.pivot(), was.pivot());
                pixels("viewer.moved_by", [x - x0, y - y0])
            }
            Kind::Turn => {
                let (to, from) = (turned(now, way), turned(was, way));
                let name = way.map_or_else(String::new, |w| format!("{} ", app_labels::text(letter(w))));
                format!("{name}{:.1}\u{b0}  (\u{394} {:.1}\u{b0})", sign(to), sign(to - from))
            }
            Kind::Scale(_) if way == Some(Way::Z) => {
                let deep = now.deep.map_or(1.0, |d| Way::Z.of(d.parts.scale));
                format!("{} {:.1} %", app_labels::text(letter(Way::Z)), deep * 100.0)
            }
            Kind::Scale(_) => format!("{:.1} %  {:.1} %", now.scale[0], now.scale[1]),
            Kind::Anchor => pixels("viewer.place", now.anchor),
        })
    }
}

/// How much it is turned around an axis, in degrees.
fn turned(held: &Held, way: Option<Way>) -> f64 {
    held.deep.zip(way).map_or(held.turn, |(deep, way)| way.of(deep.parts.turn))
}

fn letter(way: Way) -> &'static str {
    match way {
        Way::X => "viewer.way_x",
        Way::Y => "viewer.way_y",
        Way::Z => "viewer.way_z",
    }
}

fn spot(label: &str, [x, y, z]: Spot) -> String {
    pixels(label, [x, y]).replace("{z}", &(z.round() as i64).to_string())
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
    let tint = tokens::faded(tokens::accent(), tokens::TINT);
    painter.add(Shape::convex_polygon(corners.to_vec(), tint, Stroke::NONE));
    dashes(painter, &ring(corners), Stroke::new(tokens::HAIRLINE, tokens::accent()), DASH);
}

/// What there is to see of an empty layer.
pub fn cross(painter: &Painter, stage: &Stage, at: Point, line: Stroke) {
    const ARM: f32 = 8.0;
    let at = stage.sharp(stage.to_screen(at));
    if at.is_finite() {
        painter.hline(at.x - ARM..=at.x + ARM, at.y, line);
        painter.vline(at.x, at.y - ARM..=at.y + ARM, line);
    }
}

fn tiny_frame(painter: &Painter, stage: &Stage, fit: &Fit, color: Color32) {
    let Rect { min, max } = fit.frame();
    let rect = Rect::from_min_max(stage.sharp(min), stage.sharp(max));
    painter.rect_stroke(rect, tokens::RADIUS, Stroke::new(stage.pixel(), color), StrokeKind::Middle);
}

/// A thin line around a layer that shows no handles. It has more or fewer corners where a part is behind who looks.
pub fn outline(painter: &Painter, stage: &Stage, layer: &[Point], color: Color32, dashed: bool) {
    let corners: Vec<_> = layer.iter().map(|p| stage.to_screen(*p)).collect();
    if !corners.iter().all(|c| c.is_finite()) {
        return;
    }
    let tiny = corners.as_array::<4>().map(|c| Fit::new(*c)).filter(Fit::is_tiny);
    let points = tiny.map_or(corners, |fit| box_points(fit.frame()).into());
    let points: Vec<_> = points.into_iter().map(|p| stage.sharp(p)).collect();
    let line = Line::thin(stage, color);
    if dashed {
        line.dashed(painter, &ring(&points), DASH);
    } else {
        line.closed(painter, &points);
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
            painter.add(around(&points, Stroke::new(1.25, tokens::TEXT)));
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
        Stage { body, open: body, corner: Pos2::ZERO, zoom, pixels_per_point: 1.0, held: None }
    }

    /// 200 x 100 with its corner at 300, 300.
    fn held() -> Held {
        let matrix = Mat3::moved([300.0, 300.0]);
        let bounds = [0.0, 0.0, 200.0, 100.0];
        let put = Rc::new(|_: &mut app_project::Edit<'_>, _| Ok(()));
        let axes = Mat3::moved([400.0, 350.0]);
        let layer = super::super::transform::tests::a_layer();
        let (anchor, scale, turn) = ([100.0, 50.0], [100.0; 2], 0.0);
        Held {
            layer,
            axes,
            bounds,
            matrix,
            anchor,
            scale,
            turn,
            has_anchor: true,
            is_mirrored: false,
            has_box: true,
            deep: None,
            put,
        }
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
