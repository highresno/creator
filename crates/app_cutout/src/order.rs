//! What is to be cut out of which film, and which frame follows from which. Nothing here asks a model.

use crate::fault::CutoutFault;
use app_frames::{FileMark, KeyMaker};
use app_project::MediaItem;
use app_project::content::{HintStroke, Hints};
use app_time::Fps;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Raise it when the same thing would be found in another place than before, and all is made again.
const FOUND: u32 = 1;
/// The same for the edge alone.
const EDGE: u32 = 1;
/// The same for what is worked out again from a frame.
const RUN: u32 = 1;

/// How the edge is worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    /// People: hair, and what is blurred because it moves.
    Hair,
    /// Other things.
    Soft,
    /// Only as it was found.
    Sharp,
}

impl Edge {
    /// The choice `cutout_edge`.
    pub fn from_code(code: &str) -> Self {
        match code {
            "soft" => Self::Soft,
            "sharp" => Self::Sharp,
            _ => Self::Hair,
        }
    }
}

/// One cutout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub film: PathBuf,
    pub fps: Fps,
    /// Of the film, in pixels.
    pub size: [u32; 2],
    pub hints: Arc<Hints>,
    pub edge: Edge,
}

impl Order {
    /// `None` = there is nothing to go by: he has not painted yet, or it is not a film.
    pub fn new(film: &MediaItem, hints: &Arc<Hints>, edge: &str) -> Option<Self> {
        let is_film = film.scene.is_none() && film.facts.size.iter().all(|n| *n > 0);
        hints.start().filter(|_| is_film)?;
        Some(Self {
            film: PathBuf::from(&film.path),
            fps: film.facts.fps?,
            size: film.facts.size,
            hints: hints.clone(),
            edge: Edge::from_code(edge),
        })
    }

    /// Which file it is, as it lies on the disk now.
    pub(crate) fn mark(&self) -> Result<FileMark, CutoutFault> {
        FileMark::of_all(&app_media::files_of(&self.film)).map_err(|e| CutoutFault::Film(e.to_string()))
    }

    /// Tells one from another without asking the disk.
    pub(crate) fn name(&self) -> String {
        let maker = KeyMaker::new("cutout order", 1).text(&self.film.to_string_lossy()).whole(self.edge as i64);
        let maker = with_strokes(maker, &self.hints.strokes);
        let runs = self.hints.runs.iter().fold(maker, |maker, run| {
            let maker = maker.whole(run.frame).whole(run.first.unwrap_or(-1)).whole(run.last.unwrap_or(-1));
            with_strokes(maker.whole(run.strokes as i64), &run.fixed)
        });
        runs.done()
    }
}

fn with_strokes<'a>(maker: KeyMaker, strokes: impl IntoIterator<Item = &'a Arc<HintStroke>>) -> KeyMaker {
    strokes.into_iter().fold(maker, |maker, stroke| {
        let maker = maker.whole(stroke.frame).whole(i64::from(stroke.out)).number(stroke.size);
        let maker = maker.whole(stroke.points.len() as i64);
        stroke.points.iter().fold(maker, |maker, [x, y]| maker.number(*x).number(*y))
    })
}

/// Which way in time something is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Way {
    Forward,
    Back,
}

/// The names of the shelves a frame lies on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Keys {
    pub found: String,
    pub edge: String,
}

/// What is followed from one frame in one direction. The frames in it are counted from there: steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Line {
    /// 0 is what is followed from where he painted first; the others are what was worked out again.
    pub chain: usize,
    pub way: Way,
}

/// What a line begins with when it is not what he painted alone.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seed {
    /// Where the same frame was found before.
    pub before: (Line, usize),
    /// What he has painted on that frame since. None: it begins with what was found.
    pub asks: Vec<Arc<HintStroke>>,
    /// What he has put right by hand.
    pub fixed: Vec<Arc<HintStroke>>,
}

/// From one frame it is followed both ways. A frame hangs on what he painted there and between, and on nothing past it:
/// a correction changes only what comes after it, on its own side.
#[derive(Debug, Clone, PartialEq)]
struct Chain {
    start: i64,
    /// `None` = what he painted himself.
    seed: Option<Seed>,
    /// First and last of the frames it is shown on.
    reach: [Option<i64>; 2],
    /// For each way the steps from the start where he has painted, and the names of what is made from there on.
    parts: [Vec<(usize, Keys)>; 2],
}

/// Which frame follows from which, and what it is called on the disk.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    /// Never empty. The last one that reaches a frame is the one that is shown there.
    chains: Vec<Chain>,
}

impl Plan {
    pub fn new(order: &Order, mark: &FileMark) -> Option<Self> {
        let (start, strokes) = (order.hints.start()?, order.hints.base());
        let parts = [Way::Forward, Way::Back].map(|way| {
            let step = |frame: i64| step_of(start, way, frame);
            let mut steps: Vec<usize> = strokes.iter().filter_map(|s| step(s.frame)).collect();
            steps.sort_unstable();
            steps.dedup();
            let named = |upto: usize| {
                let maker = KeyMaker::new("cutout found", FOUND).file(mark).whole(way as i64);
                let maker = maker.number(order.fps.per_second());
                let before = strokes.iter().filter(|s| step(s.frame).is_some_and(|step| step <= upto));
                (upto, keys(with_strokes(maker, before).done(), order.edge))
            };
            steps.into_iter().map(named).collect()
        });
        let mut plan = Self { chains: vec![Chain { start, seed: None, reach: [None; 2], parts }] };
        for (n, run) in order.hints.runs.iter().enumerate() {
            let own = order.hints.painted_for(n).iter().filter(|s| s.frame == run.frame).cloned().collect();
            let Some(seed) = plan.seed_at(run.frame, own, &run.fixed, strokes) else { continue };
            let Some((_, before)) = plan.part(seed.before.0, seed.before.1) else { continue };
            let parts = [Way::Forward, Way::Back].map(|way| {
                let maker = KeyMaker::new("cutout run", RUN).text(&before.found).whole(run.frame).whole(way as i64);
                let maker = with_strokes(maker.whole(seed.asks.len() as i64), &seed.asks);
                vec![(0, keys(with_strokes(maker, &seed.fixed).done(), order.edge))]
            });
            plan.chains.push(Chain { start: run.frame, seed: Some(seed), reach: [run.first, run.last], parts });
        }
        Some(plan)
    }

    /// What a line begins with at this frame, when these are worked out already. `base` = what the first one is made of.
    fn seed_at(
        &self,
        frame: i64,
        own: Vec<Arc<HintStroke>>,
        fixed: &[Arc<HintStroke>],
        base: &[Arc<HintStroke>],
    ) -> Option<Seed> {
        let before @ (line, step) = self.place(frame);
        let fixed = fixed.to_vec();
        // Something begins on this very frame already: then it is asked about all that he has painted there, at once.
        if let Some(seed) = self.chains.get(line.chain)?.seed.as_ref().filter(|_| step == 0) {
            let asks = seed.asks.iter().cloned().chain(own).collect();
            return Some(Seed { before: seed.before, asks, fixed });
        }
        let there = base.iter().filter(|s| line.chain == 0 && !own.is_empty() && s.frame == frame).cloned();
        let asks = there.chain(own.iter().cloned()).collect();
        Some(Seed { before, asks, fixed })
    }

    /// For a film that can not be found: nothing is made of it.
    pub fn nowhere(order: &Order) -> Self {
        let (start, parts) = (order.hints.start().unwrap_or_default(), [Vec::new(), Vec::new()]);
        Self { chains: vec![Chain { start, seed: None, reach: [None; 2], parts }] }
    }

    /// Which line a frame is shown from, and where on it.
    pub fn place(&self, frame: i64) -> (Line, usize) {
        let reaches = |c: &Chain| {
            let [first, last] = c.reach;
            first.is_none_or(|first| first <= frame) && last.is_none_or(|last| frame <= last)
        };
        let chain = self.chains.iter().rposition(reaches).unwrap_or(0);
        let start = self.start(chain);
        let way = if frame < start { Way::Back } else { Way::Forward };
        (Line { chain, way }, frame.abs_diff(start) as usize)
    }

    fn start(&self, chain: usize) -> i64 {
        self.chains.get(chain).map_or(0, |c| c.start)
    }

    pub fn frame(&self, line: Line, step: usize) -> i64 {
        let start = self.start(line.chain);
        if line.way == Way::Back { start - step as i64 } else { start + step as i64 }
    }

    pub fn seed(&self, line: Line) -> Option<&Seed> {
        self.chains.get(line.chain)?.seed.as_ref()
    }

    fn parts(&self, line: Line) -> &[(usize, Keys)] {
        self.chains.get(line.chain).map_or(&[], |chain| &chain.parts[line.way as usize])
    }

    /// The steps where he has painted.
    pub fn painted(&self, line: Line) -> Vec<usize> {
        self.parts(line).iter().map(|(step, _)| *step).collect()
    }

    /// The names for this step, and the step they begin with.
    pub fn part(&self, line: Line, step: usize) -> Option<(usize, &Keys)> {
        self.parts(line).iter().rev().find(|(from, _)| *from <= step).map(|(from, keys)| (*from, keys))
    }

    pub fn keys(&self, frame: i64) -> Option<&Keys> {
        let (line, step) = self.place(frame);
        self.part(line, step).map(|(_, keys)| keys)
    }

    pub fn all_keys(&self) -> impl Iterator<Item = &Keys> {
        self.chains.iter().flat_map(|chain| &chain.parts).flatten().map(|(_, keys)| keys)
    }

    /// Every line these frames are shown from, and the last step of each that is still to be made. First the one he looks
    /// at, then what he asked for last.
    pub fn work(&self, [first, last]: [i64; 2], near: i64, is_made: impl Fn(i64) -> bool) -> Vec<(Line, usize)> {
        let mut out: BTreeMap<Line, usize> = BTreeMap::new();
        for frame in (first..=last).filter(|frame| !is_made(*frame)) {
            let (line, step) = self.place(frame);
            let end = out.entry(line).or_default();
            *end = (*end).max(step);
        }
        let mut out: Vec<_> = out.into_iter().collect();
        let near = self.place(near).0;
        out.sort_by_key(|(line, _)| (*line != near, std::cmp::Reverse(line.chain), line.way));
        out
    }
}

fn keys(found: String, edge: Edge) -> Keys {
    let edge = KeyMaker::new("cutout edge", EDGE).text(&found).whole(edge as i64).done();
    Keys { found, edge }
}

/// `None` = it lies on the other side. The start itself is on both.
fn step_of(start: i64, way: Way, frame: i64) -> Option<usize> {
    let step = if way == Way::Back { start - frame } else { frame - start };
    usize::try_from(step).ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use app_project::content::HintWay;

    pub fn stroke(frame: i64, out: bool, points: &[[f64; 2]]) -> Arc<HintStroke> {
        Arc::new(HintStroke { frame, out, size: 20.0, points: points.to_vec() })
    }

    pub fn order(film: &std::path::Path, strokes: Vec<Arc<HintStroke>>, edge: Edge) -> Order {
        let fps = Fps::new(25, 1).unwrap();
        Order {
            film: film.to_owned(),
            fps,
            size: [960, 540],
            hints: Hints { strokes, ..Hints::default() }.into(),
            edge,
        }
    }

    #[test]
    fn a_correction_changes_only_what_comes_after_it() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mark = FileMark::of(file.path()).unwrap();
        let plan = |strokes, edge| Plan::new(&order(file.path(), strokes, edge), &mark).unwrap();
        let first = stroke(50, false, &[[1.0, 2.0]]);
        let before = plan(vec![first.clone()], Edge::Hair);
        let after = plan(vec![first.clone(), stroke(60, true, &[[9.0, 9.0]])], Edge::Hair);
        for (frame, is_same) in [(0, true), (49, true), (50, true), (59, true), (60, false), (90, false)] {
            assert_eq!(before.keys(frame) == after.keys(frame), is_same, "{frame}");
        }
        // Earlier than the first one: it is followed back from the first, and changes what is before itself.
        let early = plan(vec![first.clone(), stroke(40, false, &[[9.0, 9.0]])], Edge::Hair);
        for (frame, is_same) in [(39, false), (40, false), (41, true), (70, true)] {
            assert_eq!(before.keys(frame) == early.keys(frame), is_same, "{frame}");
        }
        let [back, forward] = [Way::Back, Way::Forward].map(|way| Line { chain: 0, way });
        assert_eq!((early.painted(back), early.painted(forward)), (vec![0, 10], vec![0]));
        assert_eq!((early.place(38), early.frame(back, 12)), ((back, 12), 38));
        // Another edge does not make it look for the thing again.
        let sharp = plan(vec![first], Edge::Sharp);
        let (a, b) = (before.keys(70).unwrap(), sharp.keys(70).unwrap());
        assert!(a.found == b.found && a.edge != b.edge);
    }

    #[test]
    fn what_he_painted_out_first_is_not_where_it_begins() {
        let strokes = vec![stroke(5, true, &[[0.0, 0.0]]), stroke(9, false, &[[0.0, 0.0]])];
        assert_eq!(Hints { strokes, ..Hints::default() }.start(), Some(9));
        assert_eq!(Hints { strokes: vec![stroke(5, true, &[[0.0, 0.0]])], ..Hints::default() }.start(), None);
    }

    fn plan_of(hints: &Hints, file: &std::path::Path) -> Plan {
        let order = Order { hints: hints.clone().into(), ..order(file, vec![], Edge::Hair) };
        Plan::new(&order, &FileMark::of(file).unwrap()).unwrap()
    }

    fn changed(before: &Plan, after: &Plan, frames: std::ops::Range<i64>) -> Vec<i64> {
        frames.filter(|frame| before.keys(*frame) != after.keys(*frame)).collect()
    }

    #[test]
    fn working_out_again_changes_nothing_past_its_reach_and_begins_from_what_was_there() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let at = |frame| HintStroke::clone(&stroke(frame, false, &[[1.0, frame as f64]]));
        let mut hints = Hints::default();
        [50, 80].into_iter().for_each(|frame| hints.paint(at(frame), vec![]));
        let first = plan_of(&hints, file.path());
        hints.run(80, HintWay::Back, vec![]);
        let back = plan_of(&hints, file.path());
        assert_eq!(changed(&first, &back, 0..200), (51..=80).collect::<Vec<_>>());
        let line = |chain, way| Line { chain, way };
        assert_eq!((back.place(70), back.place(80)), ((line(1, Way::Back), 10), (line(1, Way::Forward), 0)));
        assert_eq!(back.seed(line(1, Way::Back)).unwrap().before, (line(0, Way::Forward), 30));
        // A stroke in what was worked out again begins from that.
        hints.paint(at(70), vec![]);
        let painted = plan_of(&hints, file.path());
        assert_eq!(changed(&back, &painted, 0..200), (70..80).collect::<Vec<_>>());
        assert_eq!(painted.seed(line(2, Way::Forward)).unwrap().before, (line(1, Way::Back), 10));
        // The other way from the same frame begins the same, with all he has painted there.
        hints.run(70, HintWay::Back, vec![]);
        let both = plan_of(&hints, file.path());
        assert_eq!(both.seed(line(3, Way::Back)), painted.seed(line(2, Way::Forward)));
        assert_eq!(changed(&painted, &both, 0..200), (51..70).collect::<Vec<_>>());
        // Put right by hand it begins another way.
        hints.run(70, HintWay::Back, vec![stroke(70, true, &[[5.0, 5.0]])]);
        assert_eq!(changed(&both, &plan_of(&hints, file.path()), 0..200), (51..=70).collect::<Vec<_>>());
    }

    #[test]
    fn what_he_looks_at_is_made_first_and_only_what_is_shown() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut hints = Hints::default();
        hints.paint(HintStroke::clone(&stroke(50, false, &[[1.0, 1.0]])), vec![]);
        hints.run(70, HintWay::Forward, vec![]);
        let plan = plan_of(&hints, file.path());
        let line = |chain, way| Line { chain, way };
        let all = [(line(0, Way::Back), 10), (line(1, Way::Forward), 20), (line(0, Way::Forward), 19)];
        assert_eq!(plan.work([40, 90], 45, |_| false), all);
        assert_eq!(plan.work([40, 90], 75, |frame| frame != 77), [(line(1, Way::Forward), 7)]);
    }
}
