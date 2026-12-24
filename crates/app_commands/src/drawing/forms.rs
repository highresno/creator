//! Rectangle, ellipse, polygon and star: drag a box. Shift = as wide as high, Alt = from the middle, Ctrl = snap.

use super::make::Target;
use super::{DragView, GuideLine, Pointer};
use crate::{App, ViewTool};
use app_geom::{Mat3, Point};
use app_path::{Form, NewShape, ellipse, outline, polygon, rectangle, star};
use app_project::EditError;
use app_project::content::Path;
use kurbo::{Affine, BezPath, PathEl};

/// What a new polygon or star has, as in the schema: only for the line that shows while he drags.
const CORNERS: usize = 5;
const INNER: f64 = 0.5;
/// How far the line may be from the curve, in pixels of the layer.
const FLAT: f64 = 0.1;

pub(super) struct FormDrag {
    form: Form,
    target: Target,
    to_comp: Mat3,
    /// In the pixels of where it lands.
    from: Point,
    /// Its middle and its size.
    now: Option<[Point; 2]>,
}

pub(crate) fn form_of(tool: ViewTool) -> Form {
    match tool {
        ViewTool::Ellipse => Form::Ellipse,
        ViewTool::Polygon => Form::Polygon,
        ViewTool::Star => Form::Star,
        _ => Form::Rectangle,
    }
}

fn tenth(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

impl App {
    pub(super) fn form_press(&self, pointer: &Pointer) -> FormDrag {
        let target = self.draw_target();
        let to_comp = self.target_matrix(target);
        let at = self.snap_point(pointer, &mut Vec::new());
        let from = to_comp.inverse().map_or(at, |m| m.point(at));
        FormDrag { form: form_of(self.session.view_tool), target, to_comp, from, now: None }
    }
}

impl FormDrag {
    pub fn moved(&mut self, app: &App, to: &Pointer, guides: &mut Vec<GuideLine>) {
        let at = app.snap_point(to, guides);
        let at = self.to_comp.inverse().map_or(at, |m| m.point(at));
        // Beyond where a layer in space can be seen there is no place on it.
        if !at.iter().chain(&self.from).all(|n| n.is_finite()) {
            return;
        }
        let ([x, y], [mut w, mut h]) = (self.from, [at[0] - self.from[0], at[1] - self.from[1]]);
        if to.held.shift {
            let side = w.abs().max(h.abs());
            (w, h) = (side.copysign(w), side.copysign(h));
        }
        self.now = Some(match to.held.alt {
            true => [[x, y], [w.abs() * 2.0, h.abs() * 2.0]],
            false => [[x + w / 2.0, y + h / 2.0], [w.abs(), h.abs()]],
        });
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        let Some([middle, size]) = self.now.filter(|[_, [w, h]]| *w >= 1.0 || *h >= 1.0) else { return Ok(()) };
        let new = NewShape {
            form: self.form,
            position: middle.map(tenth),
            path: Path::default(),
            size: size.map(tenth),
            look: app.last_look(),
        };
        let drawing = app.drawing_on(self.target);
        let landed = app.store.edit("shape.new", app.place(), |e| drawing.shape(e, new))?;
        app.land(landed);
        Ok(())
    }

    /// On a layer in space the sides are seen in perspective, so the line is made of short straight pieces.
    fn as_seen(&self, line: &BezPath) -> BezPath {
        let seen = |p: kurbo::Point| kurbo::Point::from(<(f64, f64)>::from(self.to_comp.point([p.x, p.y])));
        let mut all = BezPath::new();
        kurbo::flatten(line, FLAT, |piece| {
            all.push(match piece {
                PathEl::MoveTo(p) => PathEl::MoveTo(seen(p)),
                PathEl::LineTo(p) => PathEl::LineTo(seen(p)),
                other => other,
            });
        });
        all
    }

    pub fn view(&self) -> DragView {
        let line = |[[x, y], size]: [Point; 2]| {
            let made = match self.form {
                Form::Ellipse => ellipse(size),
                Form::Polygon => polygon(size, CORNERS),
                Form::Star => star(size, CORNERS, INNER),
                Form::Rectangle | Form::Path => rectangle(size),
            };
            let line: BezPath = outline(&Path { contours: vec![made] });
            self.as_seen(&(Affine::translate((x, y)) * line))
        };
        DragView { outline: self.now.map(line), ..DragView::default() }
    }
}
