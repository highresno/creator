//! Moving, scaling and turning everything that is picked together, flat in the picture or in space.

use crate::places::{Bounds, corners, follows};
use crate::{App, Way};
use app_geom::space::{Parts, Space, Spot, View, dot};
use app_geom::{Mat3, NEAREST, Point, tenths};
use app_project::schema::LOOK_AT;
use app_project::{Address, Edit, EditError, LayerId, LayerKind, Thing, Value};
use app_time::Frame;
use std::rc::Rc;

/// What is done to everything held, counted from where it was when it was taken hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// This far in the picture. What stands in space keeps its distance to who looks.
    Move(Point, Given),
    /// This far in the space of the comp.
    Shift(Spot, Given),
    /// So many times larger along its own axes, around its anchor. What has no size gets as many percent as another gets
    /// more.
    Grow(Point),
    /// This many percent wide or high, with the same shape as before; only the way named.
    GrowTo(f64, Option<Way>),
    /// So many times deeper: what hangs on it is spread away from it, or drawn together.
    Deepen(f64),
    /// So many degrees more, clockwise.
    Turn(f64),
    /// So many degrees more around one of the axes that lie in the picture.
    Tilt(Way, f64),
    /// The anchor goes this far in its own picture. What is seen stays where it is.
    Anchor(Point),
}

/// Where a change comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    /// It lands on whole pixels of the comp.
    Hand,
    /// He wrote it, so it goes just as far.
    Number,
}

impl Change {
    fn is_nothing(self) -> bool {
        match self {
            Self::Move(by, _) | Self::Anchor(by) => by == [0.0; 2],
            Self::Shift(by, _) => by == [0.0; 3],
            Self::Grow(by) => by == [1.0; 2],
            Self::Deepen(by) => by == 1.0,
            Self::Turn(by) | Self::Tilt(_, by) => by == 0.0,
            Self::GrowTo(..) => false,
        }
    }
}

pub(crate) type Put = Rc<dyn Fn(&mut Edit<'_>, Change) -> Result<(), EditError>>;

/// What the handles in the viewer are around: the one layer that shows the handles, and a way to do the same to all that
/// is picked.
#[derive(Clone)]
pub struct Held {
    /// Its box in its own picture.
    pub bounds: Bounds,
    /// A camera has no box, and what is partly behind who looks can not show one.
    pub has_box: bool,
    /// From its own picture to the picture he sees.
    pub matrix: Mat3,
    /// Its axes as they lie there, from the anchor, before its own scale.
    pub axes: Mat3,
    /// The layer it is, or is on.
    pub layer: LayerId,
    /// In its own picture.
    pub anchor: Point,
    /// In percent, as the fields show it.
    pub scale: Point,
    /// In degrees, whole turns and all.
    pub turn: f64,
    /// Things without an anchor of their own turn around their middle.
    pub has_anchor: bool,
    /// In a mirrored parent, and seen from behind, it turns the other way.
    pub is_mirrored: bool,
    /// How it stands in space. `None` = it is flat.
    pub deep: Option<Deep>,
    /// The name of the step for undo, without what is done: `step.<name>_move`.
    pub put: Put,
}

/// Something held that stands in space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deep {
    /// From where he sees it.
    pub view: View,
    /// Where its anchor is.
    pub spot: Spot,
    /// Its numbers, as the fields show them.
    pub parts: Parts,
    pub is_camera: bool,
    /// It is the camera he looks through.
    pub is_own: bool,
    /// It has a place in the picture where its axes can be taken hold of. A camera has one only from outside.
    pub has_arrows: bool,
    /// A camera that always faces something can not be tilted.
    pub can_tilt: bool,
    /// Something hangs on it that is spread when it gets deeper. A picture by itself has no depth.
    pub has_depth: bool,
}

/// How something that goes one way in space runs in the picture he sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    /// How far it goes in the picture for each pixel of the comp.
    pub by: Point,
    /// It points nearly straight at or away from who looks, so `by` is made up: up and to the right.
    pub is_made_up: bool,
}

impl Deep {
    pub fn run(&self, way: Way) -> Run {
        let (view, unit) = (&self.view, way.unit());
        let ahead = view.place().z;
        let plus = |at: Spot, way: Spot, n: f64| {
            let ([ax, ay, az], [x, y, z]) = (at, way);
            [ax + x * n, ay + y * n, az + z * n]
        };
        // What he looks through has no place in the picture. It moves as something in front of it would, the other way.
        let is_too_near = view.depth(self.spot) <= view.distance * NEAREST;
        let at = if is_too_near { plus(self.spot, ahead, view.distance) } else { self.spot };
        let far = view.depth(at) / view.distance;
        let step = far * 0.01;
        let ends = view.project(at).zip(view.project(plus(at, unit, step)));
        let by = ends.map_or([0.0; 2], |([ax, ay], [bx, by])| [(bx - ax) / step, (by - ay) / step]);
        let [x, y] = by;
        if x.hypot(y) * far >= 0.3 {
            return Run { by, is_made_up: false };
        }
        let sign = if dot(ahead, unit) >= 0.0 { 1.0 } else { -1.0 };
        let part = std::f64::consts::FRAC_1_SQRT_2 * sign / far;
        Run { by: [part, -part], is_made_up: true }
    }

    /// Where the anchor is in the picture he sees. What he looks through is turned around the middle of it.
    pub fn pivot(&self) -> Point {
        self.view.project(self.spot).filter(|_| !self.is_own).unwrap_or(self.view.middle)
    }
}

impl Held {
    /// Takes them there, live. `App::store` ends or cancels it.
    pub fn change(&self, app: &mut App, step: &'static str, change: Change) -> Result<(), EditError> {
        if !app.store.is_dragging() {
            app.store.begin_drag(step, app.place())?;
        }
        // Taken hold of but not moved: nothing is written, also with auto key on.
        app.store.drag(|e| if change.is_nothing() { Ok(()) } else { (self.put)(e, change) })
    }

    pub fn corners(&self) -> [Point; 4] {
        corners(&self.matrix, self.bounds)
    }

    /// Where the anchor is in the picture he sees.
    pub fn pivot(&self) -> Point {
        self.deep.map_or_else(|| self.matrix.point(self.anchor), |deep| deep.pivot())
    }
}

/// A layer as it was when it was taken hold of.
#[derive(Clone, Copy)]
pub(crate) struct Start {
    layer: LayerId,
    /// What he wrote or keyed. What is changed starts from this, so an expression on it is not counted twice.
    written: Values,
    /// What is seen.
    seen: Values,
    /// One it hangs on is moved too and takes it along.
    carried: bool,
    above: Above,
}

/// From where the position of a layer is counted.
#[derive(Clone, Copy)]
enum Above {
    /// To the comp, and back.
    Flat(Mat3, Mat3),
    /// The way back from the space of the comp, from where it is seen, and where its anchor is.
    Space { back: Space, view: View, spot: Spot },
}

#[derive(Clone, Copy)]
struct Values {
    position: Point,
    scale: Point,
    turn: f64,
    anchor: Point,
    /// What only something in space has, else as if it lay flat.
    away: f64,
    deep: f64,
    tilt: Point,
}

impl Values {
    fn read(value: impl Fn(&str) -> Option<Value>) -> Option<Self> {
        let number = |param: &str, else_: f64| value(param).and_then(|v| v.number()).unwrap_or(else_);
        // A camera has no anchor and no scale.
        let pair = |param: &str, else_: Point| value(param).and_then(|v| v.pair()).unwrap_or(else_);
        Some(Self {
            position: value("position")?.pair()?,
            scale: pair("scale", [100.0; 2]),
            turn: value("rotation")?.number()?,
            anchor: pair("anchor", [0.0; 2]),
            away: number("position_z", 0.0),
            deep: number("scale_z", 100.0),
            tilt: [number("rotation_x", 0.0), number("rotation_y", 0.0)],
        })
    }
}

/// How far it goes, so that it lands on a whole pixel. What does not move keeps its parts of one.
fn to_whole(was: f64, by: f64) -> f64 {
    if by.abs() < 1e-4 { 0.0 } else { (was + by).round() - was }
}

/// Without what working it out adds far behind the point.
fn plus(was: f64, by: f64) -> f64 {
    if by.abs() < 1e-9 { was } else { ((was + by) * 1e6).round() / 1e6 }
}

/// So many times larger.
fn grown(was: f64, by: f64) -> f64 {
    tenths(if was == 0.0 { ((by - 1.0) * 100.0).max(0.0) } else { was * by })
}

impl App {
    /// The picked layers, ready to be moved. The active one shows the handles, if it can be changed.
    pub fn held_layers(&self) -> Option<Held> {
        let is_free = self.free_view().is_some();
        let project = self.store.project();
        let can_be_held = |id: &LayerId| {
            let Some(layer) = project.layer(*id) else { return false };
            (layer.is_in_space() || !is_free) && (layer.kind == LayerKind::Camera || self.layer_box(*id).is_some())
        };
        let targets: Vec<_> = self.targets().into_iter().filter(can_be_held).collect();
        let lead = self.session.active.filter(|a| targets.contains(a)).or(targets.last().copied())?;
        let (frame, auto) = (self.session.frame, self.session.auto_key);
        let all: Vec<_> = targets.iter().filter_map(|l| self.start(*l, &targets)).collect();
        let own = *all.iter().find(|s| s.layer == lead)?;
        let deep = self.deep(&own);
        let axes = match (own.above, deep) {
            (Above::Flat(above, _), _) => {
                above.after(&Mat3::moved(own.seen.position)).after(&Mat3::rotated(own.seen.turn))
            }
            (Above::Space { back, view, .. }, Some(deep)) if !deep.is_camera => {
                let own = Space { at: deep.parts.position, ..Space::turned(deep.parts.turn) };
                view.matrix(&back.inverse().unwrap_or(Space::IDENTITY).after(&own))
            }
            _ => Mat3::IDENTITY,
        };
        Some(Held {
            bounds: self.layer_box(lead).unwrap_or_default(),
            has_box: self.layer_corners(lead).is_some(),
            matrix: self.seen_matrix(lead)?,
            axes,
            is_mirrored: axes.is_mirrored(),
            layer: lead,
            anchor: own.seen.anchor,
            scale: own.seen.scale,
            turn: own.seen.turn,
            has_anchor: true,
            deep,
            put: Rc::new(move |e, change| all.iter().try_for_each(|s| s.put(e, change, frame, auto))),
        })
    }

    fn deep(&self, start: &Start) -> Option<Deep> {
        let Above::Space { view, spot, .. } = start.above else { return None };
        let (project, now) = (self.store.project(), self.now()?);
        let (comp, layer) = (self.comp()?, project.layer(start.layer)?);
        let is_camera = layer.kind == LayerKind::Camera;
        let is_aimed = || {
            let at = Address::layer(layer.id, LOOK_AT);
            matches!(project.prop(&at).map(|p| &p.base), Some(Value::Ref(Some(Thing::Layer(to)))) if comp.layer(*to).is_some())
        };
        Some(Deep {
            view,
            spot,
            parts: self.eval().space_parts(layer.id, now),
            is_camera,
            is_own: self.free_view().is_none() && self.eval().camera(comp, now) == Some(layer.id),
            can_tilt: !is_camera || !is_aimed(),
            has_arrows: (!is_camera || self.free_view().is_some()) && view.depth(spot) > view.distance * NEAREST,
            has_depth: crate::space_cmds::has_depth(project, layer.id),
        })
    }

    /// `moved` = all that are moved together.
    pub(crate) fn start(&self, layer: LayerId, moved: &[LayerId]) -> Option<Start> {
        let (eval, now, project) = (self.eval(), self.now()?, self.store.project());
        let written =
            |param: &str| Some(project.prop(&Address::layer(layer, param))?.keyed_value(self.session.frame.0 as f64));
        let own = project.layer(layer)?;
        let comp = project.comp_of(Thing::Layer(layer))?;
        let above = if own.is_in_space() {
            let place = own.parent.map_or(Space::IDENTITY, |p| eval.space(p, now));
            let back = place.inverse().unwrap_or(Space::IDENTITY);
            Above::Space { back, view: self.seen_from()?, spot: eval.anchor_spot(layer, now) }
        } else {
            let above = own.parent.map_or(Mat3::IDENTITY, |p| eval.flat_matrix(p, now));
            Above::Flat(above, above.inverse().unwrap_or(Mat3::IDENTITY))
        };
        Some(Start {
            layer,
            written: Values::read(written)?,
            seen: Values::read(|param| eval.value(&Address::layer(layer, param), now))?,
            carried: own.parent.is_some_and(|p| comp.hangs_on(p, moved)),
            above,
        })
    }

    /// The anchors go to the middle of what they belong to, which stays where it is.
    pub(crate) fn center_anchors(&mut self) -> Result<(), EditError> {
        self.center_these(&self.off_center(), "layer.center_anchor", None, self.session.auto_key)
    }

    /// `off` = how far each is from the middle, `join` as for `Store::edit_joined`.
    pub(crate) fn center_these(
        &mut self,
        off: &[(LayerId, Point)],
        step: &'static str,
        join: Option<u64>,
        auto: bool,
    ) -> Result<(), EditError> {
        let frame = self.session.frame;
        let all: Vec<_> = off.iter().filter_map(|(l, by)| Some((self.start(*l, &[])?, *by))).collect();
        self.store.edit_joined(step, self.place(), join, |e| {
            all.iter().try_for_each(|(start, by)| start.put(e, Change::Anchor(*by), frame, auto))
        })
    }

    /// The targets whose anchor is not in the middle, and how far it is to there.
    pub(crate) fn off_center(&self) -> Vec<(LayerId, Point)> {
        self.off_center_of(self.targets())
    }

    pub(crate) fn off_center_of(&self, layers: impl IntoIterator<Item = LayerId>) -> Vec<(LayerId, Point)> {
        let one = |layer: LayerId| {
            let ([x0, y0, x1, y1], [ax, ay]) = (self.layer_box(layer)?, self.start(layer, &[])?.seen.anchor);
            let by = [f64::midpoint(x0, x1) - ax, f64::midpoint(y0, y1) - ay];
            (by[0].hypot(by[1]) > 1e-6).then_some((layer, by))
        };
        layers.into_iter().filter_map(one).collect()
    }
}

impl Start {
    /// The change as a move in the space its position is counted in. `None` = it is another change.
    fn way(&self, change: Change) -> Option<Spot> {
        let (Change::Move(_, given) | Change::Shift(_, given)) = change else { return None };
        // It is the place in the comp that is whole, for what it hangs on may be larger or turned.
        let whole = |was: Spot, by: Spot| {
            let to = |(was, by): (f64, f64)| if given == Given::Hand { to_whole(was, by) } else { by };
            let ([a, b, c], [x, y, z]) = (was, by);
            [(a, x), (b, y), (c, z)].map(to)
        };
        let [px, py] = self.written.position;
        match (change, self.above) {
            (Change::Move([x, y], _) | Change::Shift([x, y, _], _), Above::Flat(to, back)) => {
                let [cx, cy] = to.point([px, py]);
                let [x, y, _] = whole([cx, cy, 0.0], [x, y, 0.0]);
                let ([x, y], [x0, y0]) = (back.point([x, y]), back.point([0.0; 2]));
                Some([x - x0, y - y0, 0.0])
            }
            (_, Above::Space { back, view, spot }) => {
                let by = match change {
                    Change::Shift(by, _) => by,
                    // Along the picture, as far there as the pointer went.
                    Change::Move([x, y], _) => {
                        let far = Some(view.depth(spot) / view.distance).filter(|far| *far > NEAREST).unwrap_or(1.0);
                        view.place().direction([x * far, y * far, 0.0])
                    }
                    _ => return None,
                };
                let was = back.inverse().unwrap_or(Space::IDENTITY).point([px, py, self.written.away]);
                Some(back.direction(whole(was, by)))
            }
            _ => None,
        }
    }

    pub(crate) fn anchor(&self) -> Point {
        self.seen.anchor
    }

    /// What is in the layer has moved by `shift` in it. The anchor goes along, so it looks as if nothing moved, and then
    /// `more` without anything being seen of it.
    pub(crate) fn follow(
        &self,
        e: &mut Edit<'_>,
        shift: Point,
        more: Point,
        frame: Frame,
        auto: bool,
    ) -> Result<(), EditError> {
        self.put(e, Change::Anchor(more), frame, auto)?;
        let at = Address::layer(self.layer, "anchor");
        if shift == [0.0; 2] || e.project().prop(&at).is_none_or(follows) {
            return Ok(());
        }
        let to = [0, 1].map(|i| self.written.anchor[i] + more[i] + shift[i]);
        e.change_value(&at, frame, &Value::Pair(to), auto)
    }

    /// The anchor goes to a spot in the layer without anything being seen of it. Only for a layer without keys.
    pub(crate) fn anchor_to(&self, e: &mut Edit<'_>, to: Point) -> Result<(), EditError> {
        let at = Address::layer(self.layer, "anchor");
        let Some([x, y]) = e.project().prop(&at).and_then(|p| p.base.pair()) else { return Ok(()) };
        let by = [to[0] - x, to[1] - y];
        if by[0].hypot(by[1]) < 1e-6 {
            return Ok(());
        }
        e.change_value(&at, Frame(0), &Value::Pair(to), false)?;
        self.moves_always(e, [by[0], by[1], 0.0], Frame(0))
    }

    fn set(&self, e: &mut Edit<'_>, param: &str, value: &Value, how: (Frame, bool)) -> Result<(), EditError> {
        let at = Address::layer(self.layer, param);
        // It has no such value, or it would change something that is not seen.
        if e.project().prop(&at).is_none_or(follows) { Ok(()) } else { e.change_value(&at, how.0, value, how.1) }
    }

    /// How far its position goes with an anchor that goes `by` in its own picture, for what is seen to stay where it is.
    fn moves_along(&self, by: Spot) -> Spot {
        self.moves_as(&self.seen, by)
    }

    /// The same with other values than those that are seen now.
    fn moves_as(&self, seen: &Values, by: Spot) -> Spot {
        let Values { scale: [wide, high], deep, tilt: [tilt, around], turn, .. } = *seen;
        let grown = [by[0] * wide / 100.0, by[1] * high / 100.0];
        if let Above::Flat(..) = self.above {
            let [x, y] = Mat3::rotated(turn).point(grown);
            return [x, y, 0.0];
        }
        Space::turned([tilt, around, turn]).direction([grown[0], grown[1], by[2] * deep / 100.0])
    }

    /// An anchor without keys is another one all the time, so a position that has keys goes along at each of them.
    fn moves_always(&self, e: &mut Edit<'_>, by: Spot, now: Frame) -> Result<(), EditError> {
        for (param, axes) in [("position", &[0, 1][..]), ("position_z", &[2])] {
            let at = Address::layer(self.layer, param);
            let Some(prop) = e.project().prop(&at).filter(|p| !follows(p)) else { continue };
            // What the value is without keys, at each key, and what he sees now when that is held.
            let mut frames = vec![now];
            frames.extend(prop.keys.iter().map(|k| k.frame));
            frames.push(now);
            let far: Vec<_> = frames.iter().map(|f| self.moves_as(&self.seen_at(e.project(), *f), by)).collect();
            for (value, far) in e.prop(&at)?.values_mut().zip(far) {
                let numbers = value.numbers();
                let to = |i: usize| numbers.get(i).copied().unwrap_or(0.0) + axes.get(i).map_or(0.0, |a| far[*a]);
                *value = if axes.len() == 2 { Value::Pair([to(0), to(1)]) } else { Value::Number(to(0)) };
            }
        }
        Ok(())
    }

    /// Its values at another time. What an expression makes is taken as it is now.
    fn seen_at(&self, project: &app_project::Project, frame: Frame) -> Values {
        let Some(comp) = project.comp_of(Thing::Layer(self.layer)) else { return self.seen };
        let (eval, then) = (app_project::Eval::new(project), app_project::Moment::new(comp.id, frame));
        let is_known = |at: &Address| project.prop(at).is_some_and(|p| p.expression.is_none());
        let read =
            |param: &str| Some(Address::layer(self.layer, param)).filter(is_known).and_then(|at| eval.value(&at, then));
        let number = |param: &str, else_: f64| read(param).and_then(|v| v.number()).unwrap_or(else_);
        let [tilt, around] = self.seen.tilt;
        Values {
            scale: read("scale").and_then(|v| v.pair()).unwrap_or(self.seen.scale),
            turn: number("rotation", self.seen.turn),
            deep: number("scale_z", self.seen.deep),
            tilt: [number("rotation_x", tilt), number("rotation_y", around)],
            ..self.seen
        }
    }

    /// Is the anchor the same all the time?
    fn has_still_anchor(&self, e: &Edit<'_>) -> bool {
        let moves = |param: &str| e.project().prop(&Address::layer(self.layer, param)).is_some_and(|p| p.is_animated());
        !moves("anchor") && !moves("anchor_z")
    }

    /// Does `make`. If it moves the anchor the layer is still seen where it was. (`how` = the frame, and whether what
    /// changes gets a key.)
    pub(crate) fn in_its_place(
        &self,
        e: &mut Edit<'_>,
        how: (Frame, bool),
        make: impl FnOnce(&mut Edit<'_>) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let read = |e: &Edit<'_>, param: &str| {
            let numbers = e.project().value(&Address::layer(self.layer, param), how.0).map(|v| v.numbers().to_vec());
            [0, 1].map(|i| numbers.as_ref().and_then(|n| n.get(i)).copied().unwrap_or(0.0))
        };
        let [flat, deep] = ["anchor", "anchor_z"].map(|param| read(e, param));
        let is_still = self.has_still_anchor(e);
        make(e)?;
        let [flat_now, deep_now] = ["anchor", "anchor_z"].map(|param| read(e, param));
        let by = [flat_now[0] - flat[0], flat_now[1] - flat[1], deep_now[0] - deep[0]];
        if by == [0.0; 3] {
            return Ok(());
        }
        if is_still {
            return self.moves_always(e, by, how.0);
        }
        let ([x, y], [z, _], [dx, dy, dz]) = (read(e, "position"), read(e, "position_z"), self.moves_along(by));
        self.set(e, "position", &Value::Pair([x + dx, y + dy]), how)?;
        if dz.abs() > 1e-9 { self.set(e, "position_z", &Value::Number(z + dz), how) } else { Ok(()) }
    }

    /// So many times larger around its anchor, and then this far in the picture. Exactly, so that no thin line is left
    /// open along an edge.
    pub(crate) fn fit(
        &self,
        e: &mut Edit<'_>,
        times: f64,
        by: Point,
        frame: Frame,
        auto: bool,
    ) -> Result<(), EditError> {
        let scale = self.written.scale.map(|was| plus(was, was * (times - 1.0)));
        if scale != self.written.scale {
            self.set(e, "scale", &Value::Pair(scale), (frame, auto))?;
        }
        self.put(e, Change::Move(by, Given::Number), frame, auto)
    }

    pub(crate) fn put(&self, e: &mut Edit<'_>, change: Change, frame: Frame, auto: bool) -> Result<(), EditError> {
        let mut set = |param: &str, value: Value| self.set(e, param, &value, (frame, auto));
        let was = self.written;
        let is_deep = matches!(self.above, Above::Space { .. });
        if let Some([x, y, z]) = self.way(change) {
            if self.carried {
                return Ok(());
            }
            let ([px, py], to_z) = (was.position, plus(was.away, z));
            let to = [plus(px, x), plus(py, y)];
            if to != was.position {
                set("position", Value::Pair(to))?;
            }
            return if is_deep && to_z != was.away { set("position_z", Value::Number(to_z)) } else { Ok(()) };
        }
        match change {
            // Its parent takes it along.
            Change::Grow(_) | Change::GrowTo(..) | Change::Deepen(_) | Change::Turn(_) | Change::Tilt(..)
                if self.carried =>
            {
                Ok(())
            }
            Change::Move(..) | Change::Shift(..) => Ok(()),
            Change::Grow([x, y]) => set("scale", Value::Pair([grown(was.scale[0], x), grown(was.scale[1], y)])),
            Change::GrowTo(percent, Some(Way::Z)) if is_deep => set("scale_z", Value::Number(tenths(percent))),
            Change::Deepen(by) if is_deep => set("scale_z", Value::Number(grown(was.deep, by))),
            Change::GrowTo(_, Some(Way::Z)) | Change::Deepen(_) => Ok(()),
            Change::GrowTo(percent, way) => {
                let [x, y] = was.scale;
                let to = match way {
                    Some(Way::X) => [percent, y],
                    Some(_) => [x, percent],
                    None if x == 0.0 => [percent; 2],
                    // A mirrored one stays mirrored the way it is.
                    None => [percent * x.signum(), y * percent / x.abs()],
                };
                set("scale", Value::Pair(to.map(tenths)))
            }
            Change::Tilt(way @ (Way::X | Way::Y), by) => {
                let [x, y] = was.tilt;
                let (param, was) = if way == Way::X { ("rotation_x", x) } else { ("rotation_y", y) };
                if is_deep { set(param, Value::Number(tenths(was + by))) } else { Ok(()) }
            }
            Change::Turn(by) | Change::Tilt(_, by) => set("rotation", Value::Number(tenths(was.turn + by))),
            Change::Anchor(by) => {
                let plus = |[a, b]: Point, [c, d]: Point| [a + c, b + d];
                let is_still = self.has_still_anchor(e);
                let mut set = |param: &str, value: Value| self.set(e, param, &value, (frame, auto));
                set("anchor", Value::Pair(plus(was.anchor, by)))?;
                if is_still {
                    return self.moves_always(e, [by[0], by[1], 0.0], frame);
                }
                let [x, y, z] = self.moves_along([by[0], by[1], 0.0]);
                set("position", Value::Pair(plus(was.position, [x, y])))?;
                if z.abs() > 1e-9 { set("position_z", Value::Number(was.away + z)) } else { Ok(()) }
            }
        }
    }
}
