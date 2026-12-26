//! The pen: a click makes a corner, a drag a curve. Shift = every 45 degrees, Alt = only the new handle, Ctrl = snap.
//! Points and handles that are there are taken hold of and moved, while he draws and after.
//! What a press makes and the handles pulled out of it are one step.

use super::direct::DirectDrag;
use super::make::{Drawing, Landed};
use super::{Kind, Middle, POINT_REACH, Pointer, ToolShape, eighths};
use crate::{App, ViewTool};
use app_geom::{Mat3, Point};
use app_path::{
    Form, NewShape, Part, PointAt, center_path, change_points, move_points, nearest, point_at, reverse, set_handle,
};
use app_project::content::{Contour, Path, PathPoint};
use app_project::{Address, Edit, EditError, Eval, Expressions, Family, ItemId, LayerKind, Moment, Thing, Value};
use app_time::Frame;
use kurbo::{Affine, CubicBez};
use std::sync::Arc;

const NEW: &str = "shape.new";
const HANDLE: &str = "shape.handle";

/// Handles pulled out of the point: where, and whether only the new one.
type Pull = Option<(Point, bool)>;

pub(super) struct PenDrag {
    what: What,
    /// The point in the comp, and from there to the shape.
    spot: Point,
    inverse: Mat3,
    /// Of the layer of the line that grows.
    middle: Option<Middle>,
}

enum What {
    New {
        drawing: Drawing,
        at: Point,
        look: Vec<(&'static str, Value)>,
    },
    Add {
        shape: ItemId,
        at: Point,
        point: PointAt,
    },
    Close {
        shape: ItemId,
        first: PointAt,
    },
    /// The last point once more. A click: its curve ends there. A drag moves it, with Alt a new handle is pulled.
    Again {
        shape: ItemId,
        path: Arc<Path>,
        last: PointAt,
    },
}

fn last_of(shape: &ToolShape) -> Option<PointAt> {
    let contour = shape.values.path.contours.len().checked_sub(1)?;
    let point = shape.values.path.contours.last()?.points.len().checked_sub(1)?;
    Some(PointAt { contour, point })
}

fn spot(shape: &ToolShape, wanted: PointAt) -> Point {
    shape.points().find(|(at, _)| *at == wanted).map_or([0.0; 2], |(_, at)| at)
}

impl App {
    /// The line that grows at its last point, while there is one.
    pub fn growing(&self) -> Option<ToolShape> {
        let shape = self.tool_shape(self.session.growing?)?;
        let is_here = self.store.project().holder(shape.id()) == self.holder();
        let is_open = shape.values.path.contours.last().is_some_and(|c| !c.closed && !c.points.is_empty());
        (is_here && is_open).then_some(shape)
    }

    /// Enter, Esc, a right click or another tool: the line is done. One point alone is no line and goes away.
    pub fn end_pen(&mut self) -> Result<bool, EditError> {
        let shape = self.growing();
        self.session.growing = None;
        let Some(shape) = shape else { return Ok(false) };
        if shape.points().count() < 2 {
            // A layer that was made for it goes too, and there is nothing to undo.
            if let Some(before) = self.session.pen_from.take().filter(|b| self.store.can_forget(*b, &[NEW, HANDLE])) {
                let place = self.store.forget_since(before);
                self.show_after_undo(place.as_ref());
                return Ok(true);
            }
            let (thing, frame) = (Thing::Item(shape.id()), self.session.frame);
            self.store.edit("shape.delete", self.place(), |e| e.remove(&[thing], frame))?;
        }
        Ok(true)
    }

    /// Where a point would come now.
    pub fn pen_spot(&self, pointer: &Pointer) -> Point {
        let last = self.growing().and_then(|s| Some(spot(&s, last_of(&s)?)));
        match last.filter(|_| pointer.held.shift) {
            Some([x, y]) => {
                let [dx, dy] = eighths(pointer.from([x, y]));
                [x + dx, y + dy]
            }
            None => self.snap_point(pointer, &mut Vec::new()),
        }
    }

    /// The side a click would add now, in the shape's own pixels.
    pub fn next_side(&self, pointer: &Pointer) -> Option<CubicBez> {
        let shape = self.growing()?;
        let last = last_of(&shape)?;
        let points = &shape.values.path.contours.last()?.points;
        let (from, first) = (points.last()?, points.first()?);
        let closes = last.point > 0 && pointer.is_near(spot(&shape, PointAt { point: 0, ..last }), POINT_REACH);
        let at = |[x, y]: Point, [dx, dy]: Point| kurbo::Point::new(x + dx, y + dy);
        let to = shape.to_comp.inverse()?.point(self.pen_spot(pointer));
        let (to, before) = if closes { (first.at, first.before) } else { (to, [0.0; 2]) };
        Some(CubicBez::new(at(from.at, [0.0; 2]), at(from.at, from.after), at(to, before), at(to, [0.0; 2])))
    }

    pub(super) fn pen_press(&mut self, pointer: &Pointer) -> Result<Option<Kind>, EditError> {
        let growing = self.growing();
        if growing.is_none() && self.on_end(pointer)? {
            return Ok(None);
        }
        if let Some(taken) = self.pen_takes(pointer, growing.as_ref()) {
            return Ok(Some(Kind::Direct(taken)));
        }
        let drag = if let Some(shape) = growing {
            self.grow(pointer, &shape)
        } else if self.on_side(pointer)? {
            return Ok(None);
        } else {
            let target = self.draw_target();
            let inverse = self.target_matrix(target).inverse().unwrap_or(Mat3::IDENTITY);
            let spot = self.snap_point(pointer, &mut Vec::new());
            let what = What::New { drawing: self.drawing_on(target), at: inverse.point(spot), look: self.last_look() };
            Some(PenDrag { what, spot, inverse, middle: None })
        };
        let Some(mut drag) = drag else { return Ok(None) };
        if matches!(drag.what, What::New { .. }) {
            self.session.pen_from = Some(self.store.steps());
        }
        self.store.begin_drag(drag.step(), self.place())?;
        self.session.points.clear();
        let landed = match drag.run(self, None) {
            Ok(landed) => landed,
            Err(why) => {
                self.store.cancel_drag()?;
                return Err(why);
            }
        };
        if matches!(drag.what, What::New { .. }) {
            self.land(landed);
            self.session.growing = landed.shape;
            if let Some(shape) = landed.shape.and_then(|s| self.tool_shape(s)) {
                drag.inverse = shape.to_comp.inverse().unwrap_or(Mat3::IDENTITY);
            }
        }
        if let What::Close { shape, .. } = drag.what {
            self.session.growing = None;
            // What is to be followed is drawn: now it is picked, and can be moved as a whole.
            if self.holder().is_some_and(|h| self.is_trace(h)) {
                self.session.view_tool = ViewTool::Select;
                self.pick_shapes([shape]);
            }
        }
        Ok(Some(Kind::Pen(drag)))
    }

    /// A point or a handle that is there, of the line that grows or of what is picked. The two ends of the line that
    /// grows have their own meaning.
    fn pen_takes(&mut self, pointer: &Pointer, growing: Option<&ToolShape>) -> Option<DirectDrag> {
        let holder = self.holder()?;
        let last = growing.and_then(last_of);
        let picked = self.picked_shapes(holder);
        let shapes = match growing {
            Some(shape) => vec![shape.clone()],
            None => self.tool_shapes(holder).into_iter().rev().filter(|s| picked.contains(&s.id())).collect(),
        };
        let (shape, hit) = shapes.into_iter().find_map(|shape| {
            let mut open = self.picked_points(&shape);
            open.extend(last);
            let reach = POINT_REACH * pointer.pixel;
            let hit = point_at(&shape.values.path, &open, &shape.to_comp, pointer.at, reach)?;
            Some((shape, hit))
        })?;
        let is_end = last.is_some_and(|l| hit.at == l || (hit.at == PointAt { point: 0, ..l }));
        if is_end && hit.part == Part::Point { None } else { Some(self.take_point(holder, pointer, &shape, hit)) }
    }

    fn grow(&self, pointer: &Pointer, shape: &ToolShape) -> Option<PenDrag> {
        let (last, id) = (last_of(shape)?, shape.id());
        let first = PointAt { point: 0, ..last };
        let inverse = shape.to_comp.inverse()?;
        let middle = || Middle::of(self, self.store.project().holder(id)?);
        let drag = |what, spot| PenDrag { what, spot, inverse, middle: middle() };
        if last.point > 0 && pointer.is_near(spot(shape, first), POINT_REACH) {
            return Some(drag(What::Close { shape: id, first }, spot(shape, first)));
        }
        if pointer.is_near(spot(shape, last), POINT_REACH) {
            let path = Arc::clone(&shape.values.path);
            return Some(drag(What::Again { shape: id, path, last }, spot(shape, last)));
        }
        let at = self.pen_spot(pointer);
        let point = PointAt { point: last.point + 1, ..last };
        Some(drag(What::Add { shape: id, at: inverse.point(at), point }, at))
    }

    /// On the end of an open line: goes on from there.
    fn on_end(&mut self, pointer: &Pointer) -> Result<bool, EditError> {
        let Some(holder) = self.holder() else { return Ok(false) };
        let shapes = self.tool_shapes(holder);
        for shape in shapes.iter().rev() {
            let open = shape.values.path.contours.last().is_some_and(|c| !c.closed);
            let Some(last) = last_of(shape).filter(|_| open) else { continue };
            let first = PointAt { point: 0, ..last };
            let Some(end) = [last, first].into_iter().find(|e| pointer.is_near(spot(shape, *e), POINT_REACH)) else {
                continue;
            };
            let id = shape.id();
            self.pick_shapes([id]);
            if end != last {
                self.store.edit("shape.reverse", self.place(), |e| change_points(e, id, None, reverse))?;
            }
            self.session.growing = Some(id);
            return Ok(true);
        }
        Ok(false)
    }

    /// On a side of a picked shape: one more point there.
    fn on_side(&mut self, pointer: &Pointer) -> Result<bool, EditError> {
        let Some(holder) = self.holder() else { return Ok(false) };
        let (shapes, picked) = (self.tool_shapes(holder), self.picked_shapes(holder));
        let sides = shapes.iter().filter(|s| picked.contains(&s.id()));
        let near = sides.filter_map(|s| Some((s.id(), nearest(&s.values.path, &s.to_comp, pointer.at)?)));
        let near = near.filter(|(_, n)| n.distance <= super::SIDE_REACH * pointer.pixel);
        let Some((shape, near)) = near.min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance)) else {
            return Ok(false);
        };
        self.add_point(shape, near)?;
        Ok(true)
    }
}

impl PenDrag {
    fn step(&self) -> &'static str {
        match self.what {
            What::New { .. } => NEW,
            What::Add { .. } => "shape.add_point",
            What::Close { .. } => "shape.close",
            What::Again { .. } => HANDLE,
        }
    }

    pub fn moved(&mut self, app: &mut App, to: &Pointer) -> Result<(), EditError> {
        let ([x, y], [px, py]) = (self.inverse.point(to.at), self.inverse.point(self.spot));
        let way = [x - px, y - py];
        let way = if to.held.shift { eighths(way) } else { way };
        self.run(app, Some((way, to.held.alt))).map(|_| ())
    }

    /// The whole step from the start: what the press made, with the handles as they are now.
    fn run(&self, app: &mut App, pull: Pull) -> Result<Landed, EditError> {
        let (frame, auto, code) = (app.session.frame, app.session.auto_key, app.code());
        let code = code.as_ref().map(|c| -> &dyn Expressions { c.as_ref() });
        app.store.drag(|e| match &self.what {
            What::New { drawing, at, look } => {
                let path = pulled(
                    &Path { contours: vec![Contour { closed: false, points: vec![point([0.0; 2])] }] },
                    PointAt::default(),
                    pull,
                );
                let look = look.clone();
                drawing.shape(e, NewShape { form: Form::Path, position: *at, path, size: [100.0; 2], look })
            }
            What::Add { shape, at, point: new } => {
                let add = |path: &Path| {
                    let mut path = path.clone();
                    if let Some(contour) = path.contours.get_mut(new.contour) {
                        contour.points.push(point(*at));
                    }
                    pulled(&path, *new, pull)
                };
                change(e, *shape, code, self.middle.as_ref(), add)
            }
            What::Close { shape, first } => {
                let close = |path: &Path| {
                    let mut path = path.clone();
                    if let Some(contour) = path.contours.get_mut(first.contour) {
                        contour.closed = true;
                    }
                    // The way out is as it was; only the way in is new.
                    match pull {
                        Some(([x, y], _)) => set_handle(&path, *first, Part::Before, [-x, -y], false),
                        None => path,
                    }
                };
                change(e, *shape, code, self.middle.as_ref(), close)
            }
            What::Again { shape, path, last } => {
                let path = match pull {
                    Some((by, false)) => move_points(path, &[*last].into(), &Affine::translate(<(f64, f64)>::from(by))),
                    pull => pulled(&set_handle(path, *last, Part::After, [0.0; 2], false), *last, pull),
                };
                let at = Address::new(Thing::Item(*shape), "path");
                e.change_value(&at, frame, &Value::Path(Arc::new(path)), auto)?;
                Ok(Landed::default())
            }
        })
    }
}

fn point(at: Point) -> PathPoint {
    PathPoint { at, ..PathPoint::default() }
}

fn pulled(path: &Path, at: PointAt, pull: Pull) -> Path {
    let Some(([x, y], only_new)) = pull else { return path.clone() };
    let path = set_handle(path, at, Part::After, [x, y], false);
    if only_new { path } else { set_handle(&path, at, Part::Before, [-x, -y], false) }
}

fn change(
    e: &mut Edit<'_>,
    shape: ItemId,
    code: Option<&dyn Expressions>,
    middle: Option<&Middle>,
    change: impl Fn(&Path) -> Path,
) -> Result<Landed, EditError> {
    change_points(e, shape, code, change)?;
    center_path(e, shape)?;
    center_own_layer(e, shape)?;
    middle.map_or(Ok(()), |m| m.keep(e))?;
    Ok(Landed::default())
}

/// The layer that was made for this line turns and scales around the middle of it, also as it grows. One he has moved,
/// turned or keyed stays as he has it.
fn center_own_layer(e: &mut Edit<'_>, shape: ItemId) -> Result<(), EditError> {
    let project = e.project();
    let Some(Thing::Layer(id)) = project.holder(shape) else { return Ok(()) };
    let (Some(layer), Some(comp)) = (project.layer(id), project.comp_of(Thing::Layer(id))) else { return Ok(()) };
    let is_alone = project.items(Thing::Layer(id)).is_some_and(|i| i.of(Family::Shape).len() == 1);
    let place = ["anchor", "position"].map(|param| Address::layer(id, param));
    let is_plain = place.iter().all(|at| project.prop(at).is_none_or(|p| p.keys.is_empty() && p.drivers.is_empty()));
    if layer.kind != LayerKind::Vector || !is_alone || !is_plain || layer.parent.is_some() || layer.is_in_space() {
        return Ok(());
    }
    if Eval::new(project).flat_matrix(id, Moment::new(comp.id, Frame(0))) != Mat3::IDENTITY {
        return Ok(());
    }
    let Some(middle) = project.value(&Address::new(Thing::Item(shape), "position"), Frame(0)) else { return Ok(()) };
    place.iter().try_for_each(|at| e.change_value(at, Frame(0), &middle, false))
}
