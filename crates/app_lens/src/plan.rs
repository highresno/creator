//! Which reflections are worth drawing for a lamp, where the light of each goes in and where it lands.

use crate::design::{Glass, Lens};
use crate::trace::{Coating, Path};
use crate::{FILM, Net};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// The colours light is divided into, in thousandths of a millimetre. With fewer a reflection has stripes.
pub const WAVES: [f64; 9] = [0.44, 0.465, 0.49, 0.515, 0.54, 0.565, 0.59, 0.615, 0.645];
/// The iris is turned this much, so that no blade stands straight.
pub const TURN: f64 = 0.3;
/// Less than this nobody sees.
const FAINT: f64 = 0.0016;
const MOST: usize = 90;
const MOST_THREADS: usize = 8;
/// Rays across and down, to find the way in, and then to see where it lands.
const COARSE: usize = 13;
const CLOSER: usize = 11;
/// With fewer than this of them it is looked at even closer.
const ENOUGH: f64 = 12.0;
const MOST_TIMES_CLOSER: usize = 3;

/// The two surfaces that throw the light back, the front one first. The last number of all is the film. It is what a
/// reflection is called: it stays the same when the lamp moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pair(pub u8, pub u8);

impl Pair {
    fn both(self) -> [usize; 2] {
        [usize::from(self.0), usize::from(self.1)]
    }

    /// Its number among all there could be, from 1.
    pub fn number(self) -> u32 {
        let (front, behind) = (u32::from(self.0), u32::from(self.1));
        behind * behind.saturating_sub(1) / 2 + front + 1
    }
}

/// How the camera is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    pub glass: Glass,
    pub is_squeezed: bool,
    pub stop: f64,
    pub blades: u32,
    /// 0 = straight blades, 1 = a circle.
    pub round: f64,
    pub coating: Coating,
    /// So much light the reflections get, 1 = as in the lens.
    pub reflections: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    /// Where the picture of it is.
    pub at: [f64; 2],
    pub radius: f64,
    /// How much light there is of each colour.
    pub light: [f64; 3],
}

/// What he has done to one reflection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub strength: f64,
    /// Instead of its own colour, and how much instead.
    pub color: [f64; 3],
    pub colored: f64,
    pub is_hidden: bool,
}

impl Change {
    pub const NONE: Self = Self { strength: 1.0, color: [1.0; 3], colored: 0.0, is_hidden: false };

    fn is_gone(&self) -> bool {
        self.is_hidden || self.strength <= 0.0
    }
}

/// All that decides what the reflections look like.
#[derive(Debug, Clone, PartialEq)]
pub struct Flare {
    pub setup: Setup,
    pub lamp: Lamp,
    pub changes: BTreeMap<Pair, Change>,
}

/// One reflection, and where to look for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reflection {
    pub pair: Pair,
    /// Left, bottom, right, top on the front glass: rays from here come through.
    pub from: [f64; 4],
    /// Its middle on the film, before the squeeze is taken out.
    pub middle: [f64; 2],
    pub size: [f64; 2],
    /// So much wider it is made to have room for a lamp that is not a point.
    pub widen: [f64; 2],
    /// How large the lamp itself is in it.
    pub lamp: f64,
    /// How bright it is on average.
    pub light: f64,
    /// How bright what comes straight through would be.
    pub(crate) top: f64,
    pub change: Change,
    /// He can find it, but it is not to be drawn.
    pub is_hidden: bool,
}

impl Reflection {
    /// 0 to 1: the faintest come and go softly.
    pub fn there(&self) -> f64 {
        ((self.light / FAINT - 1.0) / 1.5).clamp(0.0, 1.0)
    }

    /// A few rays are enough.
    pub fn is_faint(&self) -> bool {
        self.light < FAINT * 8.0
    }

    /// How wide and high it is in the picture.
    pub fn seen(&self, squeeze: f64) -> [f64; 2] {
        let ([w, h], [x, y]) = (self.size, self.widen);
        [w * x * squeeze, h * y]
    }
}

/// The reflections of a lamp, the brightest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub lens: &'static Lens,
    /// Where the light comes from, as long as 1.
    pub way: [f64; 3],
    /// The f-stop it really is: the glass has an end.
    pub stop: f64,
    pub iris: f64,
    pub blades: u32,
    pub round: f64,
    pub reflections: Vec<Reflection>,
}

/// Those that were made last, so what stands still is not looked for again.
#[derive(Debug, Default)]
pub struct Plans(Vec<(Flare, Arc<Plan>)>);

impl Plans {
    const KEPT: usize = 16;

    pub fn of(&mut self, flare: &Flare) -> Arc<Plan> {
        if let Some(at) = self.0.iter().position(|(known, _)| known == flare) {
            let found = self.0.remove(at);
            self.0.push(found);
        } else {
            if self.0.len() >= Self::KEPT {
                self.0.remove(0);
            }
            self.0.push((flare.clone(), Arc::new(flare.plan())));
        }
        self.0.last().map_or_else(|| Arc::new(flare.plan()), |(_, plan)| plan.clone())
    }
}

fn unit([x, y, z]: [f64; 3]) -> [f64; 3] {
    let long = x.hypot(y).hypot(z);
    [x / long, y / long, z / long]
}

fn soft(n: f64) -> f64 {
    let n = n.clamp(0.0, 1.0);
    n * n * (3.0 - 2.0 * n)
}

impl Flare {
    pub fn plan(&self) -> Plan {
        let Setup { glass, is_squeezed, stop, blades, round, .. } = self.setup;
        let lens = Lens::of(glass, is_squeezed);
        let stop = stop.max(lens.widest);
        let [x, y] = self.lamp.at;
        // All open there are no blades in the way.
        let round = 1.0 - (1.0 - round) * ((stop / lens.widest - 1.0) / 0.5).clamp(0.0, 1.0);
        let way = unit([x / lens.focal, y / lens.focal, 1.0]);
        let iris = lens.iris_at(stop);
        let mut plan = Plan { lens, way, stop, iris, blades, round, reflections: Vec::new() };
        let mut all = self.look_for(&plan, &lens.pairs().collect::<Vec<_>>());
        all.sort_by(|a, b| b.light.total_cmp(&a.light).then(a.pair.cmp(&b.pair)));
        all.truncate(MOST);
        plan.reflections = all;
        plan
    }

    /// There are hundreds of pairs and a new picture many times a second, so several look at once.
    fn look_for(&self, plan: &Plan, pairs: &[[usize; 2]]) -> Vec<Reflection> {
        shared(pairs, |pair| self.reflection(plan, *pair))
    }

    /// `None` = there is nothing to see of it.
    fn reflection(&self, plan: &Plan, [front, behind]: [usize; 2]) -> Option<Reflection> {
        let (lens, coating) = (plan.lens, self.setup.coating);
        let pair = Pair(u8::try_from(front).ok()?, u8::try_from(behind).ok()?);
        let change = self.changes.get(&pair).copied();
        let strength = change.map_or(1.0, |c| c.strength);
        let thrown = |wave: &f64| lens.thrown_back(front, *wave, coating) * lens.thrown_back(behind, *wave, coating);
        let light = self.lamp.light.into_iter().fold(0.0, f64::max) * self.setup.reflections / plan.opening();
        let top = WAVES.iter().map(thrown).fold(0.0, f64::max) * light;
        if top * strength.max(1.0) * 400.0 <= FAINT {
            return None;
        }
        let radius = self.lamp.radius / lens.focal;
        let mut found = plan.search(pair, radius)?;
        let [w, h] = found.seen(1.0);
        let average = top * strength.max(1.0) * found.light / (w.max(0.05) * h.max(0.05));
        let [x, y] = found.middle;
        let is_beside = (x.abs() - w) * lens.squeeze > FILM / 2.0 || y.abs() - h > FILM / 2.0;
        let average = if is_beside { average * 0.2 } else { average };
        // What he has changed is always there to be found.
        found.light = if change.is_some() { average.max(FAINT * 3.0) } else { average };
        found.top = top;
        found.is_hidden = change.is_some_and(|c| c.is_gone());
        found.change = change.unwrap_or(Change::NONE);
        (found.light > FAINT).then_some(found)
    }
}

/// What rays that came through say together.
struct Rays {
    /// How many there were.
    sum: f64,
    /// On the film.
    middle: [f64; 2],
    size: [f64; 2],
    /// Where most of them went in.
    from: [f64; 2],
    /// How much of the front glass each stands for.
    piece: f64,
    within: [f64; 4],
}

impl Plan {
    /// The area of the opening the light comes in through.
    pub fn opening(&self) -> f64 {
        PI * (self.lens.focal / (2.0 * self.stop)).powi(2)
    }

    /// How far out in the iris a place is, 1 = at the edge of a blade.
    pub fn in_iris(&self, [x, y]: [f64; 2]) -> f64 {
        let (far, step) = (x.hypot(y), TAU / f64::from(self.blades.max(3)));
        let turned = (y.atan2(x) + TURN).rem_euclid(step) - step / 2.0;
        far * (1.0 + (turned.cos() / (step / 2.0).cos() - 1.0) * (1.0 - self.round))
    }

    /// `light` of what it gives is how much of the front glass comes through.
    fn search(&self, pair: Pair, radius: f64) -> Option<Reflection> {
        let round = |[x, y]: [f64; 2]| x.hypot(y);
        let path = Path { lens: self.lens, pair: pair.both(), iris: self.iris, shape: &round };
        let mut within = way_in(&path, self.way)?;
        let mut rays = self.closer(&path, within)?;
        // Where only a few came through, nobody knows yet how large it is.
        for _ in 0..MOST_TIMES_CLOSER {
            if rays.sum >= ENOUGH {
                break;
            }
            within = rays.within;
            rays = self.closer(&path, within)?;
        }
        let Rays { sum, middle, size, from, piece, within } = rays;
        let lamp = lamp_in(&path, from, self.way, radius);
        let widen = |n: usize| (size[n].hypot(2.0 * lamp[n]) / size[n].max(1e-3)).max(1.0);
        Some(Reflection {
            pair,
            from: within,
            middle,
            size,
            widen: [widen(0), widen(1)],
            lamp: (lamp[0] * self.lens.squeeze).min(lamp[1]),
            light: sum * piece,
            top: 0.0,
            change: Change::NONE,
            is_hidden: false,
        })
    }

    /// Rays from a part of the front glass. Every one counts with a soft weight, so nothing moves in steps when the lamp
    /// does.
    fn closer(&self, path: &Path<'_>, [u0, v0, u1, v1]: [f64; 4]) -> Option<Rays> {
        let [du, dv] = [u1 - u0, v1 - v0].map(|n| n / (CLOSER - 1) as f64);
        let (mut sum, mut at, mut squares, mut from) = (0.0, [0.0; 2], [0.0; 2], [0.0; 2]);
        let mut inside: Option<[f64; 4]> = None;
        for (i, j) in (0..CLOSER * CLOSER).map(|n| (n % CLOSER, n / CLOSER)) {
            let (u, v) = (u0 + i as f64 * du, v0 + j as f64 * dv);
            let Some(landed) = path.follow([u, v], self.way).filter(|l| l.edge() <= 1.3) else { continue };
            let [l, b, r, t] = inside.unwrap_or([u, v, u, v]);
            inside = Some([l.min(u - du), b.min(v - dv), r.max(u + du), t.max(v + dv)]);
            let weight = soft((1.3 - landed.edge()) / 0.5);
            sum += weight;
            for (n, (place, start)) in landed.at.into_iter().zip([u, v]).enumerate() {
                at[n] += weight * place;
                squares[n] += weight * place * place;
                from[n] += weight * start;
            }
        }
        let [l, b, r, t] = inside.filter(|_| sum >= 1e-3)?;
        let (middle, from) = (at.map(|n| n / sum), from.map(|n| n / sum));
        let size = [0, 1].map(|n| 4.0 * (squares[n] / sum - middle[n] * middle[n]).max(0.0).sqrt());
        let within = [l.max(u0), b.max(v0), r.min(u1), t.min(v1)];
        Some(Rays { sum, middle, size, from, piece: du * dv, within })
    }

    /// To find what lies under a place in the picture. It takes a while to make, and is quick to ask.
    pub fn map(&self) -> Map {
        let all = shared(&self.reflections, |r| Some((r.clone(), Net::new(self, r, 18))));
        Map(all)
    }

    /// The edge of a reflection in the picture as many short lines, and whether it is hidden.
    pub fn outline(&self, pair: Pair) -> Option<(Vec<[[f64; 2]; 2]>, bool)> {
        let found = self.reflections.iter().find(|r| r.pair == pair)?;
        Some((Net::new(self, found, 40).edge(), found.is_hidden))
    }
}

/// Where the reflections are, for a pointer.
pub struct Map(Vec<(Reflection, Net)>);

impl Map {
    /// Those under a place in the picture, the brightest first and the hidden ones last.
    pub fn under(&self, at: [f64; 2]) -> Vec<Pair> {
        let light = |(r, net): &(Reflection, Net)| {
            let strength = if r.is_hidden { 1.0 } else { r.change.strength };
            r.top * strength * net.gathered(at)
        };
        let mut all: Vec<_> = self.0.iter().map(|one| (&one.0, light(one))).filter(|(_, l)| *l > 0.02).collect();
        all.sort_by(|(a, x), (b, y)| a.is_hidden.cmp(&b.is_hidden).then(y.total_cmp(x)));
        all.into_iter().map(|(r, _)| r.pair).collect()
    }
}

/// The same work for each of them, by several at once. In no order.
fn shared<A: Sync, B: Send>(all: &[A], work: impl Fn(&A) -> Option<B> + Sync) -> Vec<B> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(MOST_THREADS);
    let part = |first: usize| all.iter().skip(first).step_by(threads).filter_map(&work).collect::<Vec<_>>();
    std::thread::scope(|scope| {
        let part = &part;
        let others: Vec<_> = (1..threads).map(|first| scope.spawn(move || part(first))).collect();
        let mut out = part(0);
        out.extend(others.into_iter().filter_map(|o| o.join().ok()).flatten());
        out
    })
}

/// Left, bottom, right, top on the front glass of the rays that come through, with some room.
fn way_in(path: &Path<'_>, way: [f64; 3]) -> Option<[f64; 4]> {
    let half = path.lens.surfaces.first()?.half * 1.02;
    let step = 2.0 * half / (COARSE - 1) as f64;
    let place = |n: usize| n as f64 * step - half;
    let rays: Vec<_> = (0..COARSE * COARSE).map(|n| path.follow([place(n % COARSE), place(n / COARSE)], way)).collect();
    let ray = |i: usize, j: usize| rays.get(j * COARSE + i).copied().flatten();
    let near = |i: usize, j: usize| if i < COARSE { ray(i, j) } else { None };
    let mut out: Option<[f64; 4]> = None;
    for (i, j) in (0..COARSE * COARSE).map(|n| (n % COARSE, n / COARSE)) {
        let Some(own) = ray(i, j) else { continue };
        let before = [i.checked_sub(1).and_then(|i| ray(i, j)), j.checked_sub(1).and_then(|j| ray(i, j))];
        let beside = before.into_iter().chain([near(i + 1, j), near(i, j + 1)]);
        // Between it and the next one may be one that comes through.
        let change = beside.flatten().map(|n| (own.iris - n.iris).abs()).fold(0.0, f64::max);
        if own.iris - change * 1.1 < 1.02 && own.glass < 1.35 {
            let (u, v, more) = (place(i), place(j), step * 0.6);
            let [l, b, r, t] = out.unwrap_or([u, v, u, v]);
            out = Some([l.min(u - more), b.min(v - more), r.max(u + more), t.max(v + more)]);
        }
    }
    out
}

/// How far a ray from the edge of the lamp lands from one from its middle.
fn lamp_in(path: &Path<'_>, from: [f64; 2], way: [f64; 3], radius: f64) -> [f64; 2] {
    let [dx, dy, dz] = way;
    let Some(middle) = path.follow(from, way) else { return [0.0; 2] };
    let beside = |way| path.follow(from, way).map(|l| l.at);
    let [x, y] = middle.at;
    let across = beside([dx + radius, dy, dz]).map_or(0.0, |[to, _]| (to - x).abs());
    let down = beside([dx, dy + radius, dz]).map_or(0.0, |[_, to]| (to - y).abs());
    [across, down]
}
