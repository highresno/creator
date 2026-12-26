//! Moving, scaling and turning what is picked: what the pointer, the keys and the typed numbers come to. It only works
//! numbers out; `App` changes the project.

use super::snap;
use app_commands::holding::{Change, Given, Held};
use app_commands::places::around;
use app_commands::{Operation, Way};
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
    /// The arrow of an axis in space: moves along it.
    Arrow(Way),
}

/// Corners from the top left and clockwise, then the sides from the top and clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Corner(usize),
    Side(usize),
}

impl Handle {
    /// Which edges of the box go along with it: -1 = left or top, 1 = right or bottom.
    pub fn edges(self) -> [i8; 2] {
        match self {
            Self::Corner(0) => [-1, -1],
            Self::Corner(1) => [1, -1],
            Self::Corner(2) => [1, 1],
            Self::Corner(_) => [-1, 1],
            Self::Side(0) => [0, -1],
            Self::Side(1) => [1, 0],
            Self::Side(2) => [0, 1],
            Self::Side(_) => [-1, 0],
        }
    }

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
    pub axis: Option<Way>,
    /// He asked for a way it can not go, so it stands still until he takes that back.
    pub refused: Option<Way>,
    typed: String,
    /// The direction last seen, and how far it has gone round in all.
    round: [f64; 2],
    /// Places it caught on.
    pub caught: Vec<(Axis, f64)>,
}

/// What an anchor is this close to its middle line does not grow from there.
const IN_LINE: f64 = 0.02;
/// Along an axis in space, in pixels of the comp.
const SPACE_STEP: f64 = 10.0;
const TURN_STEP: f64 = 15.0;
/// In percent.
const SCALE_STEP: f64 = 5.0;
/// How near the anchor catches a corner, a side or the middle, in points on the screen.
const ANCHOR_REACH: f64 = 12.0;

impl Action {
    pub fn new(kind: Kind, by_key: bool, held: Held, from: Point) -> Self {
        let (kind, axis) = match kind {
            Kind::Arrow(way) => (Kind::Move, Some(way)),
            other => (other, None),
        };
        Self {
            kind,
            by_key,
            held,
            from,
            axis,
            refused: None,
            typed: String::new(),
            round: [0.0; 2],
            caught: Vec::new(),
        }
    }

    pub fn step(&self) -> &'static str {
        match self.kind {
            Kind::Move | Kind::Arrow(_) => Operation::Move.step(),
            Kind::Scale(_) => Operation::Scale.step(),
            Kind::Turn => Operation::Turn.step(),
            Kind::Anchor => "step.anchor",
        }
    }

    /// Takes a key in. `true` = it is finished.
    pub fn key(&mut self, key: Moving) -> bool {
        match key {
            Moving::Keep => return true,
            Moving::Along(way) if self.may(way) => {
                self.axis = Some(way).filter(|w| self.axis != Some(*w));
                self.refused = None;
            }
            Moving::Along(way) if self.kind != Kind::Anchor => {
                self.refused = Some(way).filter(|w| self.refused != Some(*w));
            }
            Moving::Instead(operation) if self.by_key => {
                self.kind = match operation {
                    Operation::Move => Kind::Move,
                    Operation::Scale => Kind::Scale(None),
                    Operation::Turn => Kind::Turn,
                };
                (self.axis, self.refused, self.round) = (None, None, [0.0; 2]);
                self.typed.clear();
            }
            Moving::Figure(figure) if self.by_key => self.typed.push(figure),
            Moving::Erase if self.by_key => _ = self.typed.pop(),
            Moving::Along(_) | Moving::Instead(_) | Moving::Figure(_) | Moving::Erase => {}
        }
        false
    }

    /// What is flat only has the two axes of the picture, and is only turned in it.
    fn may(&self, way: Way) -> bool {
        let deep = self.held.deep.as_ref();
        match self.kind {
            Kind::Turn => deep.is_some_and(|d| way == Way::Z || d.can_tilt),
            Kind::Scale(_) => way != Way::Z || deep.is_some_and(|d| d.has_depth),
            Kind::Move | Kind::Arrow(_) => way != Way::Z || deep.is_some(),
            Kind::Anchor => false,
        }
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
        if self.refused.is_some() {
            return Change::Move([0.0; 2], Given::Hand);
        }
        match self.kind {
            Kind::Move | Kind::Arrow(_) => self.moved(to, keys, zoom, places),
            Kind::Turn => self.turned(to, keys),
            Kind::Scale(None) => self.scaled(to, keys),
            Kind::Scale(Some(handle)) => self.pulled(handle, to, keys),
            Kind::Anchor => self.anchored(to, keys, zoom),
        }
    }

    fn moved(&mut self, to: Point, keys: Helds, zoom: f64, places: impl Fn(Axis) -> Vec<f64>) -> Change {
        let mut by = [to[0] - self.from[0], to[1] - self.from[1]];
        if let Some((deep, way)) = self.held.deep.zip(self.axis) {
            let ([x, y], [dx, dy]) = (deep.run(way).by, by);
            let pulled = (dx * x + dy * y) / (x * x + y * y);
            let far = if keys.steps { in_steps(pulled, SPACE_STEP) } else { pulled };
            let (far, from) = self.number().map_or((far, Given::Hand), |n| (n, Given::Number));
            return Change::Shift(way.unit().map(|n| n * far), from);
        }
        let typed = self.number();
        let furthest = if by[0].abs() >= by[1].abs() { Axis::X } else { Axis::Y };
        let axis = self.axis.and_then(Way::axis).or(keys.straight.then_some(furthest));
        // A number without an axis is for x.
        let axis = axis.filter(|_| typed.is_none() || self.axis.is_some()).or(typed.map(|_| Axis::X));
        if let Some(number) = typed {
            by = [number; 2];
        }
        match axis {
            Some(Axis::X) => by[1] = 0.0,
            Some(Axis::Y) => by[0] = 0.0,
            None => {}
        }
        if let Some([x0, y0, x1, y1]) =
            around(self.held.corners()).filter(|_| keys.steps && self.held.has_box && self.number().is_none())
        {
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
        Change::Move(by, if typed.is_some() { Given::Number } else { Given::Hand })
    }

    fn turned(&mut self, to: Point, keys: Helds) -> Change {
        // Around x and y it goes out of the picture, so the way round the anchor only says how far.
        let tilt = self.axis.zip(self.held.deep).filter(|(way, _)| *way != Way::Z);
        let turned = |by| tilt.map_or(Change::Turn(by), |(way, _)| Change::Tilt(way, by));
        if let Some(number) = self.number() {
            return turned(number);
        }
        let pivot = self.held.pivot();
        let direction = |[x, y]: Point| (y - pivot[1]).atan2(x - pivot[0]).to_degrees();
        let [last, sum] = self.round;
        // The pointer only says where on the circle it is, so the way from last time is counted.
        let now = direction(to) - direction(self.from);
        let sum = sum + (now - last + 180.0).rem_euclid(360.0) - 180.0;
        self.round = [now, sum];
        // In a mirrored parent, and seen from behind, the layer turns the other way.
        let by = if tilt.is_none() && self.held.is_mirrored { -sum } else { sum };
        let was = tilt.map_or(self.held.turn, |(way, deep)| way.of(deep.parts.turn));
        turned(if keys.steps { in_steps(was + by, TURN_STEP) - was } else { by })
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
        let pivot = self.held.pivot();
        let long = |at: Point| match self.held.deep {
            Some(_) => (at[0] - pivot[0]).hypot(at[1] - pivot[1]),
            None => self.grown(at).map_or(0.0, |[x, y]| x.hypot(y)),
        };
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
        // What has no size has its handles on its anchor, so it grows whichever way he pulls.
        let from_nothing = |i: usize| 1.0 + (now[i] - was[i]).abs() / [u, v][i].abs();
        if keys.evenly {
            let (mx, my) = (if across { from[0] } else { 0.0 }, if down { from[1] } else { 0.0 });
            let far = mx * mx + my * my;
            let pulled = pulls[0] || pulls[1];
            let by = match far > 0.0 {
                _ if !pulled => 1.0,
                true => (there[0] * mx + there[1] * my) / far,
                false => [0, 1].into_iter().filter(|i| pulls[*i]).map(from_nothing).fold(1.0, f64::max),
            };
            return self.grow([by; 2], keys, true);
        }
        let times = |i: usize| match from[i].abs() > 1e-9 {
            _ if !pulls[i] => 1.0,
            true => there[i] / from[i],
            false => from_nothing(i),
        };
        let by = [times(0), times(1)];
        self.grow(by, keys, false)
    }

    fn grow(&self, mut by: Point, keys: Helds, evenly: bool) -> Change {
        match self.axis {
            Some(Way::X) => by[1] = 1.0,
            Some(Way::Y) => by[0] = 1.0,
            Some(Way::Z) => {
                let was = self.held.deep.map_or(100.0, |d| Way::Z.of(d.parts.scale) * 100.0);
                return Change::Deepen(if keys.steps { stepped(by[0], was) } else { by[0] });
            }
            None => {}
        }
        if keys.steps {
            let [sx, sy] = self.held.scale;
            by = if evenly { [stepped(by[0], sx); 2] } else { [stepped(by[0], sx), stepped(by[1], sy)] };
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
            let [sx, sy] = self.held.matrix.scale_at(place);
            let reach = ANCHOR_REACH / (zoom * sx.max(sy).max(1e-6));
            let far = |p: &Point| (p[0] - place[0]).hypot(p[1] - place[1]);
            let near = self.catches().into_iter().filter(|p| far(p) <= reach);
            if let Some(catch) = near.min_by(|a, b| far(a).total_cmp(&far(b))) {
                self.caught.push((Axis::X, catch[0]));
                place = catch;
            }
        }
        if self.caught.is_empty() {
            // In whole pixels, of the comp where the layer is larger there.
            let fine = self.held.matrix.scale_at(place).map(|s| s.max(1.0));
            place = [0, 1].map(|i| (place[i] * fine[i]).round() / fine[i]);
        }
        let [x, y] = place;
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

/// So many times larger that it lands on a round number of percent. `was` = in percent.
fn stepped(by: f64, was: f64) -> f64 {
    match was == 0.0 {
        _ if by == 1.0 => by,
        true => 1.0 + in_steps((by - 1.0) * 100.0, SCALE_STEP) / 100.0,
        false => in_steps(by * was, SCALE_STEP) / was,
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
            is_mirrored: false,
            has_box: true,
            deep: None,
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
        let number = |way: Way| Way::ALL.iter().position(|w| *w == way).unwrap() as f64;
        let numbers = |c: Change| match c {
            Change::Move([x, y], _) => [0.0, x, y, 0.0],
            Change::Grow([x, y]) => [1.0, x, y, 0.0],
            Change::GrowTo(n, way) => [2.0, n, way.map_or(-1.0, number), 0.0],
            Change::Turn(n) => [3.0, n, 0.0, 0.0],
            Change::Anchor([x, y]) => [4.0, x, y, 0.0],
            Change::Shift([x, y, z], _) => [5.0, x, y, z],
            Change::Deepen(n) => [6.0, n, 0.0, 0.0],
            Change::Tilt(way, n) => [7.0, number(way), n, 0.0],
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
        same(come_to(&mut action, to, NONE), Change::Move([7.0, 30.0], Given::Hand));
        same(come_to(&mut action, to, Helds { straight: true, ..NONE }), Change::Move([0.0, 30.0], Given::Hand));
        same(come_to(&mut action, to, STEPS), Change::Move([10.0, 35.0], Given::Hand));
        assert_eq!(action.caught, [(Axis::X, 260.0), (Axis::Y, 260.0)]);
        action.key(Moving::Along(Way::X));
        same(come_to(&mut action, to, NONE), Change::Move([7.0, 0.0], Given::Hand));
        "120".chars().for_each(|c| _ = action.key(Moving::Figure(c)));
        action.key(Moving::Erase);
        same(come_to(&mut action, to, STEPS), Change::Move([12.0, 0.0], Given::Hand));
        action.key(Moving::Along(Way::X));
        assert_eq!(action.axis, None);
        same(come_to(&mut action, to, NONE), Change::Move([12.0, 0.0], Given::Hand));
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
        action.key(Moving::Along(Way::Y));
        same(come_to(&mut action, [200.0, 350.0], NONE), Change::Grow([1.0, 1.5]));
        action.key(Moving::Figure('9'));
        same(come_to(&mut action, [0.0, 0.0], NONE), Change::GrowTo(9.0, Some(Way::Y)));
        action.key(Moving::Instead(Operation::Move));
        assert_eq!((action.kind, action.axis, action.number()), (Kind::Move, None, None));
    }

    #[test]
    fn the_anchor_keeps_its_distance_and_catches_the_corners() {
        let mut action = Action::new(Kind::Anchor, false, held([200.0; 2], 0.0), [203.0, 200.0]);
        same(come_to(&mut action, [203.0, 200.0], NONE), Change::Anchor([0.0; 2]));
        same(come_to(&mut action, [233.0, 200.0], NONE), Change::Anchor([15.0, 0.0]));
        same(come_to(&mut action, [308.0, 254.0], NONE), Change::Anchor([52.5, 27.0]));
        same(come_to(&mut action, [308.0, 254.0], STEPS), Change::Anchor([50.0, 25.0]));
    }

    /// Turned a little around y and away from who looks, with something that hangs on it.
    fn deep() -> Held {
        let mut app = app_commands::App::default();
        let registry = app_commands::Registry::default();
        ["layer.new_solid", "layer.three_d"].iter().for_each(|c| registry.run(c, &mut app).unwrap());
        let mut held = app.held_layers().unwrap();
        held.deep.as_mut().unwrap().has_depth = true;
        held
    }

    #[test]
    fn in_space_it_goes_along_the_axis_as_far_as_the_pointer_does() {
        let held = deep();
        let from = held.pivot();
        let [x, y] = held.deep.unwrap().run(Way::Z).by;
        let to = [from[0] + x * 64.0, from[1] + y * 64.0];
        let mut action = Action::new(Kind::Arrow(Way::Z), false, held, from);
        assert_eq!((action.kind, action.axis), (Kind::Move, Some(Way::Z)));
        same(come_to(&mut action, to, NONE), Change::Shift([0.0, 0.0, 64.0], Given::Hand));
        same(come_to(&mut action, to, STEPS), Change::Shift([0.0, 0.0, 60.0], Given::Hand));
        action.key(Moving::Along(Way::Z));
        same(come_to(&mut action, to, NONE), Change::Move([x * 64.0, y * 64.0], Given::Hand));
    }

    #[test]
    fn it_is_tilted_with_an_axis_and_made_deeper_with_z() {
        let held = deep();
        let [x, y] = held.pivot();
        let mut action = Action::new(Kind::Turn, true, held, [x + 100.0, y]);
        action.key(Moving::Along(Way::Y));
        same(come_to(&mut action, [x, y + 100.0], NONE), Change::Tilt(Way::Y, 90.0));
        "12".chars().for_each(|c| _ = action.key(Moving::Figure(c)));
        same(come_to(&mut action, [x, y], NONE), Change::Tilt(Way::Y, 12.0));
        action.key(Moving::Instead(Operation::Scale));
        action.key(Moving::Along(Way::Z));
        same(come_to(&mut action, [x + 150.0, y], NONE), Change::Deepen(1.5));
        same(come_to(&mut action, [x + 152.0, y], STEPS), Change::Deepen(1.5));
    }

    #[test]
    fn what_is_flat_has_no_z_and_is_only_turned_in_the_picture() {
        for kind in [Kind::Move, Kind::Turn, Kind::Scale(None)] {
            let mut action = Action::new(kind, true, held([100.0; 2], 0.0), [0.0; 2]);
            action.key(Moving::Along(Way::Z));
            assert_eq!(action.axis, None, "{kind:?}");
        }
        let mut action = Action::new(Kind::Turn, true, held([100.0; 2], 0.0), [0.0; 2]);
        action.key(Moving::Along(Way::X));
        assert_eq!(action.axis, None);
    }
}
