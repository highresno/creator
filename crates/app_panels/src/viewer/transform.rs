//! Moving, scaling and turning what is picked: what the pointer, the keys and the typed numbers come to. It only works
//! numbers out; `App` changes the project.

use super::snap;
use app_commands::Operation;
use app_commands::places::{Change, Held, around};
use app_geom::Point;
use app_project::Axis;
use app_ui_kit::keys::Moving;

/// What is taken hold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Move,
    /// `None` = with the key: evenly, by how far the pointer is from the anchor.
    Scale(Option<Handle>),
    Turn,
    Anchor,
}

/// Corners from the top left and clockwise, then the sides from the top and clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Corner(usize),
    Side(usize),
}

impl Handle {
    /// Where it is in the layer's own picture.
    pub fn place(self, [x0, y0, x1, y1]: [f64; 4]) -> Point {
        let (x, y) = (f64::midpoint(x0, x1), f64::midpoint(y0, y1));
        match self {
            Self::Corner(0) => [x0, y0],
            Self::Corner(1) => [x1, y0],
            Self::Corner(2) => [x1, y1],
            Self::Corner(_) => [x0, y1],
            Self::Side(0) => [x, y0],
            Self::Side(1) => [x1, y],
            Self::Side(2) => [x, y1],
            Self::Side(_) => [x0, y],
        }
    }

    /// Which axes it pulls on.
    fn pulls(self) -> [bool; 2] {
        match self {
            Self::Corner(_) => [true, true],
            Self::Side(side) => [side % 2 == 1, side % 2 == 0],
        }
    }
}

/// The keys that are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Helds {
    pub straight: bool,
    pub steps: bool,
    pub evenly: bool,
}

/// Something that goes on until he lets go, clicks or takes it back.
pub struct Action {
    pub kind: Kind,
    /// Begun with a key: it goes on until a click, and numbers can be typed.
    pub by_key: bool,
    /// As it was when it began.
    pub held: Held,
    /// Where the pointer was then, in the comp.
    pub from: Point,
    pub axis: Option<Axis>,
    typed: String,
    /// The direction last seen, and how far it has gone round in all.
    round: [f64; 2],
    /// Places it caught on.
    pub caught: Vec<(Axis, f64)>,
}

/// What an anchor is this close to its middle line does not grow from there.
const IN_LINE: f64 = 0.02;
const TURN_STEP: f64 = 15.0;
/// In percent.
const SCALE_STEP: f64 = 5.0;
/// How near the anchor catches a corner, a side or the middle, in points on the screen.
const ANCHOR_REACH: f64 = 12.0;

impl Action {
    pub fn new(kind: Kind, by_key: bool, held: Held, from: Point) -> Self {
        Self { kind, by_key, held, from, axis: None, typed: String::new(), round: [0.0; 2], caught: Vec::new() }
    }

    pub fn step(&self) -> &'static str {
        match self.kind {
            Kind::Move => Operation::Move.step(),
            Kind::Scale(_) => Operation::Scale.step(),
            Kind::Turn => Operation::Turn.step(),
            Kind::Anchor => "step.anchor",
        }
    }

    /// Takes a key in. `true` = it is finished.
    pub fn key(&mut self, key: Moving) -> bool {
        match key {
            Moving::Keep => return true,
            Moving::Along(axis) => self.axis = Some(axis).filter(|a| self.axis != Some(*a)),
            Moving::Instead(operation) if self.by_key => {
                self.kind = match operation {
                    Operation::Move => Kind::Move,
                    Operation::Scale => Kind::Scale(None),
                    Operation::Turn => Kind::Turn,
                };
                (self.axis, self.round) = (None, [0.0; 2]);
                self.typed.clear();
            }
            Moving::Figure(figure) if self.by_key => self.typed.push(figure),
            Moving::Erase if self.by_key => _ = self.typed.pop(),
            Moving::Instead(_) | Moving::Figure(_) | Moving::Erase => {}
        }
        false
    }

    fn number(&self) -> Option<f64> {
        // A stray sign at the end does not take away what stands before it.
        let ends = (1..=self.typed.len()).rev();
        ends.filter_map(|end| self.typed.get(..end)?.parse().ok()).find(|n: &f64| n.is_finite())
    }

    /// `places` = what it can catch on, across and down; asked for only when Ctrl is held. `zoom` = points on the
    /// screen for each pixel of the comp.
    pub fn change(&mut self, to: Point, keys: Helds, zoom: f64, places: impl Fn(Axis) -> Vec<f64>) -> Change {
        self.caught.clear();
        match self.kind {
            Kind::Move => self.moved(to, keys, zoom, places),
            Kind::Turn => self.turned(to, keys),
            Kind::Scale(None) => self.scaled(to, keys),
            Kind::Scale(Some(handle)) => self.pulled(handle, to, keys),
            Kind::Anchor => self.anchored(to, keys, zoom),
        }
    }

    fn moved(&mut self, to: Point, keys: Helds, zoom: f64, places: impl Fn(Axis) -> Vec<f64>) -> Change {
        let mut by = [to[0] - self.from[0], to[1] - self.from[1]];
        let typed = self.number().filter(|_| self.axis.is_some());
        let furthest = if by[0].abs() >= by[1].abs() { Axis::X } else { Axis::Y };
        let axis = self.axis.or(keys.straight.then_some(furthest));
        if let Some(number) = typed {
            by = [number; 2];
        }
        match axis {
            Some(Axis::X) => by[1] = 0.0,
            Some(Axis::Y) => by[0] = 0.0,
            None => {}
        }
        if let Some([x0, y0, x1, y1]) = around(self.held.corners()).filter(|_| keys.steps && self.number().is_none()) {
            let free = Axis::BOTH.into_iter().filter(|a| axis.is_none_or(|only| only == *a));
            for axis in free {
                let (from, to) = (axis.of([x0, y0]) + axis.of(by), axis.of([x1, y1]) + axis.of(by));
                let points = [from, f64::midpoint(from, to), to];
                if let Some((more, place)) = snap::nearest(&places(axis), &points, snap::REACH / zoom) {
                    by[usize::from(axis == Axis::Y)] += more;
                    self.caught.push((axis, place));
                }
            }
        }
        Change::Move(by)
    }

    fn turned(&mut self, to: Point, keys: Helds) -> Change {
        if let Some(number) = self.number() {
            return Change::Turn(number);
        }
        let pivot = self.held.pivot();
        let direction = |[x, y]: Point| (y - pivot[1]).atan2(x - pivot[0]).to_degrees();
        let [last, sum] = self.round;
        // The pointer only says where on the circle it is, so the way from last time is counted.
        let now = direction(to) - direction(self.from);
        let sum = sum + (now - last + 180.0).rem_euclid(360.0) - 180.0;
        self.round = [now, sum];
        // In a mirrored parent the layer turns the other way.
        let mirrored = {
            let (_, [x, y]) = self.held.axes.turn_and_scale();
            x * y < 0.0
        };
        let by = if mirrored { -sum } else { sum };
        Change::Turn(if keys.steps { in_steps(self.held.turn + by, TURN_STEP) - self.held.turn } else { by })
    }

    /// Where a point of the comp is from the anchor, along the layer's own axes, before its scale.
    fn own(&self, at: Point) -> Option<Point> {
        let [x, y] = self.held.matrix.inverse()?.point(at);
        let [ax, ay] = self.held.anchor;
        Some([x - ax, y - ay])
    }

    /// The same after its scale: also there when it has none.
    fn grown(&self, at: Point) -> Option<Point> {
        Some(self.held.axes.inverse()?.point(at))
    }

    fn scaled(&self, to: Point, keys: Helds) -> Change {
        if let Some(number) = self.number() {
            return Change::GrowTo(number, self.axis);
        }
        let long = |at| self.grown(at).map_or(0.0, |[x, y]| x.hypot(y));
        let (was, now) = (long(self.from), long(to));
        let by = if was > 1e-6 { now / was } else { 1.0 };
        self.grow([by; 2], keys, false)
    }

    fn pulled(&self, handle: Handle, to: Point, keys: Helds) -> Change {
        let Some((was, now)) = self.grown(self.from).zip(self.grown(to)) else { return Change::Grow([1.0; 2]) };
        let [x0, y0, x1, y1] = self.held.bounds;
        let place = handle.place(self.held.bounds);
        let [u, v] = [place[0] - self.held.anchor[0], place[1] - self.held.anchor[1]];
        let [across, down] = handle.pulls();
        // With the anchor in line with the handle there is nothing to pull that way.
        let pulls = [across && u.abs() > IN_LINE * (x1 - x0), down && v.abs() > IN_LINE * (y1 - y0)];
        // The handle keeps its distance to the pointer.
        let [sx, sy] = self.held.scale.map(|s| s / 100.0);
        let from = [u * sx, v * sy];
        let there = [from[0] + now[0] - was[0], from[1] + now[1] - was[1]];
        if keys.evenly {
            let (mx, my) = (if across { from[0] } else { 0.0 }, if down { from[1] } else { 0.0 });
            let far = mx * mx + my * my;
            let pulled = pulls[0] || pulls[1];
            let by = if pulled && far > 0.0 { (there[0] * mx + there[1] * my) / far } else { 1.0 };
            return self.grow([by; 2], keys, true);
        }
        // What has no size that way can not be so many times larger.
        let times = |i: usize| if pulls[i] && from[i].abs() > 1e-9 { there[i] / from[i] } else { 1.0 };
        let by = [times(0), times(1)];
        self.grow(by, keys, false)
    }

    fn grow(&self, mut by: Point, keys: Helds, evenly: bool) -> Change {
        match self.axis {
            Some(Axis::X) => by[1] = 1.0,
            Some(Axis::Y) => by[0] = 1.0,
            None => {}
        }
        if keys.steps {
            let step = |by: f64, scale: f64| {
                if scale == 0.0 || by == 1.0 { by } else { in_steps(by * scale, SCALE_STEP) / scale }
            };
            let [sx, sy] = self.held.scale;
            by = if evenly { [step(by[0], sx); 2] } else { [step(by[0], sx), step(by[1], sy)] };
        }
        Change::Grow(by)
    }

    fn anchored(&mut self, to: Point, keys: Helds, zoom: f64) -> Change {
        let Some((was, now)) = self.own(self.from).zip(self.own(to)).filter(|(a, b)| a != b) else {
            return Change::Anchor([0.0; 2]); // only clicked
        };
        let [ax, ay] = self.held.anchor;
        let mut place = [ax + now[0] - was[0], ay + now[1] - was[1]];
        if keys.steps {
            let (_, [sx, sy]) = self.held.matrix.turn_and_scale();
            let reach = ANCHOR_REACH / (zoom * sx.abs().max(sy.abs()).max(1e-6));
            let far = |p: &Point| (p[0] - place[0]).hypot(p[1] - place[1]);
            let near = self.catches().into_iter().filter(|p| far(p) <= reach);
            if let Some(catch) = near.min_by(|a, b| far(a).total_cmp(&far(b))) {
                self.caught.push((Axis::X, catch[0]));
                place = catch;
            }
        }
        let [x, y] = if self.caught.is_empty() { place.map(f64::round) } else { place };
        Change::Anchor([x - ax, y - ay])
    }

    /// The nine points the anchor catches on, in the layer's own picture.
    pub fn catches(&self) -> [Point; 9] {
        let [x0, y0, x1, y1] = self.held.bounds;
        let (xs, ys) = ([x0, f64::midpoint(x0, x1), x1], [y0, f64::midpoint(y0, y1), y1]);
        let mut all = [[0.0; 2]; 9];
        let points = xs.into_iter().flat_map(|x| ys.map(|y| [x, y]));
        all.iter_mut().zip(points).for_each(|(slot, point)| *slot = point);
        all
    }
}

fn in_steps(n: f64, step: f64) -> f64 {
    (n / step).round() * step
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use app_geom::Mat3;
    use app_project::LayerId;
    use std::rc::Rc;

    pub fn a_layer() -> LayerId {
        let mut app = app_commands::App::default();
        app_commands::Registry::default().run("layer.new_solid", &mut app).unwrap();
        app.session.active.unwrap()
    }

    /// 100 x 50 with the anchor in the middle, at 200, 200.
    fn held(scale: Point, turn: f64) -> Held {
        let place = Mat3::moved([200.0, 200.0]).after(&Mat3::rotated(turn));
        let matrix = place.after(&Mat3::scaled(scale.map(|s| s / 100.0))).after(&Mat3::moved([-50.0, -25.0]));
        let bounds = [0.0, 0.0, 100.0, 50.0];
        Held {
            layer: a_layer(),
            axes: place,
            bounds,
            matrix,
            anchor: [50.0, 25.0],
            scale,
            turn,
            has_anchor: true,
            put: Rc::new(|_, _| Ok(())),
        }
    }

    const NONE: Helds = Helds { straight: false, steps: false, evenly: false };
    const STEPS: Helds = Helds { steps: true, ..NONE };
    const EVENLY: Helds = Helds { evenly: true, ..NONE };

    fn come_to(action: &mut Action, to: Point, keys: Helds) -> Change {
        action.change(to, keys, 1.0, |_| vec![0.0, 260.0])
    }

    fn same(change: Change, wanted: Change) {
        let numbers = |c: Change| match c {
            Change::Move(p) => [0.0, p[0], p[1]],
            Change::Grow(p) => [1.0, p[0], p[1]],
            Change::GrowTo(n, axis) => [2.0, n, axis.map_or(0.0, |a| if a == Axis::X { 1.0 } else { 2.0 })],
            Change::Turn(n) => [3.0, n, 0.0],
            Change::Anchor(p) => [4.0, p[0], p[1]],
        };
        let near = numbers(change).iter().zip(numbers(wanted)).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(near, "{change:?} is not {wanted:?}");
    }

    #[test]
    fn a_corner_follows_the_pointer_and_alt_keeps_the_shape() {
        let corner = Kind::Scale(Some(Handle::Corner(2)));
        let mut action = Action::new(corner, false, held([100.0; 2], 0.0), [250.0, 225.0]);
        same(come_to(&mut action, [300.0, 230.0], NONE), Change::Grow([2.0, 1.2]));
        let by = (100.0 * 50.0 + 30.0 * 25.0) / (50.0 * 50.0 + 25.0 * 25.0);
        same(come_to(&mut action, [300.0, 230.0], EVENLY), Change::Grow([by; 2]));
        same(come_to(&mut action, [261.0, 225.0], STEPS), Change::Grow([1.2, 1.0]));
        let side = Kind::Scale(Some(Handle::Side(1)));
        let mut action = Action::new(side, false, held([100.0; 2], 0.0), [250.0, 200.0]);
        same(come_to(&mut action, [275.0, 300.0], NONE), Change::Grow([1.5, 1.0]));
        same(come_to(&mut action, [275.0, 300.0], EVENLY), Change::Grow([1.5, 1.5]));
    }

    #[test]
    fn a_handle_in_line_with_the_anchor_stands_still_that_way() {
        let mut layer = held([100.0; 2], 0.0);
        layer.anchor = [100.0, 25.0];
        let mut action = Action::new(Kind::Scale(Some(Handle::Corner(2))), false, layer, [200.0, 225.0]);
        same(come_to(&mut action, [500.0, 250.0], NONE), Change::Grow([1.0, 2.0]));
    }

    #[test]
    fn turning_counts_whole_rounds_and_goes_in_steps() {
        let mut action = Action::new(Kind::Turn, true, held([100.0; 2], 10.0), [300.0, 200.0]);
        for _ in 0..2 {
            for to in [[200.0, 300.0], [100.0, 200.0], [200.0, 100.0], [300.0, 200.0]] {
                come_to(&mut action, to, NONE);
            }
        }
        same(come_to(&mut action, [200.0, 300.0], NONE), Change::Turn(810.0));
        same(come_to(&mut action, [200.0, 300.0], STEPS), Change::Turn(815.0));
        for figure in "-45".chars() {
            action.key(Moving::Figure(figure));
        }
        same(come_to(&mut action, [0.0, 0.0], NONE), Change::Turn(-45.0));
    }

    #[test]
    fn moving_holds_to_an_axis_catches_and_takes_a_number() {
        let mut action = Action::new(Kind::Move, true, held([100.0; 2], 0.0), [200.0, 200.0]);
        let to = [207.0, 230.0];
        same(come_to(&mut action, to, NONE), Change::Move([7.0, 30.0]));
        same(come_to(&mut action, to, Helds { straight: true, ..NONE }), Change::Move([0.0, 30.0]));
        same(come_to(&mut action, to, STEPS), Change::Move([10.0, 35.0]));
        assert_eq!(action.caught, [(Axis::X, 260.0), (Axis::Y, 260.0)]);
        action.key(Moving::Along(Axis::X));
        same(come_to(&mut action, to, NONE), Change::Move([7.0, 0.0]));
        "120".chars().for_each(|c| _ = action.key(Moving::Figure(c)));
        action.key(Moving::Erase);
        same(come_to(&mut action, to, STEPS), Change::Move([12.0, 0.0]));
        action.key(Moving::Along(Axis::X));
        assert_eq!(action.axis, None);
        assert!(action.key(Moving::Keep));
    }

    #[test]
    fn a_layer_with_no_width_can_still_be_made_higher() {
        let handle = Kind::Scale(Some(Handle::Side(2)));
        let mut action = Action::new(handle, false, held([0.0, 100.0], 90.0), [175.0, 200.0]);
        same(come_to(&mut action, [150.0, 200.0], NONE), Change::Grow([1.0, 2.0]));
    }

    #[test]
    fn a_stray_sign_after_a_number_keeps_the_number() {
        let mut action = Action::new(Kind::Move, true, held([100.0; 2], 0.0), [0.0; 2]);
        for figure in ['1', '2', '-'] {
            action.key(Moving::Figure(figure));
        }
        assert_eq!(action.number(), Some(12.0));
    }

    #[test]
    fn scaling_with_the_key_goes_by_the_distance_to_the_anchor() {
        let mut action = Action::new(Kind::Scale(None), true, held([50.0, 200.0], 30.0), [300.0, 200.0]);
        same(come_to(&mut action, [200.0, 350.0], NONE), Change::Grow([1.5; 2]));
        action.key(Moving::Along(Axis::Y));
        same(come_to(&mut action, [200.0, 350.0], NONE), Change::Grow([1.0, 1.5]));
        action.key(Moving::Figure('9'));
        same(come_to(&mut action, [0.0, 0.0], NONE), Change::GrowTo(9.0, Some(Axis::Y)));
        action.key(Moving::Instead(Operation::Move));
        assert_eq!((action.kind, action.axis, action.number()), (Kind::Move, None, None));
    }

    #[test]
    fn the_anchor_keeps_its_distance_and_catches_the_corners() {
        let mut action = Action::new(Kind::Anchor, false, held([200.0; 2], 0.0), [203.0, 200.0]);
        same(come_to(&mut action, [203.0, 200.0], NONE), Change::Anchor([0.0; 2]));
        same(come_to(&mut action, [233.0, 200.0], NONE), Change::Anchor([15.0, 0.0]));
        same(come_to(&mut action, [308.0, 254.0], NONE), Change::Anchor([53.0, 27.0]));
        same(come_to(&mut action, [308.0, 254.0], STEPS), Change::Anchor([50.0, 25.0]));
    }
}
