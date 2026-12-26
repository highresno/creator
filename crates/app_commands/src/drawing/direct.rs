//! Picking and dragging what is there already: whole shapes with Selection; points, handles, sides and the ends of
//! gradients with Direct selection.

use super::held::sides_of;
use super::make::is_outline;
use super::snap::{caught, snapped};
use super::{DragView, GuideLine, LINE_REACH, POINT_REACH, Pointer, SIDE_REACH, ToolShape, eighths, one_way};
use crate::App;
use crate::holding::{Change, Given, Put};
use app_geom::{Mat3, Point};
use app_path::{
    Near, Part, PointAt, PointHit, bend, convert_to_path, flip, is_corner, is_smooth, move_points, nearest, point_at,
    set_handle,
};
use app_project::content::Path;
use app_project::{Address, Edit, EditError, Expressions, ItemId, LayerId, LayerKind, Thing, Value};
use app_time::Frame;
use kurbo::Affine;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

type Points = BTreeMap<ItemId, BTreeSet<PointAt>>;

/// A path as it was when the drag began.
pub(super) struct Start {
    pub shape: ItemId,
    pub path: Arc<Path>,
    /// From the comp to the shape.
    inverse: Mat3,
}

/// Let go without moving: only this one stays picked.
pub(super) enum Tap {
    Shape(ItemId),
    Layer(LayerId),
}

pub(super) enum DirectDrag {
    Shapes {
        put: Put,
        /// What of them catches with Ctrl, in the comp.
        sides: [Vec<f64>; 2],
        tap: Option<Tap>,
        step: &'static str,
    },
    Points {
        starts: Vec<(Start, BTreeSet<PointAt>)>,
        /// The point he took hold of, in the comp.
        spot: Point,
        tap: Points,
    },
    Handle {
        start: Start,
        at: PointAt,
        part: Part,
        follows: bool,
    },
    /// Alt on a point: new handles on both sides, or on a click a corner becomes smooth and the other way.
    Corner {
        start: Start,
        at: PointAt,
    },
    Side {
        start: Start,
        side: PointAt,
        t: f64,
    },
    GradientEnd {
        shape: ItemId,
        end: usize,
        line: GradientLine,
    },
    Box {
        was: Points,
        corners: Option<[Point; 2]>,
        adds: bool,
    },
}

/// The two ends of a gradient that is picked, and what its numbers count in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientLine {
    pub ends: [Point; 2],
    pub colors: [[f64; 4]; 2],
    /// From shares of the shape's box, counted from its middle, to the comp.
    to_comp: Mat3,
}

const ENDS: [&str; 2] = ["gradient_start", "gradient_end"];

/// What Direct selection finds under the pointer.
#[derive(Debug, Clone)]
pub enum Under {
    Point { shape: ToolShape, at: PointAt, part: Part },
    GradientEnd { shape: ItemId, end: usize, line: GradientLine },
    Side { shape: ToolShape, near: Near },
    Shape(ItemId),
}

pub(super) fn start(shape: &ToolShape) -> Start {
    let inverse = shape.to_comp.inverse().unwrap_or(Mat3::IDENTITY);
    Start { shape: shape.id(), path: Arc::clone(&shape.values.path), inverse }
}

/// The path of a shape on this frame. A rectangle and the like becomes points first.
pub(crate) fn put_path(
    e: &mut Edit<'_>,
    shape: ItemId,
    path: Path,
    (frame, auto_key): (Frame, bool),
    code: Option<&dyn Expressions>,
) -> Result<(), EditError> {
    convert_to_path(e, shape, code)?;
    e.change_value(&Address::new(Thing::Item(shape), "path"), frame, &Value::Path(Arc::new(path)), auto_key)
}

impl App {
    /// The top shape under a spot of the comp: the lines first, then what can be seen.
    pub fn shape_under(&self, pointer: &Pointer) -> Option<ItemId> {
        let holder = self.holder().filter(|_| !self.hides_shapes())?;
        let inverse = self.holder_matrix(holder).inverse()?;
        let [x, y] = inverse.moves(pointer.at, [LINE_REACH * pointer.pixel, 0.0]);
        self.holder_picture(holder).shape_at(inverse.point(pointer.at), x.hypot(y))
    }

    pub fn under_direct(&self, pointer: &Pointer) -> Option<Under> {
        let holder = self.holder().filter(|_| !self.hides_shapes())?;
        let picked = self.picked_shapes(holder);
        // The top one first, and before those the ones he has picked.
        let mut shapes = self.tool_shapes(holder);
        shapes.reverse();
        shapes.sort_by_key(|s| !picked.contains(&s.id()));
        let reach = POINT_REACH * pointer.pixel;
        let find = |only_handles: bool| {
            shapes.iter().find_map(|s| {
                let points = if only_handles { self.picked_points(s) } else { BTreeSet::new() };
                let hit = point_at(&s.values.path, &points, &s.to_comp, pointer.at, reach)?;
                (only_handles == (hit.part != Part::Point)).then(|| Under::Point {
                    shape: s.clone(),
                    at: hit.at,
                    part: hit.part,
                })
            })
        };
        let gradient = || {
            picked.iter().rev().find_map(|shape| {
                let line = self.gradient_line(*shape)?;
                let end = [1, 0].into_iter().find(|i| pointer.is_near(line.ends[*i], POINT_REACH))?;
                Some(Under::GradientEnd { shape: *shape, end, line })
            })
        };
        let side = || {
            let all = shapes.iter().filter_map(|s| Some((s, nearest(&s.values.path, &s.to_comp, pointer.at)?)));
            let near = all.filter(|(_, near)| near.distance <= SIDE_REACH * pointer.pixel);
            // One that is picked wins over another one that is hardly closer.
            let far = |s: &ToolShape, n: &Near| n.distance + if picked.contains(&s.id()) { 0.0 } else { pointer.pixel };
            let (shape, near) = near.min_by(|(a, m), (b, n)| far(a, m).total_cmp(&far(b, n)))?;
            Some(Under::Side { shape: shape.clone(), near })
        };
        find(true)
            .or_else(|| find(false))
            .or_else(gradient)
            .or_else(side)
            .or_else(|| self.shape_under(pointer).map(Under::Shape))
    }

    /// Where the ends of a gradient are in the comp, for a shape that has one.
    pub fn gradient_line(&self, shape: ItemId) -> Option<GradientLine> {
        let (project, now) = (self.store.project(), self.now()?);
        let (holder, item) = (project.holder(shape)?, project.item(shape)?);
        let eval = self.eval();
        let values = eval.values(Thing::Item(shape), now);
        let flows = |what: &str| matches!(&*values.choice(what), "linear" | "radial");
        let place = if is_outline(item) {
            if matches!(holder, Thing::Mask(_)) || &*values.choice("combine") != "own" {
                return None;
            }
            let picture = self.holder_picture(holder);
            let own = picture.shapes.iter().find(|s| s.shape.item == shape)?;
            (flows("fill") || flows("stroke")).then_some(())?;
            let middle = own.bounds.center();
            Affine::translate(middle.to_vec2()) * Affine::scale_non_uniform(own.bounds.width(), own.bounds.height())
        } else {
            (item.kind.as_str() == "gradient").then_some(())?;
            let (size, scale) = (values.pair("size"), values.pair("scale").map(|n| n / 100.0));
            Affine::translate(<(f64, f64)>::from(values.pair("position")))
                * Affine::rotate(values.number("rotation").to_radians())
                * Affine::scale_non_uniform(size[0] * scale[0], size[1] * scale[1])
        };
        let to_comp = self.holder_matrix(holder).after(&place.into());
        let ink = ["fill", "stroke"].into_iter().find(|i| is_outline(item) && flows(i));
        let stops = ink.and_then(|ink| match values.get(&format!("{ink}_gradient")) {
            Some(Value::Gradient(gradient)) => Some(gradient),
            _ => None,
        });
        let color = |last: bool| {
            let stops = &stops.as_ref()?.stops;
            if last { stops.last() } else { stops.first() }.map(|s| s.color)
        };
        // In a mask it goes from nothing to all.
        let colors = [color(false).unwrap_or([0.0, 0.0, 0.0, 1.0]), color(true).unwrap_or([1.0; 4])];
        Some(GradientLine { colors, ends: ENDS.map(|end| to_comp.point(values.pair(end).map(|n| n / 100.0))), to_comp })
    }

    /// Selection on a shape of the open layer or mask: a click picks it, a drag moves what the handles are around. That
    /// is the shapes that are picked, or the layer when none or all of them are. `under` = the layer there.
    pub(super) fn press_on_shape(&mut self, pointer: &Pointer, under: Option<LayerId>) -> Option<DirectDrag> {
        let adds = pointer.held.shift || pointer.held.ctrl;
        if self.has_drawings() && !adds {
            return self.press_on_drawings(pointer, under);
        }
        let (holder, shape) = (self.holder()?, self.shape_under(pointer)?);
        let was = self.picked_shapes(holder);
        let count = self.shape_items(holder).len();
        // None of several is picked: he drags the layer, and only a click goes into it.
        let is_whole = matches!(holder, Thing::Layer(_)) && was.is_empty() && count > 1 && !adds;
        if !is_whole && (adds || !was.contains(&shape)) {
            self.pick_shape(holder, shape, adds);
        }
        if adds && was.contains(&shape) {
            return None;
        }
        let is_one_of_many = !adds && was.len() > 1 && was.contains(&shape);
        self.drag_held(holder, (is_whole || is_one_of_many).then_some(Tap::Shape(shape)))
    }

    /// Several layers are picked, and he presses on one that is drawn: they all go along.
    fn press_on_drawings(&mut self, pointer: &Pointer, under: Option<LayerId>) -> Option<DirectDrag> {
        let project = self.store.project();
        let is_drawn = |l: &LayerId| project.layer(*l).is_some_and(|l| l.kind == LayerKind::Vector);
        let open = || self.open_layer().filter(|_| self.shape_under(pointer).is_some());
        let layer = under.filter(|l| self.is_target(*l) && is_drawn(l)).or_else(open)?;
        self.drag_held(Thing::Layer(layer), Some(Tap::Layer(layer)))
    }

    fn drag_held(&mut self, holder: Thing, tap: Option<Tap>) -> Option<DirectDrag> {
        self.session.last_shape = self.picked_shapes(holder).last().copied().or(self.session.last_shape);
        // In a mask, or some of the shapes of a layer: they are what is held.
        let is_layer = matches!(holder, Thing::Layer(_)) && self.moves_layers();
        let Some(held) = self.held().filter(|_| is_layer) else { return self.drag_shapes(holder, tap) };
        let step = crate::Operation::Move.step();
        Some(DirectDrag::Shapes { put: Rc::clone(&held.put), sides: sides_of(held.corners()), tap, step })
    }

    fn drag_shapes(&mut self, holder: Thing, tap: Option<Tap>) -> Option<DirectDrag> {
        let picked = self.picked_shapes(holder);
        self.session.last_shape = picked.last().copied().or(self.session.last_shape);
        let (put, sides) = self.shapes_to_move(holder);
        Some(DirectDrag::Shapes { put, sides, tap, step: "shape.move" })
    }

    pub(super) fn direct_press(
        &mut self,
        pointer: &Pointer,
        under: Option<LayerId>,
    ) -> Result<Option<DirectDrag>, EditError> {
        let adds = pointer.held.shift || pointer.held.ctrl;
        let holder = self.holder();
        let Some((holder, found)) = holder.zip(self.under_direct(pointer)) else {
            return Ok(self.press_beside(under, adds));
        };
        if let Under::Point { shape, .. } | Under::Side { shape, .. } = &found {
            if !self.session.parts.contains(&shape.id()) {
                self.pick_shape(holder, shape.id(), adds);
            }
            self.session.last_shape = Some(shape.id());
        }
        Ok(match found {
            Under::GradientEnd { shape, end, line } => Some(DirectDrag::GradientEnd { shape, end, line }),
            Under::Point { shape, at, part } => Some(self.take_point(holder, pointer, &shape, PointHit { at, part })),
            Under::Side { shape, near } => Some(DirectDrag::Side { start: start(&shape), side: near.side, t: near.t }),
            Under::Shape(shape) => {
                if adds || !self.session.parts.contains(&shape) {
                    self.pick_shape(holder, shape, adds);
                }
                self.session.points.clear();
                self.drag_shapes(holder, None)
            }
        })
    }

    /// A point is picked and moved, a handle only moved.
    pub(super) fn take_point(
        &mut self,
        holder: Thing,
        pointer: &Pointer,
        shape: &ToolShape,
        PointHit { at, part }: PointHit,
    ) -> DirectDrag {
        if part == Part::Point {
            return self.press_point(holder, pointer, shape, at);
        }
        let follows = path_point(shape, at).is_some_and(is_smooth);
        DirectDrag::Handle { start: start(shape), at, part, follows }
    }

    fn press_point(&mut self, holder: Thing, pointer: &Pointer, shape: &ToolShape, at: PointAt) -> DirectDrag {
        let only: Points = [(shape.id(), [at].into())].into();
        if pointer.held.alt {
            self.session.points = only;
            return DirectDrag::Corner { start: start(shape), at };
        }
        let mut tap = only;
        if pointer.held.shift || pointer.held.ctrl {
            tap.clone_from(&self.session.points);
            let points = tap.entry(shape.id()).or_default();
            if points.insert(at) {
                self.session.points.clone_from(&tap);
            } else {
                points.remove(&at);
            }
        } else if !self.picked_points(shape).contains(&at) {
            self.session.points.clone_from(&tap);
        }
        let shapes = self.tool_shapes(holder);
        let picked = shapes.iter().map(|s| (start(s), self.picked_points(s)));
        let starts = picked.filter(|(_, points)| !points.is_empty()).collect();
        let spot = path_point(shape, at).map_or(pointer.at, |p| shape.to_comp.point(p.at));
        DirectDrag::Points { starts, spot, tap }
    }

    /// On nothing of this layer: another layer is picked, else a box begins.
    fn press_beside(&mut self, under: Option<LayerId>, adds: bool) -> Option<DirectDrag> {
        if let Some(layer) = under.filter(|l| self.session.active != Some(*l)) {
            self.pick_one(Some(layer), false);
            return None;
        }
        Some(DirectDrag::Box { was: self.session.points.clone(), corners: None, adds: adds || under.is_some() })
    }

    /// A double click with Direct selection: a point becomes a corner or smooth, a side gets one more point there.
    pub fn direct_twice(&mut self, pointer: &Pointer) -> Result<(), EditError> {
        match self.under_direct(pointer) {
            Some(Under::Point { shape, at, part: Part::Point }) => self.flip_point(shape.id(), at),
            Some(Under::Side { shape, near }) => self.add_point(shape.id(), near),
            _ => Ok(()),
        }
    }

    pub fn flip_point(&mut self, shape: ItemId, at: PointAt) -> Result<(), EditError> {
        let Some(shape) = self.tool_shape(shape) else { return Ok(()) };
        let path = flip(&shape.values.path, at);
        self.edit_paths("shape.corner", vec![(shape.id(), path)])
    }

    /// The shapes of the open layer or mask with their picked points; only those that have some.
    pub(crate) fn with_points(&self) -> Vec<(ToolShape, BTreeSet<PointAt>)> {
        let shapes = self.holder().map(|h| self.tool_shapes(h)).unwrap_or_default().into_iter();
        let with = shapes.map(|s| {
            let points = self.picked_points(&s);
            (s, points)
        });
        with.filter(|(_, points)| !points.is_empty()).collect()
    }

    pub(crate) fn has_picked_points(&self) -> bool {
        self.session.view_tool == crate::ViewTool::Direct && !self.with_points().is_empty()
    }

    /// Is any of the picked points a corner, or smooth?
    pub(crate) fn any_picked_point(&self, corner: bool) -> bool {
        let is = |s: &ToolShape, at: &PointAt| path_point(s, *at).is_some_and(|p| is_corner(p) == corner);
        self.with_points().iter().any(|(s, points)| points.iter().any(|at| is(s, at)))
    }

    /// Every picked point becomes smooth, or a corner.
    pub(crate) fn turn_points(&mut self, smooth: bool) -> Result<(), EditError> {
        let turned = self.with_points().into_iter().map(|(shape, points)| {
            let wrong = points.into_iter().filter(|at| path_point(&shape, *at).is_some_and(|p| is_corner(p) == smooth));
            (shape.id(), wrong.fold(Path::clone(&shape.values.path), |path, at| flip(&path, at)))
        });
        let turned = turned.collect();
        self.edit_paths("shape.corner", turned)
    }

    /// In every keyframe. A shape with fewer than two points left goes too.
    pub(crate) fn delete_points(&mut self) -> Result<(), EditError> {
        let (with, frame, code) = (self.with_points(), self.session.frame, self.code());
        let code = code.as_ref().map(|c| -> &dyn Expressions { c.as_ref() });
        let (gone, less): (Vec<_>, Vec<_>) = with.iter().partition(|(s, points)| s.points().count() < points.len() + 2);
        self.store.edit("shape.delete_points", self.place(), |e| {
            for (shape, points) in less {
                convert_to_path(e, shape.id(), code)?;
                app_path::change_points(e, shape.id(), code, |path| app_path::remove(path, points))?;
            }
            let gone: Vec<_> = gone.into_iter().map(|(s, _)| Thing::Item(s.id())).collect();
            e.remove(&gone, frame)
        })?;
        self.session.points.clear();
        Ok(())
    }

    /// X over the viewer takes the picked points, else the picked shapes. `false` = there are none, so the layer goes.
    pub(crate) fn delete_drawn(&mut self) -> Result<bool, EditError> {
        if self.panel != Some(crate::keys::Panel::Viewer) || self.holder().is_none() {
            return Ok(false);
        }
        if self.has_picked_points() {
            return self.delete_points().map(|()| true);
        }
        if self.holder().is_none_or(|h| self.picked_shapes(h).is_empty()) {
            return Ok(false);
        }
        self.delete_shapes().map(|()| true)
    }

    /// In every keyframe, so the shape never jumps.
    pub fn add_point(&mut self, shape: ItemId, near: Near) -> Result<(), EditError> {
        let code = self.code();
        self.store.edit("shape.add_point", self.place(), |e| {
            let insert = |path: &Path| app_path::insert(path, near.side, near.t);
            app_path::change_points(e, shape, code.as_ref().map(|c| -> &dyn Expressions { c.as_ref() }), insert)
        })?;
        let new = PointAt { point: near.side.point + 1, ..near.side };
        self.session.points = [(shape, [new].into())].into();
        Ok(())
    }

    pub(super) fn edit_paths(&mut self, step: &'static str, paths: Vec<(ItemId, Path)>) -> Result<(), EditError> {
        let (when, code) = ((self.session.frame, self.session.auto_key), self.code());
        let code = code.as_ref().map(|c| -> &dyn Expressions { c.as_ref() });
        let change =
            |e: &mut Edit<'_>| paths.into_iter().try_for_each(|(shape, path)| put_path(e, shape, path, when, code));
        if self.store.is_dragging() { self.store.drag(change) } else { self.store.edit(step, self.place(), change) }
    }
}

pub(super) fn path_point(shape: &ToolShape, at: PointAt) -> Option<&app_project::content::PathPoint> {
    shape.values.path.contours.get(at.contour)?.points.get(at.point)
}

impl DirectDrag {
    fn step(&self) -> &'static str {
        match self {
            Self::Shapes { step, .. } => step,
            Self::Points { .. } => "shape.move_points",
            Self::Handle { .. } | Self::Corner { .. } => "shape.handle",
            Self::Side { .. } => "shape.side",
            Self::GradientEnd { .. } => "shape.gradient",
            Self::Box { .. } => "shape.pick",
        }
    }

    pub fn moved(
        &mut self,
        app: &mut App,
        from: &Pointer,
        to: &Pointer,
        guides: &mut Vec<GuideLine>,
    ) -> Result<(), EditError> {
        if let Self::Box { was, corners, adds } = self {
            *corners = Some([from.at, to.at]);
            pick_in_box(app, [from.at, to.at], if *adds { Some(was) } else { None });
            return Ok(());
        }
        if !app.store.is_dragging() {
            app.store.begin_drag(self.step(), app.place())?;
        }
        let by = to.from(from.at);
        let by = if to.held.shift { one_way(by) } else { by };
        let (frame, auto) = (app.session.frame, app.session.auto_key);
        // Where the pointer is from a point, in the shape's own pixels.
        let pull = |start: &Start, at: PointAt| {
            let point = start.path.contours.get(at.contour).and_then(|c| c.points.get(at.point));
            let ([x, y], [px, py]) = (start.inverse.point(to.at), point.map_or([0.0; 2], |p| p.at));
            let way = [x - px, y - py];
            if to.held.shift { eighths(way) } else { way }
        };
        match self {
            Self::Shapes { put, sides, .. } => {
                let by = if to.held.ctrl { caught(app, sides, by, to.pixel, guides) } else { by };
                app.store.drag(|e| put(e, Change::Move(by, Given::Hand)))
            }
            Self::Points { starts, spot, .. } => {
                let by = if to.held.ctrl { snapped_move(app, *spot, by, to.pixel, starts, guides) } else { by };
                let moved = starts.iter().map(|(start, picked)| {
                    let by = start.inverse.moves(from.at, by);
                    (start.shape, move_points(&start.path, picked, &Affine::translate(<(f64, f64)>::from(by))))
                });
                let moved = moved.collect();
                app.edit_paths("", moved)
            }
            Self::Handle { start, at, part, follows } => {
                let follows = *follows && !to.held.alt;
                let path = set_handle(&start.path, *at, *part, pull(start, *at), follows);
                app.edit_paths("", vec![(start.shape, path)])
            }
            Self::Corner { start, at } => {
                let [x, y] = pull(start, *at);
                let path = set_handle(&start.path, *at, Part::After, [x, y], false);
                let path = set_handle(&path, *at, Part::Before, [-x, -y], false);
                app.edit_paths("", vec![(start.shape, path)])
            }
            Self::Side { start, side, t } => {
                let path = bend(&start.path, *side, *t, start.inverse.moves(from.at, by));
                app.edit_paths("", vec![(start.shape, path)])
            }
            Self::GradientEnd { shape, end, line } => {
                let at = app.snap_point(to, guides);
                let Some(inverse) = line.to_comp.inverse() else { return Ok(()) };
                let value = Value::Pair(inverse.point(at).map(|n| (n * 1000.0).round() / 10.0));
                let at = Address::new(Thing::Item(*shape), ENDS[*end]);
                app.store.drag(|e| e.change_value(&at, frame, &value, auto))
            }
            Self::Box { .. } => Ok(()),
        }
    }

    pub fn end(self, app: &mut App, moved: bool) -> Result<(), EditError> {
        if app.store.is_dragging() {
            return app.store.end_drag();
        }
        match self {
            _ if moved => {}
            Self::Shapes { tap: Some(Tap::Shape(shape)), .. } => app.pick_shapes([shape]),
            Self::Shapes { tap: Some(Tap::Layer(layer)), .. } => app.pick_one(Some(layer), false),
            Self::Points { tap, .. } => app.session.points = tap,
            Self::Corner { start, at } => return app.flip_point(start.shape, at),
            Self::Side { .. } => app.session.points.clear(),
            Self::Box { was, adds, .. } => {
                app.session.points.clear();
                // The first click beside everything lets go of the points, the next one of the layer.
                if was.is_empty() && !adds {
                    app.pick([]);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn view(&self) -> DragView {
        let box_ = if let Self::Box { corners, .. } = self { *corners } else { None };
        DragView { box_, ..DragView::default() }
    }
}

fn snapped_move(
    app: &App,
    spot: Point,
    by: Point,
    pixel: f64,
    starts: &[(Start, BTreeSet<PointAt>)],
    guides: &mut Vec<GuideLine>,
) -> Point {
    let others = app.holder().map(|h| app.tool_shapes(h)).unwrap_or_default();
    let is_moving =
        |shape: &ToolShape, at: PointAt| starts.iter().any(|(s, p)| s.shape == shape.id() && p.contains(&at));
    let [x, y] = snapped([spot[0] + by[0], spot[1] + by[1]], pixel, &app.lines_to_snap(), &others, is_moving, guides);
    [x - spot[0], y - spot[1]]
}

fn pick_in_box(app: &mut App, [[ax, ay], [bx, by]]: [Point; 2], keep: Option<&Points>) {
    let Some(holder) = app.holder() else { return };
    let inside = |[x, y]: Point| (ax.min(bx)..=ax.max(bx)).contains(&x) && (ay.min(by)..=ay.max(by)).contains(&y);
    let picked = app.tool_shapes(holder).into_iter().map(|shape| {
        let mut points = keep.and_then(|k| k.get(&shape.id())).cloned().unwrap_or_default();
        points.extend(shape.points().filter(|(_, at)| inside(*at)).map(|(at, _)| at));
        (shape.id(), points)
    });
    let picked: Points = picked.filter(|(_, points)| !points.is_empty()).collect();
    if !picked.is_empty() {
        app.pick_shapes(picked.keys().copied());
    }
    app.session.points = picked;
}
