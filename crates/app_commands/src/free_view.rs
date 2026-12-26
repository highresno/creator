//! Looking at space from anywhere, to see layers and cameras from outside. A way of looking: never saved and never an
//! undo step. Everything the viewer draws and hits goes through [`App::seen_matrix`], so it needs not ask which view it is.

use crate::App;
use crate::holding::Deep;
use app_geom::space::{Space, Spot, View, length, minus};
use app_geom::{Mat3, NEAREST, Point, from_line, tenths};
use app_project::schema::LOOK_AT;
use app_project::{Address, Comp, EditError, Layer, LayerId, LayerKind, Value};

/// Straight up and straight down there is no way to go on round.
const STEEPEST: f64 = 89.0;
/// Where the first look is from: a little above and to the side, and so many times as far away as things reach.
const FIRST: [f64; 2] = [-22.0, -38.0];
const FIRST_FAR: f64 = 3.0;
/// The frame a camera is drawn with is this part of the way out to where things are their own size.
const SIGN: f64 = 0.35;

/// So many times as far away as through his lens there is no perspective left to see.
const FLAT: f64 = 1000.0;
/// Steeper than this is straight up or down.
const UPRIGHT: f64 = STEEPEST + 0.5;

/// From where he looks straight at space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Front,
    Right,
    Top,
    /// Across from where he is now.
    Opposite,
}

/// How he looks at the space of a comp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeView {
    /// When it is off, it is where he left it.
    pub is_on: bool,
    at: Spot,
    /// Degrees up or down, and around. It never rolls.
    tilt: f64,
    turn: f64,
    /// How far away a thing is its own size through his lens.
    lens: f64,
    /// Straight from a side there is no perspective, so what stands in line is seen in line.
    is_flat: bool,
}

impl FreeView {
    fn place(&self) -> Space {
        Space { at: self.at, ..Space::turned([self.tilt, self.turn, 0.0]) }
    }

    fn view(&self, comp: &Comp) -> View {
        View::from_place(&self.place(), self.distance(), comp.size.map(f64::from))
    }

    fn distance(&self) -> f64 {
        if self.is_flat { self.lens * FLAT } else { self.lens }
    }

    /// Where a camera stands. It lets go of the roll.
    fn at_camera(view: &View) -> Self {
        let [tilt, turn, _] = view.place().parts([0.0; 3], [0.0; 3]).turn;
        let tilt = tilt.clamp(-STEEPEST, STEEPEST);
        Self { is_on: true, at: view.at, tilt, turn, lens: view.distance, is_flat: false }
    }
}

fn plus(a: Spot, b: Spot) -> Spot {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax + bx, ay + by, az + bz]
}

impl App {
    /// From where he looks when he is not looking through a camera. `None` = he sees the picture of the comp.
    pub fn free_view(&self) -> Option<View> {
        let comp = self.comp()?;
        let free = self.session.free.get(&comp.id).filter(|f| f.is_on && !self.session.view.clean)?;
        self.has_space().then(|| free.view(comp))
    }

    /// Is there anything that stands in space? A camera does too.
    pub fn has_space(&self) -> bool {
        self.comp().is_some_and(|c| c.layers().any(|l| l.is_in_space()))
    }

    /// From where the picture in the viewer is seen.
    pub fn seen_from(&self) -> Option<View> {
        let (comp, now) = (self.comp()?, self.now()?);
        Some(self.free_view().unwrap_or_else(|| self.eval().view(comp, now)))
    }

    /// From a layer's own picture to the picture he sees in the viewer. `None` = it is not in it: from the free view
    /// only what stands in space is seen.
    pub fn seen_matrix(&self, layer: LayerId) -> Option<Mat3> {
        let now = self.now()?;
        let Some(view) = self.free_view() else { return Some(self.eval().layer_matrix(layer, now)) };
        let is_there = self.store.project().layer(layer)?.is_in_space();
        is_there.then(|| view.matrix(&self.eval().space(layer, now)))
    }

    /// The middle of these layers in space, and how far they reach. None of them = of the comp itself.
    fn reach(&self, layers: &[LayerId]) -> Option<(Spot, f64)> {
        let (comp, now, eval) = (self.comp()?, self.now()?, self.eval());
        let [w, h] = comp.size.map(f64::from);
        let mut spots: Vec<Spot> = Vec::new();
        for layer in layers {
            let place = eval.space(*layer, now);
            match self.layer_box(*layer) {
                Some([x0, y0, x1, y1]) => {
                    spots.extend([[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|[x, y]| place.point([x, y, 0.0])));
                }
                None => spots.push(eval.anchor_spot(*layer, now)),
            }
        }
        if spots.is_empty() {
            spots.extend([[0.0; 3], [w, h, 0.0]]);
        }
        let ends = |far: fn(f64, f64) -> f64| {
            spots.iter().copied().reduce(|[a, b, c], [x, y, z]| [far(a, x), far(b, y), far(c, z)]).unwrap_or_default()
        };
        let middle = plus(ends(f64::min), ends(f64::max)).map(|n| n / 2.0);
        let far = spots.iter().map(|s| length(minus(*s, middle))).fold(w / 2.0, f64::max);
        Some((middle, far))
    }

    fn things(&self) -> Vec<LayerId> {
        self.comp().map_or_else(Vec::new, |c| c.layers().filter(|l| is_thing(l)).map(|l| l.id).collect())
    }

    /// Looks at space from where he last did, or `from` where the camera stands.
    pub fn look_freely(&mut self, from_camera: bool) {
        let Some(comp) = self.comp().filter(|_| self.has_space()) else { return };
        let (id, before) = (comp.id, self.session.free.get(&comp.id).copied());
        let new = if from_camera {
            self.seen_from().map(|view| FreeView::at_camera(&view))
        } else {
            before.or_else(|| {
                let (middle, far) = self.reach(&self.things())?;
                let ([tilt, turn], lens) = (FIRST, far * FIRST_FAR);
                let back = Space::turned([tilt, turn, 0.0]).z.map(|n| -n * lens);
                Some(FreeView { is_on: true, at: plus(middle, back), tilt, turn, lens, is_flat: false })
            })
        };
        if let Some(new) = new {
            self.session.free.insert(id, FreeView { is_on: true, ..new });
            self.session.view_tool = crate::ViewTool::Select;
        }
    }

    pub fn look_through_camera(&mut self) {
        let free = self.session.comp.and_then(|c| self.session.free.get_mut(&c));
        if let Some(free) = free {
            free.is_on = false;
        }
    }

    /// What he walks around: what is picked in space, else everything there.
    pub fn orbit_middle(&self) -> Option<Spot> {
        let things = self.things();
        let picked: Vec<_> = self.selected().iter().map(|l| l.id).filter(|l| things.contains(l)).collect();
        match picked.as_slice() {
            [] => self.reach(&things).map(|(middle, _)| middle),
            [one] => Some(self.eval().anchor_spot(*one, self.now()?)),
            some => self.reach(some).map(|(middle, _)| middle),
        }
    }

    /// Looks from a side at what he would walk around, which comes to the middle of the picture as large as it was.
    pub fn look_from(&mut self, side: Side) {
        if self.free_view().is_none() {
            self.look_freely(true);
        }
        let Some((middle, view)) = self.orbit_middle().zip(self.free_view()) else { return };
        let free = self.session.comp.and_then(|c| self.session.free.get_mut(&c));
        let Some(free) = free.filter(|f| f.is_on) else { return };
        let away = view.depth(middle) / view.distance;
        let away = if away > NEAREST { away } else { 1.0 };
        let is_upright = free.tilt.abs() > UPRIGHT;
        (free.tilt, free.turn) = match side {
            Side::Front => (0.0, 0.0),
            Side::Right => (0.0, -90.0),
            Side::Top => (-90.0, 0.0),
            Side::Opposite if is_upright => (-free.tilt, free.turn),
            Side::Opposite => (free.tilt, free.turn + 180.0),
        };
        free.is_flat |= side != Side::Opposite;
        free.at = minus(middle, free.place().z.map(|n| n * away * free.distance()));
    }

    /// Walks so many degrees around a spot, which stays where it is in the picture. The perspective comes back.
    pub fn orbit(&mut self, around: Spot, [turn, tilt]: Point) {
        let free = self.session.comp.and_then(|c| self.session.free.get_mut(&c));
        let Some(free) = free.filter(|f| f.is_on) else { return };
        let Some([x, y, away]) = free.place().inverse().map(|back| back.point(around)) else { return };
        let seen = [x, y, away * free.lens / free.distance()];
        free.is_flat = false;
        free.turn += turn;
        free.tilt = (free.tilt + tilt).clamp(-STEEPEST, STEEPEST);
        free.at = minus(around, free.place().direction(seen));
    }

    /// The lines a camera is drawn with when it is seen from outside: its lens, the frame it films and a roof, which is
    /// the way up.
    pub fn camera_lines(&self, camera: LayerId) -> Vec<[Point; 2]> {
        let lines = || {
            let (view, comp, now) = (self.free_view()?, self.comp()?, self.now()?);
            let own = self.eval().view_of(comp, camera, now);
            let ([w, h], place) = (comp.size.map(f64::from), own.place());
            let at = |x: f64, y: f64| place.point([x * w / 2.0 * SIGN, y * h / 2.0 * SIGN, own.distance * SIGN]);
            let frame = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
            let roof = [at(-0.3, -1.12), at(0.0, -1.5), at(0.3, -1.12)];
            let ring = |all: &[Spot]| -> Vec<[Spot; 2]> {
                all.iter().zip(all.iter().cycle().skip(1)).map(|(a, b)| [*a, *b]).collect()
            };
            let all = frame.iter().map(|p| [own.at, *p]).chain(ring(&frame)).chain(ring(&roof));
            Some(all.filter_map(|line| line_in(&view, line)).collect())
        };
        lines().unwrap_or_default()
    }

    /// The frame of the comp at depth 0, as it is seen from outside.
    pub fn comp_lines(&self) -> Vec<[Point; 2]> {
        let Some((view, comp)) = self.free_view().zip(self.comp()) else { return Vec::new() };
        let [w, h] = comp.size.map(f64::from);
        let ends = [[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]];
        ends.iter().zip(ends.iter().cycle().skip(1)).filter_map(|(a, b)| line_in(&view, [*a, *b])).collect()
    }

    /// The cameras that are there now, for who looks from outside.
    pub fn cameras(&self) -> Vec<&Layer> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let is_there =
            |l: &&Layer| l.kind == LayerKind::Camera && l.span.contains(self.session.frame) && !comp.is_muted(l);
        comp.layers().map(|l| &**l).filter(is_there).collect()
    }

    /// The one that films the comp now.
    pub fn filming_camera(&self) -> Option<LayerId> {
        self.eval().camera(self.comp()?, self.now()?)
    }

    /// Picks the one that films now, when there is one that may be touched.
    pub fn pick_filming_camera(&mut self, adds: bool) {
        if let Some(camera) = self.camera_to_move() {
            self.pick_one(Some(camera), adds);
        }
    }

    /// A camera whose lines are this near.
    pub(crate) fn camera_at(&self, at: Point, reach: f64) -> Option<LayerId> {
        self.free_view()?;
        let comp = self.comp()?;
        let is_near = |line: [Point; 2]| from_line(at, line[0], line[1]) <= reach * 1.5;
        let mut open = self.cameras().into_iter().filter(|c| !comp.is_locked(c));
        open.find(|c| self.camera_lines(c.id).into_iter().any(is_near)).map(|c| c.id)
    }

    /// The camera that would be moved by [`App::camera_here`].
    pub(crate) fn camera_to_move(&self) -> Option<LayerId> {
        let comp = self.comp()?;
        let camera = self.filming_camera()?;
        (!comp.is_locked(comp.layer(camera)?)).then_some(camera)
    }

    /// The camera goes to where he looks from, with the same things in the picture. It lets go of what it faced, which
    /// would turn it away again. `seen` = the middle of what the viewer shows of the picture, and how much of the picture
    /// that is when the whole comp would be 1.
    pub fn camera_here(&mut self, (middle, share): (Point, f64)) -> Result<(), EditError> {
        let (Some(view), Some(camera), Some(now)) = (self.free_view(), self.camera_to_move(), self.now()) else {
            return Ok(());
        };
        let (Some((body, _)), Some(comp)) = (self.reach(&self.things()), self.comp()) else { return Ok(()) };
        let own = self.eval().view_of(comp, camera, now).distance;
        let away = view.depth(body).max(view.distance * NEAREST);
        let ([x, y], [mx, my]) = (middle, view.middle);
        let far = away / view.distance;
        let to = [(x - mx) * far, (y - my) * far, away - own * share * far];
        let place = Space { at: view.place().point(to), ..view.place() };
        let above = comp.layer(camera).and_then(|l| l.parent);
        let above = above.map_or(Space::IDENTITY, |p| self.eval().space(p, now));
        let old = self.eval().space_parts(camera, now).turn;
        let parts = above.inverse().unwrap_or(Space::IDENTITY).after(&place).parts([0.0; 3], old);

        let ([px, py, pz], [rx, ry, rz]) = (parts.position.map(tenths), parts.turn.map(tenths));
        let new = [
            (LOOK_AT, Value::Ref(None)),
            ("position", Value::Pair([px, py])),
            ("position_z", Value::Number(pz)),
            ("rotation_x", Value::Number(rx)),
            ("rotation_y", Value::Number(ry)),
            ("rotation", Value::Number(rz)),
        ];
        let (frame, auto) = (self.session.frame, self.session.auto_key);
        self.store.edit("view.camera_here", self.place(), |e| {
            new.iter().try_for_each(|(param, value)| e.change_value(&Address::layer(camera, param), frame, value, auto))
        })?;
        self.look_through_camera();
        Ok(())
    }
}

/// Something to look at: not a camera.
fn is_thing(layer: &Layer) -> bool {
    layer.is_in_space() && layer.kind != LayerKind::Camera
}

/// A line in space as it is seen, without what is behind who looks.
fn line_in(view: &View, [a, b]: [Spot; 2]) -> Option<[Point; 2]> {
    let nearest = view.distance * NEAREST;
    let (from, to) = (view.depth(a) - nearest, view.depth(b) - nearest);
    if from < 0.0 && to < 0.0 {
        return None;
    }
    let meet = || plus(a, minus(b, a).map(|n| n * (from + 1e-9) / (from - to)));
    let (a, b) = (if from < 0.0 { meet() } else { a }, if to < 0.0 { meet() } else { b });
    // The end that was cut lies exactly on the edge, where a hair decides.
    let seen = |spot: Spot| {
        let ([x, y, away], [mx, my]) = (view.from_here(spot), view.middle);
        let w = (away / view.distance).max(NEAREST);
        [mx + x / w, my + y / w]
    };
    Some([seen(a), seen(b)])
}

impl Deep {
    /// Its anchor is behind who looks, so it has no arrows.
    pub fn is_seen(&self) -> bool {
        self.view.project(self.spot).is_some()
    }
}
