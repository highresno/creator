//! Where layers are in the picture, and moving, scaling and turning everything that is picked together.

use crate::App;
use app_geom::{Mat3, Point};
use app_project::{Address, Axis, Edit, EditError, Layer, LayerId, LayerKind, Prop, Thing, Value};
use app_time::Frame;
use std::collections::HashMap;
use std::rc::Rc;

/// Left, top, right, bottom.
pub type Bounds = [f64; 4];

/// How far a drawn curve may be from the real one when only its box is wanted.
const TOLERANCE: f64 = 0.25;

/// What is done to everything held, counted from where it was when it was taken hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// This far in the comp.
    Move(Point),
    /// So many times larger along its own axes, around its anchor.
    Grow(Point),
    /// This many percent wide or high, with the same shape as before; only the axes named.
    GrowTo(f64, Option<Axis>),
    /// So many degrees more, clockwise.
    Turn(f64),
    /// The anchor goes this far in its own picture. What is seen stays where it is.
    Anchor(Point),
}

impl Change {
    fn is_nothing(self) -> bool {
        match self {
            Self::Move(by) | Self::Anchor(by) => by == [0.0; 2],
            Self::Grow(by) => by == [1.0; 2],
            Self::Turn(by) => by == 0.0,
            Self::GrowTo(..) => false,
        }
    }
}

type Put = Rc<dyn Fn(&mut Edit<'_>, Change) -> Result<(), EditError>>;

/// What the handles in the viewer are around: a layer, or picked shapes. The one that shows the handles, and a way to do
/// the same to all that is picked.
#[derive(Clone)]
pub struct Held {
    /// Its box in its own picture.
    pub bounds: Bounds,
    /// From its own picture to the comp.
    pub matrix: Mat3,
    /// Its axes as they lie in the comp, from the anchor, before its own scale.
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
    /// The name of the step for undo, without what is done: `step.<name>_move`.
    pub put: Put,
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

    /// Where the anchor is in the comp.
    pub fn pivot(&self) -> Point {
        self.matrix.point(self.anchor)
    }
}

/// Where the corners of a box end up: top left, top right, bottom right, bottom left.
pub fn corners(matrix: &Mat3, [x0, y0, x1, y1]: Bounds) -> [Point; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|p| matrix.point(p))
}

/// The box around points.
pub fn around(points: impl IntoIterator<Item = Point>) -> Option<Bounds> {
    let one = points.into_iter().map(|[x, y]| [x, y, x, y]);
    one.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

/// Text and shapes take a while to measure, so each is measured once until something changes.
#[derive(Default)]
pub(crate) struct Boxes {
    at: Option<(u64, Frame)>,
    known: HashMap<LayerId, Option<Bounds>>,
}

/// A layer as it was when it was taken hold of.
#[derive(Clone, Copy)]
struct Start {
    layer: LayerId,
    /// What he wrote or keyed. What is changed starts from this, so an expression on it is not counted twice.
    written: Values,
    /// What is seen.
    seen: Values,
    /// One it hangs on is moved too and takes it along.
    carried: bool,
    /// From where its position is counted to the comp, and back.
    above: Mat3,
    parent: Mat3,
}

#[derive(Clone, Copy)]
struct Values {
    position: Point,
    scale: Point,
    turn: f64,
    anchor: Point,
}

impl Values {
    fn read(value: impl Fn(&str) -> Option<Value>) -> Option<Self> {
        Some(Self {
            position: value("position")?.pair()?,
            scale: value("scale")?.pair()?,
            turn: value("rotation")?.number()?,
            anchor: value("anchor")?.pair()?,
        })
    }
}

/// What it follows decides, not what is written in it.
pub(crate) fn follows(prop: &Prop) -> bool {
    prop.drivers.iter().any(|d| d.component.is_none())
}

fn plus([a, b]: Point, [c, d]: Point) -> Point {
    [a + c, b + d]
}

/// One figure after the point, as the fields count.
fn tenths(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

impl App {
    /// Around the layer in its own picture: around the letters of a text and the lines of shapes. `None` for sound.
    pub fn layer_box(&self, layer: LayerId) -> Option<Bounds> {
        let now = (self.store.revision(), self.session.frame);
        let mut boxes = self.boxes.borrow_mut();
        if boxes.at != Some(now) {
            *boxes = Boxes { at: Some(now), known: HashMap::new() };
        }
        *boxes.known.entry(layer).or_insert_with(|| self.measured(layer))
    }

    fn measured(&self, id: LayerId) -> Option<Bounds> {
        let project = self.store.project();
        let layer = project.layer(id)?;
        layer.params.get("position")?;
        let comp = project.comp_of(Thing::Layer(id))?;
        let now = self.now()?;
        let own = match layer.kind {
            LayerKind::Text => app_text::text_picture(&self.eval(), &self.fonts, id, now, false).map(|p| p.bounds()),
            LayerKind::Vector => app_path::vector_picture(&self.eval(), Thing::Layer(id), now, TOLERANCE).bounds(),
            _ => None,
        };
        let [w, h] = project.layer_size(comp, layer);
        Some(own.map_or([0.0, 0.0, w, h], |r| [r.x0, r.y0, r.x1, r.y1]))
    }

    /// Its corners in the comp, from the top left and clockwise.
    pub fn layer_corners(&self, layer: LayerId) -> Option<[Point; 4]> {
        Some(corners(&self.eval().layer_matrix(layer, self.now()?), self.layer_box(layer)?))
    }

    /// In the picture at the playhead: there now, not muted, not hidden by solo, and something to see.
    pub fn is_shown(&self, layer: &Layer) -> bool {
        let there = layer.span.contains(self.session.frame) && self.layer_box(layer.id).is_some();
        let alone = self.solo_in_viewer().is_none_or(|solo| solo.contains(&layer.id));
        there && alone && self.comp().is_some_and(|c| !c.is_muted(layer))
    }

    /// The topmost layer with ink under a point of the comp. Not one on a locked track. `reach` = how close is close
    /// enough, for thin lines.
    pub fn layer_at(&self, at: Point, reach: f64) -> Option<LayerId> {
        let comp = self.comp()?;
        let order = comp.draw_order();
        let mut open = order.iter().rev().filter(|l| self.is_shown(l) && !comp.is_locked(l));
        open.find(|l| self.is_on(l, at, reach)).map(|l| l.id)
    }

    fn is_on(&self, layer: &Layer, at: Point, reach: f64) -> bool {
        let (Some(now), eval) = (self.now(), self.eval()) else { return false };
        let matrix = eval.layer_matrix(layer.id, now);
        let Some(back) = matrix.inverse() else { return false };
        let own = back.point(at);
        if layer.kind == LayerKind::Vector {
            let (_, [sx, sy]) = matrix.turn_and_scale();
            let reach = reach / sx.abs().max(sy.abs()).max(f64::MIN_POSITIVE);
            let picture = app_path::vector_picture(&eval, Thing::Layer(layer.id), now, TOLERANCE);
            return picture.ink_at(own, reach).is_some();
        }
        let [x, y] = own;
        self.layer_box(layer.id).is_some_and(|[x0, y0, x1, y1]| (x0..x1).contains(&x) && (y0..y1).contains(&y))
    }

    /// The picked layers, ready to be moved. The active one shows the handles, if it can be changed.
    pub fn held_layers(&self) -> Option<Held> {
        let targets: Vec<_> = self.targets().into_iter().filter(|l| self.layer_box(*l).is_some()).collect();
        let lead = self.session.active.filter(|a| targets.contains(a)).or(targets.last().copied())?;
        let (now, frame, auto) = (self.now()?, self.session.frame, self.session.auto_key);
        let all: Vec<_> = targets.iter().filter_map(|l| self.start(*l, &targets)).collect();
        let own = all.iter().find(|s| s.layer == lead)?;
        Some(Held {
            bounds: self.layer_box(lead)?,
            matrix: self.eval().layer_matrix(lead, now),
            axes: own.above.after(&Mat3::moved(own.seen.position)).after(&Mat3::rotated(own.seen.turn)),
            layer: lead,
            anchor: own.seen.anchor,
            scale: own.seen.scale,
            turn: own.seen.turn,
            has_anchor: true,
            put: Rc::new(move |e, change| all.iter().try_for_each(|s| s.put(e, change, frame, auto))),
        })
    }

    /// `moved` = all that are moved together.
    fn start(&self, layer: LayerId, moved: &[LayerId]) -> Option<Start> {
        let (eval, now, project) = (self.eval(), self.now()?, self.store.project());
        let written =
            |param: &str| Some(project.prop(&Address::layer(layer, param))?.keyed_value(self.session.frame.0 as f64));
        let parent = project.layer(layer)?.parent;
        let comp = project.comp_of(Thing::Layer(layer))?;
        let above = parent.map_or(Mat3::IDENTITY, |p| eval.layer_matrix(p, now));
        Some(Start {
            layer,
            written: Values::read(written)?,
            seen: Values::read(|param| eval.value(&Address::layer(layer, param), now))?,
            carried: parent.is_some_and(|p| comp.hangs_on(p, moved)),
            above,
            parent: above.inverse().unwrap_or(Mat3::IDENTITY),
        })
    }

    /// The anchors go to the middle of what they belong to, which stays where it is.
    pub(crate) fn center_anchors(&mut self) -> Result<(), EditError> {
        let (frame, auto) = (self.session.frame, self.session.auto_key);
        let all: Vec<_> = self.off_center().into_iter().filter_map(|(l, by)| Some((self.start(l, &[])?, by))).collect();
        self.store.edit("layer.center_anchor", self.place(), |e| {
            all.iter().try_for_each(|(start, by)| start.put(e, Change::Anchor(*by), frame, auto))
        })
    }

    /// The targets whose anchor is not in the middle, and how far it is to there.
    pub(crate) fn off_center(&self) -> Vec<(LayerId, Point)> {
        let one = |layer: LayerId| {
            let ([x0, y0, x1, y1], [ax, ay]) = (self.layer_box(layer)?, self.start(layer, &[])?.seen.anchor);
            let by = [f64::midpoint(x0, x1) - ax, f64::midpoint(y0, y1) - ay];
            (by[0].hypot(by[1]) > 1e-6).then_some((layer, by))
        };
        self.targets().into_iter().filter_map(one).collect()
    }
}

impl Start {
    fn put(&self, e: &mut Edit<'_>, change: Change, frame: Frame, auto: bool) -> Result<(), EditError> {
        let mut set = |param: &str, value: Value| {
            let at = Address::layer(self.layer, param);
            // It would change something that is not seen.
            if e.project().prop(&at).is_some_and(follows) { Ok(()) } else { e.change_value(&at, frame, &value, auto) }
        };
        let (was, seen) = (self.written, self.seen);
        match change {
            Change::Move(_) if self.carried => Ok(()),
            Change::Move(by) => {
                let [zero, by] = [[0.0; 2], by].map(|p| self.parent.point(p));
                let to = plus(was.position, [by[0] - zero[0], by[1] - zero[1]]);
                set("position", Value::Pair(to.map(f64::round)))
            }
            Change::Grow([x, y]) => set("scale", Value::Pair([was.scale[0] * x, was.scale[1] * y].map(tenths))),
            Change::GrowTo(percent, axis) => {
                let [x, y] = was.scale;
                let to = match axis {
                    Some(Axis::X) => [percent, y],
                    Some(Axis::Y) => [x, percent],
                    None if x == 0.0 => [percent; 2],
                    None => [percent, y * percent / x],
                };
                set("scale", Value::Pair(to.map(tenths)))
            }
            Change::Turn(by) => set("rotation", Value::Number(tenths(was.turn + by))),
            Change::Anchor(by) => {
                set("anchor", Value::Pair(plus(was.anchor, by)))?;
                let grown = [by[0] * seen.scale[0] / 100.0, by[1] * seen.scale[1] / 100.0];
                set("position", Value::Pair(plus(was.position, Mat3::rotated(seen.turn).point(grown))))
            }
        }
    }
}
