//! Works through one order in the helper: frame by frame, from where he painted, towards where he looks.

use crate::cover;
use crate::edges::Around;
use crate::fault::CutoutFault;
use crate::film::Film;
use crate::films::Marked;
use crate::model::follow::{Follower, Found, Trail};
use crate::model::hair::{Hair, Strand};
use crate::model::net::Runtime;
use crate::model::soft::Soft;
use crate::order::{Edge, Line, Order, Plan, Seed, Way};
use crate::paint;
use crate::pixels::{Photo, Plane};
use app_frames::{FrameStore, Shelf};
use app_project::content::HintStroke;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The kinds on the shelves.
pub(crate) const EDGE: &str = "edge";
/// What an edge is to be found from: see [`asked`].
pub(crate) const ASKED: &str = "asked";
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
    pub mark: Marked,
}

/// The edge of something that is cut out already, in one picture. What is known of it lies on the shelf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct MatteJob {
    pub id: u64,
    pub shelf: String,
    pub frame: i64,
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
        let mark = job.mark.of(job.order.mark()?);
        let plan = Plan::new(&job.order, &mark).ok_or(CutoutFault::Canceled)?;
        plan.all_keys().for_each(|keys| {
            self.places.store.shelf(&keys.found).used();
            self.places.store.shelf(&keys.edge).used();
        });
        let work = plan.work(job.frames, job.near, |frame| {
            plan.keys(frame).is_some_and(|keys| self.places.store.shelf(&keys.edge).has(frame, EDGE))
        });
        let film = Film::open(&job.order, self.places.longest)?;
        let mut walk = Walk { models: self, order: &job.order, plan: &plan, film, on: None };
        for (line, last) in work {
            if !walk.walk(line, last, tell)? {
                return Err(CutoutFault::Canceled);
            }
        }
        Ok(())
    }
}

impl Models {
    /// Takes what is asked from the shelf, and puts the edge there instead.
    pub fn matte(&mut self, job: &MatteJob) -> Result<(), CutoutFault> {
        let shelf = self.places.store.shelf(&job.shelf);
        let damaged = || CutoutFault::Damaged(job.frame.to_string());
        let bytes = shelf.read(job.frame, ASKED).map_err(disk)?.ok_or_else(damaged)?;
        let (photo, known) = asked(&bytes).ok_or_else(damaged)?;
        let edge = self.soft()?.edge(&photo, &known)?;
        shelf.write(job.frame, EDGE, &cover::to_bytes(&edge).map_err(disk)?).map_err(disk)?;
        shelf.remove(job.frame, ASKED);
        Ok(())
    }
}

/// The two sides, and then red, green, blue and what is known, a byte for each. `None` = it is not whole.
fn asked(bytes: &[u8]) -> Option<(Photo, Plane)> {
    let (sides, texels) = bytes.split_first_chunk::<8>()?;
    let [[a, b, c, d], [e, f, g, h]] = sides.as_chunks::<4>().0 else { return None };
    let size = [[*a, *b, *c, *d], [*e, *f, *g, *h]].map(|n| u32::from_le_bytes(n) as usize);
    let texels = texels.as_chunks::<4>().0;
    if size[0].checked_mul(size[1])? != texels.len() || texels.is_empty() {
        return None;
    }
    let plane = |n: usize| Plane::new(size, texels.iter().map(|texel| f32::from(texel[n]) / 255.0).collect());
    Some((Photo { size, colors: std::array::from_fn(plane) }, plane(3)))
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
    /// The line that is followed now, and what is remembered of it.
    on: Option<On>,
}

struct On {
    line: Line,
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
    fn walk(&mut self, line: Line, last: usize, tell: Tell<'_>) -> Result<bool, CutoutFault> {
        self.on = None;
        // The start itself lies with the way forward. Those before the ones that are wanted are made too: they lead there.
        for step in usize::from(line.way == Way::Back)..=last {
            let frame = self.plan.frame(line, step);
            let shelf = self.shelf(line, step, false)?;
            let is_new = !shelf.has(frame, EDGE);
            if is_new {
                let found = self.found(line, step)?;
                let edge = self.edge(line, step, &found)?;
                let bytes = cover::to_bytes(&edge).map_err(disk)?;
                shelf.write(frame, EDGE, &bytes).map_err(disk)?;
                if step % PUT_AWAY == PUT_AWAY - 1 {
                    self.put_away()?;
                }
            }
            // Only of what is shown: what lies under it is no news.
            let is_shown = is_new && self.plan.place(frame) == (line, step);
            if !tell(is_shown.then_some(frame)) {
                self.put_away()?;
                return Ok(false);
            }
        }
        self.put_away()?;
        Ok(true)
    }

    fn shelf(&self, line: Line, step: usize, is_found: bool) -> Result<Shelf, CutoutFault> {
        let (_, keys) = self.plan.part(line, step).ok_or(CutoutFault::Canceled)?;
        Ok(self.models.places.store.shelf(if is_found { &keys.found } else { &keys.edge }))
    }

    /// What is remembered of this line. Of another one nothing is.
    fn on(&mut self, line: Line) -> &mut On {
        let on = self.on.take().filter(|on| on.line == line);
        self.on.insert(on.unwrap_or_else(|| On { line, trail: Trail::default(), hold: None }))
    }

    fn old(&self, line: Line, step: usize) -> Result<Option<Found>, CutoutFault> {
        let line = home(line, step);
        let bytes = self.shelf(line, step, true)?.read(self.plan.frame(line, step), FOUND).map_err(disk)?;
        Ok(bytes.as_deref().and_then(Found::from_bytes))
    }

    /// Where it is in this frame, from the disk or by following it from the ones before.
    fn found(&mut self, line: Line, step: usize) -> Result<Found, CutoutFault> {
        if let Some(found) = self.old(line, step)? {
            return Ok(found);
        }
        self.lead_to(line, step)?;
        self.find(line, step)
    }

    /// Something may have taken some of those it needs from the disk, and some of those that they need.
    fn lead_to(&mut self, line: Line, step: usize) -> Result<(), CutoutFault> {
        let mut first = step;
        while let Some(before) = self.missing(line, first)? {
            first = before;
        }
        for step in first..step {
            if self.old(line, step)?.is_none() {
                self.find(line, step)?;
            }
        }
        Ok(())
    }

    /// The first one that `step` needs and that is neither remembered nor on the disk.
    fn missing(&mut self, line: Line, step: usize) -> Result<Option<usize>, CutoutFault> {
        for before in Trail::needs(step, &self.plan.painted(line)) {
            if !self.on(line).trail.knows(before, step) && self.old(line, before)?.is_none() {
                return Ok(Some(before));
            }
        }
        Ok(None)
    }

    /// Takes in again what it has to remember at this step.
    fn learn(&mut self, line: Line, step: usize) -> Result<(), CutoutFault> {
        for before in Trail::needs(step, &self.plan.painted(line)) {
            if self.on(line).trail.knows(before, step) {
                continue;
            }
            let found = self.old(line, before)?.ok_or_else(|| CutoutFault::Damaged(before.to_string()))?;
            // Of those further back only a note is remembered, which needs no picture.
            let photo = if found.is_painted() || Trail::is_near(before, step) {
                Some(self.film.photo(self.plan.frame(line, before), line.way)?)
            } else {
                None
            };
            let on = self.on.as_mut().ok_or(CutoutFault::Canceled)?;
            self.models.follower()?.go_on(&mut on.trail, before, photo.as_deref(), &found)?;
        }
        Ok(())
    }

    /// When all it needs is there.
    fn find(&mut self, line: Line, step: usize) -> Result<Found, CutoutFault> {
        let frame = self.plan.frame(line, step);
        let found = match self.plan.seed(line).filter(|_| step == 0) {
            Some(seed) => self.begin(seed)?,
            None => {
                let base = self.order.hints.base().iter().filter(|s| line.chain == 0 && s.frame == frame);
                let strokes: Vec<&HintStroke> = base.map(|s| &**s).collect();
                self.ask(line, step, &strokes)?
            }
        };
        self.shelf(home(line, step), step, true)?.write(frame, FOUND, &found.to_bytes()).map_err(disk)?;
        Ok(found)
    }

    /// How what is worked out again begins: with what was found there, and what he has done to it since.
    fn begin(&mut self, seed: &Seed) -> Result<Found, CutoutFault> {
        let (line, step) = seed.before;
        let mut found = if seed.asks.is_empty() {
            self.found(line, step)?
        } else {
            self.lead_to(line, step)?;
            let asks: Vec<&HintStroke> = seed.asks.iter().map(|s| &**s).collect();
            let found = self.ask(line, step, &asks)?;
            // It remembers another answer now than the one that line has there.
            self.on = None;
            found
        };
        let fixed: Vec<&HintStroke> = seed.fixed.iter().map(|s| &**s).collect();
        let size = self.order.size;
        found.make_sure(|plane| paint::force(&fixed, size, 1.0, plane));
        Ok(found)
    }

    fn ask(&mut self, line: Line, step: usize, strokes: &[&HintStroke]) -> Result<Found, CutoutFault> {
        self.learn(line, step)?;
        let photo = self.film.photo(self.plan.frame(line, step), line.way)?;
        let size = self.order.size;
        let points = paint::points(strokes, size);
        let force = |plane: &mut Plane| paint::force(strokes, size, paint::CORE, plane);
        let paint = (!strokes.is_empty()).then_some((points.as_slice(), &force as &dyn Fn(&mut Plane)));
        self.on(line);
        let on = self.on.as_mut().ok_or(CutoutFault::Canceled)?;
        self.models.follower()?.follow(&mut on.trail, step, &photo, paint)
    }

    fn edge(&mut self, line: Line, step: usize, found: &Found) -> Result<Plane, CutoutFault> {
        let size = self.film.size();
        if !found.is_seen() {
            self.on(line).hold = Some(Hold { step, held: None });
            return Ok(Plane::even(size, 0.0));
        }
        let around = Around::new(found, size);
        match self.order.edge {
            Edge::Sharp => Ok(around.sharp()),
            Edge::Soft => {
                let photo = self.film.photo(self.plan.frame(line, step), line.way)?;
                self.models.soft()?.edge(&photo, &around.known())
            }
            Edge::Hair => self.hair(line, step, &around).map(|edge| around.hair(&edge)),
        }
    }

    fn hair(&mut self, line: Line, step: usize, around: &Around) -> Result<Plane, CutoutFault> {
        let (from, _) = self.plan.part(line, step).ok_or(CutoutFault::Canceled)?;
        if step > from && self.on(line).hold.as_ref().is_none_or(|h| h.step + 1 != step) {
            // It goes on from the last time it was put away, and does again what came after that.
            let hold = self.put_away_before(line, from, step)?;
            let first = hold.as_ref().map_or(from, |h| h.step + 1);
            self.on(line).hold = hold;
            for before in first..step {
                let found = self.found(line, before)?;
                if found.is_seen() {
                    let around = Around::new(&found, self.film.size());
                    self.next_hair(line, (from, before), &around)?;
                } else {
                    self.on(line).hold = Some(Hold { step: before, held: None });
                }
            }
        }
        self.next_hair(line, (from, step), around)
    }

    /// When all before it is held.
    fn next_hair(&mut self, line: Line, (from, step): (usize, usize), around: &Around) -> Result<Plane, CutoutFault> {
        let photo = self.film.photo(self.plan.frame(line, step), line.way)?;
        let held = self.on(line).hold.take().filter(|_| step > from).and_then(|h| h.held);
        if let Some((age, mut strand)) = held {
            let edge = self.models.hair()?.next(&mut strand, &photo)?;
            if age + 1 < NOT_AGAIN || around.agrees(&edge) >= UNLIKE {
                self.on(line).hold = Some(Hold { step, held: Some((age + 1, strand)) });
                return Ok(edge);
            }
        }
        let (strand, edge) = self.models.hair()?.begin(&photo, &around.whole())?;
        self.on(line).hold = Some(Hold { step, held: Some((0, strand)) });
        Ok(edge)
    }

    fn put_away_before(&self, line: Line, from: usize, step: usize) -> Result<Option<Hold>, CutoutFault> {
        let shelf = self.shelf(line, step, false)?;
        let start = self.plan.frame(line, 0);
        let steps = shelf.frames(STRAND).map_err(disk)?.into_iter().map(|frame| {
            let is_back = frame < start || frame == start && line.way == Way::Back;
            (is_back, frame.abs_diff(start) as usize)
        });
        let steps = steps.filter(|(is_back, at)| *is_back == (line.way == Way::Back) && (from..step).contains(at));
        let Some((_, last)) = steps.max_by_key(|(_, at)| *at) else { return Ok(None) };
        let bytes = shelf.read(self.plan.frame(line, last), STRAND).map_err(disk)?;
        Ok(bytes.and_then(|bytes| Hold::from_bytes(last, &bytes, self.film.size())))
    }

    /// Only the last one is kept: it is large.
    fn put_away(&self) -> Result<(), CutoutFault> {
        let Some(On { line, hold: Some(hold), .. }) = &self.on else { return Ok(()) };
        let (shelf, frame) = (self.shelf(*line, hold.step, false)?, self.plan.frame(*line, hold.step));
        if shelf.has(frame, STRAND) {
            return Ok(());
        }
        shelf.write(frame, STRAND, &hold.to_bytes()).map_err(disk)?;
        let old = shelf.frames(STRAND).map_err(disk)?;
        old.iter().filter(|f| **f != frame).for_each(|f| shelf.remove(*f, STRAND));
        Ok(())
    }
}

/// The start is the same for both ways, and lies with the way forward.
fn home(line: Line, step: usize) -> Line {
    if step == 0 { Line { way: Way::Forward, ..line } } else { line }
}

fn disk(why: std::io::Error) -> CutoutFault {
    CutoutFault::Disk(why.to_string())
}
