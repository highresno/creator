//! The handles, and G, S and R, on picked shapes and on picked points: the same as on layers.

use super::direct::{Start, put_path, start};
use super::{Middle, ToolShape};
use crate::holding::{Change, Held, Put};
use crate::places::{around, follows};
use crate::{App, ViewTool, Way};
use app_geom::{Mat3, NEAREST, Point, tenths};
use app_path::{PointAt, move_points, outline, outline_bounds};
use app_project::{Address, Edit, EditError, Expressions, ItemId, LayerId, LayerKind, Thing, Value};
use app_time::Frame;
use kurbo::{Affine, Rect};
use std::collections::BTreeSet;
use std::rc::Rc;

/// A shape as it was when it was taken hold of: what he wrote or keyed.
struct Was {
    shape: ItemId,
    position: Point,
    /// Where it is seen: an expression may put it somewhere else.
    seen: Point,
    scale: Point,
    turn: f64,
}

/// Points of one shape, and where the shape lies on its layer.
struct Points {
    start: Start,
    picked: BTreeSet<PointAt>,
    place: Affine,
}

/// What a change does to shapes: they are moved, grown and turned around one spot on their layer.
struct Step {
    around: Point,
    by: Point,
    grow: Point,
    turn: f64,
}

impl Step {
    /// `now` = how large it is now, in percent.
    fn of(change: Change, around: Point, now: Point, to_comp: &Mat3) -> Self {
        let still = Self { around, by: [0.0; 2], grow: [1.0; 2], turn: 0.0 };
        let times = |to: f64, was: f64| if was == 0.0 { 1.0 } else { to / was };
        let along = |[x, y]: Point| {
            let [from_x, from_y] = to_comp.point(around);
            let to = to_comp.inverse().map_or(around, |m| m.point([from_x + x, from_y + y]));
            [to[0] - around[0], to[1] - around[1]]
        };
        match change {
            Change::Move(by, _) => Self { by: along(by), ..still },
            Change::Shift([x, y, _], _) => Self { by: [x, y], ..still },
            Change::Grow(grow) => Self { grow, ..still },
            Change::GrowTo(percent, None) => Self { grow: [times(percent, now[0]); 2], ..still },
            Change::GrowTo(percent, Some(Way::X)) => Self { grow: [times(percent, now[0]), 1.0], ..still },
            Change::GrowTo(percent, Some(Way::Y)) => Self { grow: [1.0, times(percent, now[1])], ..still },
            Change::Turn(turn) | Change::Tilt(_, turn) => Self { turn, ..still },
            // They are flat, and have no anchor of their own.
            Change::GrowTo(_, Some(Way::Z)) | Change::Deepen(_) | Change::Anchor(_) => still,
        }
    }

    fn matrix(&self) -> Affine {
        let [x, y] = self.around;
        let [by_x, by_y] = self.by;
        Affine::translate((x + by_x, y + by_y))
            * Affine::rotate(self.turn.to_radians())
            * Affine::scale_non_uniform(self.grow[0], self.grow[1])
            * Affine::translate((-x, -y))
    }
}

impl Was {
    fn put(&self, e: &mut Edit<'_>, step: &Step, frame: Frame, auto: bool) -> Result<(), EditError> {
        let to = step.matrix() * kurbo::Point::new(self.seen[0], self.seen[1]);
        let by = [to.x - self.seen[0], to.y - self.seen[1]];
        let position = [0, 1].map(|i| tenths(self.position[i] + by[i]));
        let values = [
            ("position", Value::Pair(position), by[0].hypot(by[1]) > 1e-6),
            ("scale", Value::Pair([0, 1].map(|i| tenths(self.scale[i] * step.grow[i]))), step.grow != [1.0; 2]),
            ("rotation", Value::Number(tenths(self.turn + step.turn)), step.turn != 0.0),
        ];
        for (param, value, is_changed) in values {
            let at = Address::new(Thing::Item(self.shape), param);
            if is_changed && e.project().prop(&at).is_some_and(|p| !follows(p)) {
                e.change_value(&at, frame, &value, auto)?;
            }
        }
        Ok(())
    }
}

impl App {
    /// What the handles are on: picked points or shapes, else the picked layers. While he draws there are none.
    pub fn held(&self) -> Option<Held> {
        match self.session.view_tool {
            ViewTool::Select if self.has_drawings() => self.held_layers(),
            ViewTool::Select => self.held_drawing().or_else(|| self.held_shapes()).or_else(|| self.held_layers()),
            ViewTool::Direct => self.held_points().or_else(|| self.held_shapes()).or_else(|| self.held_layers()),
            _ => self.held_drawing().or_else(|| self.held_layers()),
        }
    }

    /// A vector layer is open and others are picked with it: what he does then is done to layers, never to shapes.
    pub(super) fn has_drawings(&self) -> bool {
        matches!(self.holder(), Some(Thing::Layer(_))) && self.targets().len() > 1
    }

    /// A track lies where the film is: only what is drawn on it can be moved.
    pub(super) fn is_trace(&self, holder: Thing) -> bool {
        let Thing::Layer(id) = holder else { return false };
        self.store.project().layer(id).is_some_and(|l| l.kind == LayerKind::Trace)
    }

    /// The film of the track he works on.
    pub(super) fn traced_film(&self) -> Option<LayerId> {
        let holder = self.holder().filter(|h| self.is_trace(*h))?;
        let Thing::Layer(trace) = holder else { return None };
        self.store.project().layer(trace)?.parent
    }

    /// With Selection a drag on a shape of the open layer moves layers: only one or some of several shapes go by themselves.
    pub(super) fn moves_layers(&self) -> bool {
        let Some(holder) = self.holder() else { return false };
        if self.is_trace(holder) {
            return false;
        }
        let (all, picked) = (self.shape_items(holder).len(), self.picked_shapes(holder).len());
        self.has_drawings() || all == 1 || picked == 0 || picked == all
    }

    /// A vector layer that has one shape, or of which all are picked. Then he means the layer: it is moved and turned,
    /// so its anchor comes along. It is the shapes that grow, around that anchor, for then the stroke stays as wide.
    fn held_drawing(&self) -> Option<Held> {
        let is_drawing = |h: &Thing| matches!(h, Thing::Layer(_)) && !self.is_trace(*h) && !self.has_drawings();
        let holder = self.holder().filter(is_drawing)?;
        let all: Vec<_> = self.shape_items(holder).iter().map(|s| s.id).collect();
        (all.len() == 1 || (!all.is_empty() && self.picked_shapes(holder).len() == all.len())).then_some(())?;
        let layer = self.held_layers()?;
        let (whole, own) = self.around_shapes(holder, &self.tool_shapes(holder), Some(layer.anchor))?;
        let (grow, others) = (self.put_shapes(holder, &all, layer.anchor, own.scale), Rc::clone(&layer.put));
        let put: Put = Rc::new(move |e, change| match change {
            Change::Grow(_) | Change::GrowTo(_, None | Some(Way::X | Way::Y)) => grow(e, change),
            _ => others(e, change),
        });
        let shapes = self.held_around(whole, own, put)?;
        let Held { bounds, matrix, axes, anchor, scale, put, .. } = shapes;
        Some(Held { bounds, matrix, axes, anchor, scale, put, ..layer })
    }

    /// Around what is picked of a picked layer: its picked shapes, or all of it.
    pub fn picked_outline(&self, layer: LayerId) -> Option<Vec<Point>> {
        // Shapes are only picked in one layer. Whether it is this one is known at once, what is picked of them is not.
        let is_holder = self.holder() == Some(Thing::Layer(layer)) && !self.has_drawings();
        let held = || self.held_drawing().or_else(|| self.held_shapes());
        let shapes = is_holder.then(held).flatten().filter(|h| h.has_box);
        shapes.map(|h| h.corners().to_vec()).or_else(|| self.layer_outline(layer))
    }

    /// The handles are seen on what is held: with Direct selection only when they are on points, and not while he draws.
    pub fn has_handles(&self) -> bool {
        match self.session.view_tool {
            ViewTool::Select | ViewTool::Text => true,
            ViewTool::Direct => self.held_points().is_some(),
            _ => false,
        }
    }

    pub(crate) fn held_shapes(&self) -> Option<Held> {
        let holder = self.holder()?;
        let picked = self.picked_shapes(holder);
        let shapes: Vec<_> = self.tool_shapes(holder).into_iter().filter(|s| picked.contains(&s.id())).collect();
        let (whole, own) = self.around_shapes(holder, &shapes, None)?;
        let put = self.put_shapes(holder, &picked, own.spot, own.scale);
        self.held_around(whole, own, put)
    }

    /// The box of these shapes, and what it stands around: `anchor`, in pixels of the layer, else their own middle. One
    /// alone has the box along its own sides.
    fn around_shapes(&self, holder: Thing, shapes: &[ToolShape], anchor: Option<Point>) -> Option<(Rect, Around)> {
        let place = self.holder_matrix(holder);
        let bounds = |path: &app_project::content::Path, by: Affine| outline_bounds(&(by * outline(path)));
        if let [shape] = shapes {
            let (seen, written) = (&shape.values, self.eval());
            let now = self.now()?;
            let number = |param| written.value(&Address::new(Thing::Item(seen.item), param), now);
            let scale = number("scale").and_then(|v| v.pair()).unwrap_or([100.0; 2]);
            let turn = number("rotation").and_then(|v| v.number()).unwrap_or(0.0);
            let spot = anchor.unwrap_or(seen.position);
            let axes = place.after(&Mat3::moved(spot)).after(&Mat3::rotated(turn));
            // One without any size has no place in it for the anchor.
            let is_whole = anchor.is_some() && seen.place.determinant().abs() > 1e-12;
            let own =
                if is_whole { seen.place.inverse() * kurbo::Point::new(spot[0], spot[1]) } else { kurbo::Point::ZERO };
            let own = Around { matrix: shape.to_comp, axes, anchor: [own.x, own.y], spot, scale, turn };
            return Some((bounds(&seen.path, Affine::IDENTITY)?, own));
        }
        let boxes = shapes.iter().filter_map(|s| bounds(&s.values.path, s.values.place));
        let whole = boxes.reduce(|a, b| a.union(b))?;
        let Some(spot) = anchor else { return Some(in_middle(whole, &place)) };
        let axes = place.after(&Mat3::moved(spot));
        Some((whole, Around { matrix: place, axes, anchor: spot, spot, scale: [100.0; 2], turn: 0.0 }))
    }

    /// Changes these shapes of it, `around` a spot on the layer.
    fn put_shapes(&self, holder: Thing, shapes: &[ItemId], around: Point, now: Point) -> Put {
        let (project, place) = (self.store.project(), self.holder_matrix(holder));
        let (frame, auto) = (self.session.frame, self.session.auto_key);
        let was = |shape: ItemId| {
            let at = |param| Address::new(Thing::Item(shape), param);
            let value = |param| project.value(&at(param), frame);
            let position = value("position")?.pair()?;
            Some(Was {
                shape,
                position,
                seen: self.eval().value(&at("position"), self.now()?).and_then(|v| v.pair()).unwrap_or(position),
                scale: value("scale").and_then(|v| v.pair()).unwrap_or([100.0; 2]),
                turn: value("rotation").and_then(|v| v.number()).unwrap_or(0.0),
            })
        };
        let all: Vec<Was> = shapes.iter().copied().filter_map(was).collect();
        let middle = Middle::of(self, holder);
        Rc::new(move |e, change| {
            let step = Step::of(change, around, now, &place);
            all.iter().try_for_each(|was| was.put(e, &step, frame, auto))?;
            middle.iter().try_for_each(|m| m.keep(e))
        })
    }

    /// What moves the picked shapes, and what of them catches on lines: the sides and the middle of the box around them.
    pub(super) fn shapes_to_move(&self, holder: Thing) -> (Put, [Vec<f64>; 2]) {
        let sides = self.held_shapes().map(|h| sides_of(h.corners()));
        (self.put_shapes(holder, &self.picked_shapes(holder), [0.0; 2], [100.0; 2]), sides.unwrap_or_default())
    }

    /// Picked points, when there is more than one: a single one is only moved.
    fn held_points(&self) -> Option<Held> {
        let holder = self.holder()?;
        let shapes = self.tool_shapes(holder);
        let all =
            shapes.iter().map(|s| Points { start: start(s), picked: self.picked_points(s), place: s.values.place });
        let all: Vec<Points> = all.filter(|p| !p.picked.is_empty()).collect();
        let spots = all.iter().flat_map(|p| {
            let at = |at: &PointAt| Some(p.start.path.contours.get(at.contour)?.points.get(at.point)?.at);
            p.picked.iter().filter_map(at).map(|[x, y]| p.place * kurbo::Point::new(x, y))
        });
        let spots: Vec<_> = spots.collect();
        let (first, _) = spots.split_first().filter(|(_, more)| !more.is_empty())?;
        let whole = spots.iter().fold(Rect::from_points(*first, *first), |all, spot| all.union_pt(*spot));
        let place = self.holder_matrix(holder);
        let (whole, own) = in_middle(whole, &place);
        let middle = own.spot;
        let (frame, code) = ((self.session.frame, self.session.auto_key), self.code());
        let put = move |e: &mut Edit<'_>, change: Change| {
            let by = Step::of(change, middle, [100.0; 2], &place).matrix();
            all.iter().filter(|p| p.place.determinant().abs() > 1e-12).try_for_each(|p| {
                let path = move_points(&p.start.path, &p.picked, &(p.place.inverse() * by * p.place));
                put_path(e, p.start.shape, path, frame, code.as_deref().map(|c| c as &dyn Expressions))
            })
        };
        self.held_around(whole, own, Rc::new(put))
    }

    fn held_around(&self, whole: Rect, own: Around, put: Put) -> Option<Held> {
        let bounds = [whole.x0, whole.y0, whole.x1, whole.y1];
        let corners = [[whole.x0, whole.y0], [whole.x1, whole.y0], [whole.x1, whole.y1], [whole.x0, whole.y1]];
        let is_there =
            |p: &Point| own.matrix.depth(*p) >= NEAREST && own.matrix.point(*p).iter().all(|n| n.is_finite());
        corners.iter().all(is_there).then_some(())?;
        Some(Held {
            bounds,
            has_box: true,
            matrix: own.matrix,
            axes: own.axes,
            layer: self.open_layer()?,
            anchor: own.anchor,
            scale: own.scale,
            turn: own.turn,
            has_anchor: false,
            is_mirrored: own.axes.is_mirrored(),
            deep: None,
            put,
        })
    }
}

/// The sides and the middle of the box around these corners, across and down.
pub(super) fn sides_of(corners: [Point; 4]) -> [Vec<f64>; 2] {
    let sides = |[x0, y0, x1, y1]: [f64; 4]| [vec![x0, f64::midpoint(x0, x1), x1], vec![y0, f64::midpoint(y0, y1), y1]];
    around(corners).map(sides).unwrap_or_default()
}

/// What a box of handles stands around, as `Held` has it.
struct Around {
    matrix: Mat3,
    axes: Mat3,
    anchor: Point,
    /// The same spot, in pixels of the layer.
    spot: Point,
    scale: Point,
    turn: f64,
}

/// Several things have one box around them all, which is grown and turned around its middle.
fn in_middle(whole: Rect, place: &Mat3) -> (Rect, Around) {
    let middle = [whole.center().x, whole.center().y];
    let matrix = place.after(&Mat3::moved(middle));
    let own = Around { matrix, axes: matrix, anchor: [0.0; 2], spot: middle, scale: [100.0; 2], turn: 0.0 };
    (whole - whole.center().to_vec2(), own)
}
