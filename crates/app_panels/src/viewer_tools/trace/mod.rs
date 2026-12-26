//! Tracks in the viewer: the surface with what can be taken hold of on it, the bar over the picture, and the close pictures.

mod bar;
mod close;

pub use bar::TraceBar;
pub use close::Reference;

use super::on_comp;
use crate::viewer::lines::{DASH, Line, ring};
use crate::viewer::stage::Stage;
use app_commands::{App, Grip, TraceLook, TraceView};
use app_geom::{Mat3, Point};
use app_ui_kit::paint::around;
use app_ui_kit::{Color32, Painter, Pos2, Rect, Response, Shape, Stroke, StrokeKind, Ui, tokens, vec2};

/// Lines each way on the surface, and how much they are seen.
const LINES: u8 = 5;
const LINES_SEEN: f32 = 0.55;
/// The picture that shows how well it sits, in fields.
const FIELDS: [u8; 2] = [8, 5];
const PICTURE_SEEN: f32 = 0.94;
/// How dark every other field is.
const FIELD_DARK: f32 = 0.24;
const EDGE: f32 = 1.5;
/// Half the side of a corner, and of a place of his own.
const CORNER: f32 = 5.0;
const SPOT: f32 = 5.0;
/// So much larger is the one he has picked.
const PICKED: f32 = 1.3;

/// All of the track he works on that lies over the picture, but for its shapes.
pub fn draw(ui: &Ui, app: &App, stage: &Stage, response: &Response) {
    let Some(view) = app.trace_view().filter(|_| app.free_view().is_none()) else { return };
    let painter = &ui.painter().with_clip_rect(stage.open);
    let over = response.hover_pos().and_then(|at| app.grip_under(&view, &on_comp(ui, stage, at)));
    let is_known = view.is_followed && (view.look.is_some() || view.is_base);
    if let Some(surface) = view.surface_seen().filter(|_| is_known) {
        on_surface(painter, app, stage, &surface);
        if app.is_on_trace(&view) {
            edge(painter, stage, &surface, view.look, over == Some(Grip::Surface));
        }
    }
    if app.is_on_trace(&view) {
        grips(painter, app, stage, &view, over);
    }
}

fn on_surface(painter: &Painter, app: &App, stage: &Stage, surface: &Mat3) {
    let settings = &app.session.view.trace;
    let at = |x: f64, y: f64| seen(stage, surface, [x, y]);
    if settings.picture {
        let [across, down] = FIELDS.map(f64::from);
        let dark = tokens::mix(tokens::accent(), FIELD_DARK, tokens::bg());
        for (x, y) in (0..FIELDS[1]).flat_map(|y| (0..FIELDS[0]).map(move |x| (x, y))) {
            let color = if (x + y) % 2 == 0 { dark } else { tokens::accent() };
            let ([l, t], [r, b]) = ([x, y].map(f64::from), [x + 1, y + 1].map(f64::from));
            let field = [[l, t], [r, t], [r, b], [l, b]].map(|[x, y]| at(x / across, y / down));
            if field.iter().all(|p| p.is_finite()) {
                let color = tokens::faded(color, PICTURE_SEEN);
                painter.add(Shape::convex_polygon(field.to_vec(), color, Stroke::NONE));
            }
        }
    }
    if settings.grid {
        let line = Line::thin(stage, tokens::faded(tokens::accent(), LINES_SEEN));
        for n in 1..=LINES {
            let part = f64::from(n) / f64::from(LINES + 1);
            for ends in [[at(part, 0.0), at(part, 1.0)], [at(0.0, part), at(1.0, part)]] {
                if ends.iter().all(|p| p.is_finite()) {
                    line.open(painter, &ends);
                }
            }
        }
    }
}

/// Dashed where it could not be seen in the film, and in the colour of a warning where it is not sure.
fn edge(painter: &Painter, stage: &Stage, surface: &Mat3, look: Option<TraceLook>, is_over: bool) {
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].map(|p| seen(stage, surface, p));
    if !corners.iter().all(|p| p.is_finite()) {
        return;
    }
    let color = if look == Some(TraceLook::Unsure) { tokens::KEY } else { tokens::accent() };
    let line = Line::new(if is_over { 2.0 * EDGE } else { EDGE }, color).edge(1.0);
    if look == Some(TraceLook::Hidden) {
        line.dashed(painter, &ring(&corners), DASH);
    } else {
        line.closed(painter, &corners);
    }
}

fn grips(painter: &Painter, app: &App, stage: &Stage, view: &TraceView, over: Option<Grip>) {
    let (picked, to_seen) = (app.picked_grip(), view.to_seen());
    let lays = app.session.view.trace.surface;
    let look = |grip: Grip, usual: Color32| {
        let is_picked = picked == Some(grip);
        let size = if is_picked || over == Some(grip) { PICKED } else { 1.0 };
        let (fill, edge) = if is_picked { (tokens::TEXT, tokens::accent()) } else { (usual, tokens::TEXT) };
        (fill, Stroke::new(EDGE, edge), size)
    };
    if app.has_corners(view) {
        for (i, corner) in view.corners.into_iter().flatten().enumerate() {
            let at = seen(stage, &to_seen, corner);
            if !at.is_finite() {
                continue;
            }
            let (fill, edge, size) = look(Grip::Corner(i), if lays { tokens::HALO } else { tokens::accent() });
            let square = Rect::from_center_size(at, vec2(2.0, 2.0) * CORNER * size);
            painter.rect_filled(square.expand(EDGE), tokens::SQUARE, tokens::HALO);
            painter.rect(square, tokens::SQUARE, fill, edge, StrokeKind::Middle);
        }
    }
    for (id, spot) in &view.spots {
        let at = seen(stage, &to_seen, *spot);
        if at.is_finite() {
            let (fill, edge, size) = look(Grip::Spot(*id), tokens::HALO);
            spot_sign(painter, at, SPOT * size, fill, edge);
        }
    }
}

/// A ring with a cross that leaves its middle open, so that he sees what it lies on.
fn spot_sign(painter: &Painter, at: Pos2, size: f32, fill: Color32, edge: Stroke) {
    painter.circle(at, size, fill.gamma_multiply(LINES_SEEN), Stroke::new(edge.width + 2.0, tokens::HALO));
    painter.circle_stroke(at, size, edge);
    for way in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
        painter.add(around(&[at + way * size, at + way * size * 1.7], edge));
    }
}

fn seen(stage: &Stage, to_seen: &Mat3, at: Point) -> Pos2 {
    stage.to_screen(to_seen.point(at))
}
