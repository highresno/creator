//! Works through one order in the helper: frame by frame, from where he painted, towards where he looks.

use crate::cover;
use crate::edges::Around;
use crate::fault::CutoutFault;
use crate::film::Film;
use crate::model::follow::{Follower, Found, Trail};
use crate::model::hair::{Hair, Strand};
use crate::model::net::Runtime;
use crate::model::soft::Soft;
use crate::order::{Edge, Order, Plan, Way};
use crate::paint;
use crate::pixels::Plane;
use app_frames::{FrameStore, Shelf};
use app_project::content::HintStroke;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The kinds on the shelves.
pub(crate) const EDGE: &str = "edge";
const FOUND: &str = "found";
/// What the model of hair remembered after a frame, so it can go on from there.
const STRAND: &str = "strand";
/// It is put away each time so many frames are done, and when the work stops.
const PUT_AWAY: usize = 100;
/// When what it follows is so unlike what was found, it begins again.
const UNLIKE: f32 = 0.75;
/// But not sooner than this after it last began.
const NOT_AGAIN: usize = 24;

/// What the helper is asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Job {
    pub id: u64,
    pub order: Order,
    /// First and last of the frames that are wanted, both with.
    pub frames: [i64; 2],
    /// Where he looks. That side is made first.
    pub near: i64,
}

/// Where things are.
#[derive(Debug, Clone)]
pub(crate) struct Places {
    pub store: FrameStore,
    pub runtime: PathBuf,
    pub models: PathBuf,
    pub longest: u32,
}

/// The models, loaded the first time each is needed.
pub(crate) struct Models {
    runtime: Runtime,
    places: Places,
    follower: Option<Follower>,
    hair: Option<Hair>,
    soft: Option<Soft>,
}

/// Has a frame been made? `true` = go on.
pub(crate) type Tell<'a> = &'a mut dyn FnMut(Option<i64>) -> bool;

impl Models {
    pub fn open(places: &Places) -> Result<Self, CutoutFault> {
        let runtime = Runtime::open(&places.runtime)?;
        Ok(Self { runtime, places: places.clone(), follower: None, hair: None, soft: None })
    }

    fn follower(&mut self) -> Result<&mut Follower, CutoutFault> {
        load(&mut self.follower, || Follower::load(&self.runtime, &self.places.models))
    }

    fn hair(&mut self) -> Result<&mut Hair, CutoutFault> {
        load(&mut self.hair, || Hair::load(&self.runtime, &self.places.models))
    }

    fn soft(&mut self) -> Result<&mut Soft, CutoutFault> {
        load(&mut self.soft, || Soft::load(&self.runtime, &self.places.models))
    }

    /// Makes what is missing. What was made before it was stopped is kept.
    pub fn run(&mut self, job: &Job, tell: Tell<'_>) -> Result<(), CutoutFault> {
        let mark = job.order.mark()?;
        let plan = Plan::new(&job.order, &mark).ok_or(CutoutFault::Canceled)?;
        plan.all_keys().for_each(|keys| {
            self.places.store.shelf(&keys.found).used();
            self.places.store.shelf(&keys.edge).used();
        });
        let film = Film::open(&job.order, self.places.longest)?;
        let mut walk = Walk { models: self, order: &job.order, plan: &plan, film, trail: Trail::default(), hold: None };
        let [first, last] = job.frames;
        let reach = |way| match way {
            Way::Forward => last - plan.start,
            Way::Back => plan.start - first,
        };
        let mut ways = [Way::Forward, Way::Back];
        if job.near < plan.start {
            ways.reverse();
        }
        for way in ways {
            // The start itself is made with the way forward, also when only frames before it are wanted.
            let from = usize::from(way == Way::Back);
            let Ok(reach) = usize::try_from(reach(way).max(from as i64 - 1).max(0)) else { continue };
            if from <= reach && !walk.walk(way, from..=reach, tell)? {
                return Err(CutoutFault::Canceled);
            }
        }
        Ok(())
    }
}

fn load<T>(slot: &mut Option<T>, load: impl FnOnce() -> Result<T, CutoutFault>) -> Result<&mut T, CutoutFault> {
    if slot.is_none() {
        *slot = Some(load()?);
    }
    slot.as_mut().ok_or(CutoutFault::Canceled)
}

struct Walk<'a> {
    models: &'a mut Models,
    order: &'a Order,
    plan: &'a Plan,
    film: Film,
    trail: Trail,
    /// What the model of hair remembers, and after which step.
    hold: Option<Hold>,
}

struct Hold {
    step: usize,
    /// Steps since it began, and what it remembers. `None` = there was nothing to see.
    held: Option<(usize, Strand)>,
}

impl Hold {
    fn to_bytes(&self) -> Vec<u8> {
        let Some((age, strand)) = &self.held else { return Vec::new() };
        [(*age as u64).to_le_bytes().to_vec(), strand.to_bytes()].concat()
    }

    fn from_bytes(step: usize, bytes: &[u8], size: [usize; 2]) -> Option<Self> {
        if bytes.is_empty() {
            return Some(Self { step, held: None });
        }
        let (age, rest) = bytes.split_first_chunk::<8>()?;
        let strand = Strand::from_bytes(rest).filter(|s| s.size() == size)?;
        Some(Self { step, held: Some((u64::from_le_bytes(*age) as usize, strand)) })
    }
}

impl Walk<'_> {
    /// `false` = it was stopped.
    fn walk(&mut self, way: Way, steps: std::ops::RangeInclusive<usize>, tell: Tell<'_>) -> Result<bool, CutoutFault> {
        (self.trail, self.hold) = (Trail::default(), None);
        for step in steps {
            let frame = self.plan.frame(way, step);
            let shelf = self.shelf(way, step, false)?;
            let is_new = !shelf.has(frame, EDGE);
            if is_new {
                let found = self.found(way, step)?;
                let edge = self.edge(way, step, &found)?;
                let bytes = cover::to_bytes(&edge).map_err(disk)?;
                shelf.write(frame, EDGE, &bytes).map_err(disk)?;
                if step % PUT_AWAY == PUT_AWAY - 1 {
                    self.put_away(way)?;
                }
            }
            if !tell(is_new.then_some(frame)) {
                self.put_away(way)?;
                return Ok(false);
            }
        }
        self.put_away(way)?;
        Ok(true)
    }

    fn shelf(&self, way: Way, step: usize, is_found: bool) -> Result<Shelf, CutoutFault> {
        let (_, keys) = self.plan.part(way, step).ok_or(CutoutFault::Canceled)?;
        Ok(self.models.places.store.shelf(if is_found { &keys.found } else { &keys.edge }))
    }

    fn old(&self, way: Way, step: usize) -> Result<Option<Found>, CutoutFault> {
        // The start is the same for both ways, and lies with the way forward.
        let way = if step == 0 { Way::Forward } else { way };
        let bytes = self.shelf(way, step, true)?.read(self.plan.frame(way, step), FOUND).map_err(disk)?;
        Ok(bytes.as_deref().and_then(Found::from_bytes))
    }

    /// Where it is in this frame, from the disk or by following it from the ones before.
    fn found(&mut self, way: Way, step: usize) -> Result<Found, CutoutFault> {
        if let Some(found) = self.old(way, step)? {
            return Ok(found);
        }
        // Something may have taken some of those it needs from the disk, and some of those that they need.
        let mut first = step;
        while let Some(before) = self.missing(way, first)? {
            first = before;
        }
        for step in first..step {
            if self.old(way, step)?.is_none() {
                self.follow(way, step)?;
            }
        }
        self.follow(way, step)
    }

    /// The first one that `step` needs and that is neither remembered nor on the disk.
    fn missing(&self, way: Way, step: usize) -> Result<Option<usize>, CutoutFault> {
        for before in Trail::needs(step, &self.plan.painted(way)) {
            if !self.trail.knows(before, step) && self.old(way, before)?.is_none() {
                return Ok(Some(before));
            }
        }
        Ok(None)
    }

    /// Takes in again what it has to remember at this step.
    fn learn(&mut self, way: Way, step: usize) -> Result<(), CutoutFault> {
        for before in Trail::needs(step, &self.plan.painted(way)) {
            if self.trail.knows(before, step) {
                continue;
            }
            let found = self.old(way, before)?.ok_or_else(|| CutoutFault::Damaged(before.to_string()))?;
            // Of those further back only a note is remembered, which needs no picture.
            let photo = if found.is_painted() || Trail::is_near(before, step) {
                Some(self.film.photo(self.plan.frame(way, before), way)?)
            } else {
                None
            };
            self.models.follower()?.go_on(&mut self.trail, before, photo.as_deref(), &found)?;
        }
        Ok(())
    }

    fn follow(&mut self, way: Way, step: usize) -> Result<Found, CutoutFault> {
        self.learn(way, step)?;
        let frame = self.plan.frame(way, step);
        let photo = self.film.photo(frame, way)?;
        let strokes: Vec<&HintStroke> =
            self.order.hints.strokes.iter().filter(|s| s.frame == frame).map(|s| &**s).collect();
        let size = self.order.size;
        let points = paint::points(&strokes, size);
        let force = |plane: &mut Plane| paint::force(&strokes, size, plane);
        let paint = (!strokes.is_empty()).then_some((points.as_slice(), &force as &dyn Fn(&mut Plane)));
        let found = self.models.follower()?.follow(&mut self.trail, step, &photo, paint)?;
        let way = if step == 0 { Way::Forward } else { way };
        self.shelf(way, step, true)?.write(frame, FOUND, &found.to_bytes()).map_err(disk)?;
        Ok(found)
    }

    fn edge(&mut self, way: Way, step: usize, found: &Found) -> Result<Plane, CutoutFault> {
        let size = self.film.size();
        if !found.is_seen() {
            self.hold = Some(Hold { step, held: None });
            return Ok(Plane::even(size, 0.0));
        }
        let around = Around::new(found, size);
        match self.order.edge {
            Edge::Sharp => Ok(around.sharp()),
            Edge::Soft => {
                let photo = self.film.photo(self.plan.frame(way, step), way)?;
                self.models.soft()?.edge(&photo, &around.known())
            }
            Edge::Hair => self.hair(way, step, &around).map(|edge| around.hair(&edge)),
        }
    }

    fn hair(&mut self, way: Way, step: usize, around: &Around) -> Result<Plane, CutoutFault> {
        let (from, _) = self.plan.part(way, step).ok_or(CutoutFault::Canceled)?;
        if step > from && self.hold.as_ref().is_none_or(|h| h.step + 1 != step) {
            // It goes on from the last time it was put away, and does again what came after that.
            self.hold = self.put_away_before(way, from, step)?;
            let first = self.hold.as_ref().map_or(from, |h| h.step + 1);
            for before in first..step {
                let found = self.found(way, before)?;
                if found.is_seen() {
                    let around = Around::new(&found, self.film.size());
                    self.next_hair(way, (from, before), &around)?;
                } else {
                    self.hold = Some(Hold { step: before, held: None });
                }
            }
        }
        self.next_hair(way, (from, step), around)
    }

    /// When all before it is held.
    fn next_hair(&mut self, way: Way, (from, step): (usize, usize), around: &Around) -> Result<Plane, CutoutFault> {
        let photo = self.film.photo(self.plan.frame(way, step), way)?;
        let held = self.hold.take().filter(|_| step > from).and_then(|h| h.held);
        if let Some((age, mut strand)) = held {
            let edge = self.models.hair()?.next(&mut strand, &photo)?;
            if age + 1 < NOT_AGAIN || around.agrees(&edge) >= UNLIKE {
                self.hold = Some(Hold { step, held: Some((age + 1, strand)) });
                return Ok(edge);
            }
        }
        let (strand, edge) = self.models.hair()?.begin(&photo, &around.whole())?;
        self.hold = Some(Hold { step, held: Some((0, strand)) });
        Ok(edge)
    }

    fn put_away_before(&self, way: Way, from: usize, step: usize) -> Result<Option<Hold>, CutoutFault> {
        let shelf = self.shelf(way, step, false)?;
        let steps = shelf.frames(STRAND).map_err(disk)?.into_iter().map(|frame| self.plan.place(frame));
        let steps = steps.filter(|(of, at)| (*of == way || *at == 0) && (from..step).contains(at));
        let Some((_, last)) = steps.max_by_key(|(_, at)| *at) else { return Ok(None) };
        let bytes = shelf.read(self.plan.frame(way, last), STRAND).map_err(disk)?;
        Ok(bytes.and_then(|bytes| Hold::from_bytes(last, &bytes, self.film.size())))
    }

    /// Only the last one is kept: it is large.
    fn put_away(&self, way: Way) -> Result<(), CutoutFault> {
        let Some(hold) = &self.hold else { return Ok(()) };
        let (shelf, frame) = (self.shelf(way, hold.step, false)?, self.plan.frame(way, hold.step));
        if shelf.has(frame, STRAND) {
            return Ok(());
        }
        shelf.write(frame, STRAND, &hold.to_bytes()).map_err(disk)?;
        let old = shelf.frames(STRAND).map_err(disk)?;
        old.iter().filter(|f| **f != frame).for_each(|f| shelf.remove(*f, STRAND));
        Ok(())
    }
}

fn disk(why: std::io::Error) -> CutoutFault {
    CutoutFault::Disk(why.to_string())
}
