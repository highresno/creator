//! Lines, points and handles over the picture: the same for shapes on a layer and in a mask.

use crate::viewer::lines::Line;
use crate::viewer::stage::Stage;
use app_commands::{App, CutoutState, DragView, GuideLine, HintLine, Pointer, ToolShape, ViewTool};
use app_geom::{Mat3, Point};
use app_path::{PointAt, soft_edge};
use app_project::{ItemId, Thing};
use app_ui_kit::paint::tag;
use app_ui_kit::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, tokens, vec2};
use kurbo::{BezPath, PathEl};

const THIN: f32 = 1.0;
const THICK: f32 = 1.5;
/// How much wider the dark line around every line is.
const HALO_MORE: f32 = 2.0;
/// Half the side of a point.
const POINT: f32 = 3.5;
const HANDLE: f32 = 3.0;
const RANGE: f32 = 2.0;
const RANGE_KNOB: f32 = 5.0;
const GRADIENT_END: f32 = 6.0;
const LIGHT: f32 = 8.0;
/// How far a drawn line may be from the curve, on the screen.
const FLAT: f64 = 0.2;
/// How much of what he paints is seen over the picture.
const PAINTED: f32 = 0.5;

pub(super) struct Overlay<'a> {
    pub painter: &'a Painter,
    pub stage: Stage,
}

impl Overlay<'_> {
    /// The lines of the open layer or mask, and the points of what is picked in it.
    pub fn shapes(&self, app: &App) {
        let is_away = app.is_stroke_dragged() || app.hides_shapes();
        let Some(holder) = app.holder().filter(|_| !is_away) else { return };
        let tool = app.session.view_tool;
        let draws = tool.is_form() || matches!(tool, ViewTool::Pen | ViewTool::Direct);
        let picked = app.picked_shapes(holder);
        let in_mask = matches!(holder, Thing::Mask(_));
        // What is followed is seen for as long as he works on it.
        let is_seen = in_mask || draws || app.trace_view().is_some_and(|v| app.is_on_trace(&v));
        let shapes = app.tool_shapes(holder);
        let place = app.holder_matrix(holder);
        for shape in shapes.iter().filter(|s| is_seen || picked.contains(&s.id())) {
            let color = if picked.contains(&shape.id()) { tokens::accent() } else { tokens::TEXT_MUTED };
            self.line(&shape.values.outline(), &place, color);
            if in_mask {
                self.soft_edge(shape, &place);
            }
        }
        if matches!(tool, ViewTool::Pen | ViewTool::Direct) {
            shapes.iter().filter(|s| picked.contains(&s.id())).for_each(|s| self.points(app, s));
        }
        if tool == ViewTool::Direct {
            picked.iter().for_each(|s| self.gradient(app, *s));
        }
    }

    /// How far out a mask fades at points that are soft.
    fn soft_edge(&self, shape: &ToolShape, to_comp: &Mat3) {
        let values = &shape.values;
        if values.offset.is_some() || values.trim.is_some() || values.repeat.is_some() {
            return;
        }
        for edge in values.path.contours.iter().filter_map(|c| soft_edge(c, values.place)) {
            let ends = edge.iter().map(|p| p.at + p.fade).map(|p| self.stage.to_screen(to_comp.point([p.x, p.y])));
            Line::thin(&self.stage, tokens::TEXT_MUTED).closed(self.painter, &ends.collect::<Vec<_>>());
        }
    }

    fn points(&self, app: &App, shape: &ToolShape) {
        let last = app.growing().filter(|g| g.id() == shape.id()).and_then(|g| g.points().last().map(|(at, _)| at));
        let mut picked = app.picked_points(shape);
        picked.extend(last);
        let screen = |at: Point| self.stage.to_screen(shape.to_comp.point(at));
        let point = |at: &PointAt| shape.values.path.contours.get(at.contour)?.points.get(at.point);
        for p in picked.iter().filter_map(point) {
            for handle in [p.before, p.after].into_iter().filter(|[x, y]| x.hypot(*y) > 1e-6) {
                let end = screen([p.at[0] + handle[0], p.at[1] + handle[1]]);
                self.stick(screen(p.at), end);
                self.painter.circle(end, HANDLE, tokens::TEXT, Stroke::new(THICK, tokens::accent()));
            }
        }
        for (at, spot) in shape.points() {
            let on = picked.contains(&at);
            let (fill, edge) = if on { (tokens::accent(), tokens::HALO) } else { (tokens::TEXT, tokens::accent()) };
            let square = Rect::from_center_size(self.stage.to_screen(spot).round(), vec2(2.0 * POINT, 2.0 * POINT));
            self.painter.rect(square, tokens::SQUARE, fill, Stroke::new(THICK, edge), StrokeKind::Middle);
        }
    }

    fn gradient(&self, app: &App, shape: ItemId) {
        let Some(line) = app.gradient_line(shape) else { return };
        let ends = line.ends.map(|p| self.stage.to_screen(p));
        self.stick(ends[0], ends[1]);
        for (at, color) in ends.into_iter().zip(line.colors) {
            self.painter.circle(at, GRADIENT_END, tokens::picked(color), Stroke::new(4.0, tokens::HALO));
            self.painter.circle_stroke(at, GRADIENT_END, Stroke::new(2.0, tokens::accent()));
        }
    }

    /// The side that would come if he clicked now.
    pub fn next_side(&self, app: &App, pointer: &Pointer) {
        let Some((shape, side)) = app.growing().and_then(|s| Some((s, app.next_side(pointer)?))) else { return };
        let mut path = BezPath::new();
        path.move_to(side.p0);
        path.curve_to(side.p1, side.p2, side.p3);
        self.line(&path, &shape.to_comp, tokens::accent());
    }

    /// What the drag shows that is not in the project yet.
    pub fn drag(&self, view: &DragView) {
        if let Some(hint) = &view.hint {
            let width = (hint.size * self.stage.zoom) as f32;
            let color = tokens::faded(hint_color(hint), PAINTED);
            let points: Vec<_> = hint.points.iter().map(|p| self.stage.to_screen(*p)).collect();
            match points.as_slice() {
                [one] => _ = self.painter.circle_filled(*one, width / 2.0, color),
                [first, second, ..] => {
                    let [.., before, last] = points.as_slice() else { return };
                    self.round_end(*first, *first - *second, width / 2.0, color);
                    self.round_end(*last, *last - *before, width / 2.0, color);
                    self.painter.line(points, Stroke::new(width, color));
                }
                [] => {}
            }
        }
        if let Some(outline) = &view.outline {
            self.line(outline, &Mat3::IDENTITY, tokens::accent());
        }
        if let Some([a, b]) = view.box_ {
            let rect = Rect::from_two_pos(self.stage.to_screen(a), self.stage.to_screen(b));
            self.painter.rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::accent(), tokens::TINT));
            app_ui_kit::paint::frame(self.painter, rect, tokens::SQUARE, tokens::accent());
        }
        let body = self.stage.open;
        for guide in &view.guides {
            let ends = match guide {
                GuideLine::X(x) => {
                    let x = self.stage.to_screen([*x, 0.0]).x.round();
                    [Pos2::new(x, body.top()), Pos2::new(x, body.bottom())]
                }
                GuideLine::Y(y) => {
                    let y = self.stage.to_screen([0.0, *y]).y.round();
                    [Pos2::new(body.left(), y), Pos2::new(body.right(), y)]
                }
            };
            self.painter.line_segment(ends, Stroke::new(tokens::HAIRLINE, tokens::accent()));
        }
    }

    /// Half a circle where a wide line ends, so that see-through colour does not lie twice.
    fn round_end(&self, at: Pos2, way: Vec2, reach: f32, color: Color32) {
        const STEPS: u8 = 24;
        let turn = |n: u8| way.angle() + std::f32::consts::PI * (f32::from(n) / f32::from(STEPS) - 0.5);
        let points = (0..=STEPS).map(|n| at + Vec2::angled(turn(n)) * reach).collect();
        self.painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }

    /// What he has painted on the film here to have it cut out, and how far that is.
    pub fn hints(&self, app: &App) {
        let Some(part) = app.painted_cutout() else { return };
        for hint in app.cutout_lines() {
            let points: Vec<_> = hint.points.iter().map(|p| self.stage.to_screen(*p)).collect();
            match points.as_slice() {
                [one] => _ = self.painter.circle_filled(*one, POINT, hint_color(&hint)),
                _ => Line::new(THICK, hint_color(&hint)).open(self.painter, &points),
            }
        }
        if let Some(state) = app.cutouts.state(part).filter(|s| *s != CutoutState::Ready) {
            let at = self.stage.open.center_bottom() - vec2(0.0, tokens::SPACE_4 + tokens::TAG);
            tag(self.painter, at, &crate::cutouts::words(&state).0);
        }
    }

    /// The start and the end of what the picked animator takes of a text.
    pub fn ranges(&self, app: &App) {
        for handle in app.range_handles() {
            let ends = handle.line.map(|p| self.stage.to_screen(p));
            let [top, bottom] = ends;
            if !ends.iter().all(|e| e.is_finite()) {
                continue;
            }
            self.painter.line_segment(ends, Stroke::new(RANGE + HALO_MORE, tokens::HALO));
            self.painter.line_segment(ends, Stroke::new(RANGE, tokens::accent()));
            let knob = if handle.which == "start" { top } else { bottom };
            self.painter.circle(knob, RANGE_KNOB, tokens::accent(), Stroke::new(THICK, tokens::HALO));
        }
    }

    /// The light of the picked Lens Flare, and the edge of the reflection the pointer is on and of the one he has picked.
    pub fn flare(&self, app: &App, pointer: Option<&Pointer>) {
        let Some(flare) = app.flare_view(pointer) else { return };
        for one in &flare.reflections {
            let color = if one.is_picked { tokens::accent() } else { tokens::TEXT };
            let much = if one.is_hidden { tokens::DISABLED } else { 1.0 };
            let ends = one.edge.iter().map(|ends| ends.map(|p| self.stage.to_screen(p)));
            let ends: Vec<_> = ends.filter(|e| e.iter().all(|p| p.is_finite())).collect();
            for (wide, color) in [(THICK + HALO_MORE, tokens::HALO), (THICK, color)] {
                let stroke = Stroke::new(wide, tokens::faded(color, much));
                self.painter.extend(ends.iter().map(|ends| Shape::line_segment(*ends, stroke)));
            }
        }
        if let Some(at) = flare.light.map(|p| self.stage.to_screen(p)) {
            self.painter.circle_stroke(at, LIGHT, Stroke::new(RANGE + HALO_MORE, tokens::HALO));
            self.painter.circle_stroke(at, LIGHT, Stroke::new(RANGE, tokens::accent()));
        }
    }

    /// The edges of the picked Cinebar, or the line and the centre of the picked Vignette.
    pub fn framing(&self, app: &App) {
        let Some(framing) = app.framing_view() else { return };
        let line = Line::thin(&self.stage, tokens::accent());
        for points in &framing.lines {
            let mut points: Vec<_> = points.iter().map(|p| self.stage.to_screen(*p)).collect();
            self.sharpen(&mut points, framing.are_closed);
            if framing.are_closed { line.closed(self.painter, &points) } else { line.open(self.painter, &points) }
        }
        if let Some(at) = framing.centre.map(|p| self.stage.to_screen(p)) {
            self.painter.circle_stroke(at, LIGHT, Stroke::new(RANGE + HALO_MORE, tokens::HALO));
            self.painter.circle_stroke(at, LIGHT, Stroke::new(RANGE, tokens::accent()));
        }
    }

    /// From a point to its handle.
    fn stick(&self, from: Pos2, to: Pos2) {
        self.painter.line_segment([from, to], Stroke::new(THIN + HALO_MORE, tokens::HALO));
        self.painter.line_segment([from, to], Stroke::new(THIN, tokens::accent()));
    }

    fn line(&self, path: &BezPath, to_comp: &Mat3, color: Color32) {
        let line = Line::thin(&self.stage, color);
        for (mut points, closed) in self.flat(path, to_comp) {
            self.sharpen(&mut points, closed);
            if closed { line.closed(self.painter, &points) } else { line.open(self.painter, &points) }
        }
    }

    /// Sides straight across or down lie on whole pixels, as the box around them does: else they would be two pixels wide.
    fn sharpen(&self, points: &mut [Pos2], closed: bool) {
        const LEVEL: f32 = 1e-3;
        let was = points.to_vec();
        let after = was.iter().skip(1).chain(was.first().filter(|_| closed));
        for (i, (a, b)) in was.iter().zip(after).enumerate() {
            let (is_down, is_across) = ((a.x - b.x).abs() < LEVEL, (a.y - b.y).abs() < LEVEL);
            for (end, spot) in [(i, a), ((i + 1) % was.len(), b)] {
                let (sharp, Some(point)) = (self.stage.sharp(*spot), points.get_mut(end)) else { continue };
                if is_down {
                    point.x = sharp.x;
                }
                if is_across {
                    point.y = sharp.y;
                }
            }
        }
    }

    /// Straight pieces on the screen, and whether each line ends where it began.
    fn flat(&self, path: &BezPath, to_comp: &Mat3) -> Vec<(Vec<Pos2>, bool)> {
        let [x, y] = [[1.0, 0.0], [0.0, 1.0]].map(|way| to_comp.moves([0.0; 2], way));
        let scale = x[0].hypot(x[1]).max(y[0].hypot(y[1])) * self.stage.zoom;
        let mut out: Vec<(Vec<Pos2>, bool)> = Vec::new();
        // Beyond where a layer in space can be seen there is no place for it.
        let mut out_of_sight = false;
        let mut screen = |p: kurbo::Point| {
            let at = self.stage.to_screen(to_comp.point([p.x, p.y]));
            out_of_sight |= !at.is_finite();
            if at.is_finite() { at } else { Pos2::ZERO }
        };
        kurbo::flatten(path, FLAT / scale.max(1e-6), |element| match element {
            PathEl::MoveTo(p) => out.push((vec![screen(p)], false)),
            PathEl::ClosePath => {
                if let Some((points, closed)) = out.last_mut() {
                    *closed = true;
                    if points.len() > 1 && points.first() == points.last() {
                        points.pop();
                    }
                }
            }
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => {
                if let Some((points, _)) = out.last_mut() {
                    points.push(screen(p));
                }
            }
        });
        if out_of_sight { Vec::new() } else { out }
    }
}

fn hint_color(hint: &HintLine) -> Color32 {
    if hint.out { tokens::TEXT } else { tokens::accent() }
}
