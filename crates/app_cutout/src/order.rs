//! What is to be cut out of which film, and which frame follows from which. Nothing here asks a model.

use crate::fault::CutoutFault;
use app_frames::{FileMark, KeyMaker};
use app_project::MediaItem;
use app_project::content::{HintStroke, Hints};
use app_time::Fps;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// Raise it when the same thing would be found in another place than before, and all is made again.
const FOUND: u32 = 1;
/// The same for the edge alone.
const EDGE: u32 = 1;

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
        self.hints.strokes.iter().fold(maker, |maker, stroke| with_stroke(maker, stroke)).done()
    }
}

fn with_stroke(maker: KeyMaker, stroke: &HintStroke) -> KeyMaker {
    let maker = maker.whole(stroke.frame).whole(i64::from(stroke.out)).number(stroke.size);
    let maker = maker.whole(stroke.points.len() as i64);
    stroke.points.iter().fold(maker, |maker, [x, y]| maker.number(*x).number(*y))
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

/// From where he painted first it is followed both ways. A frame hangs on what he painted there and between, and on
/// nothing past it: a correction changes only what comes after it, on its own side.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    pub start: i64,
    /// For each way the steps from the start where he has painted, and the names of what is made from there on.
    parts: [Vec<(usize, Keys)>; 2],
}

impl Plan {
    pub fn new(order: &Order, mark: &FileMark) -> Option<Self> {
        let start = order.hints.start()?;
        let parts = [Way::Forward, Way::Back].map(|way| {
            let step = |frame: i64| step_of(start, way, frame);
            let mut steps: Vec<usize> = order.hints.strokes.iter().filter_map(|s| step(s.frame)).collect();
            steps.sort_unstable();
            steps.dedup();
            let named = |upto: usize| {
                let maker = KeyMaker::new("cutout found", FOUND).file(mark).whole(way as i64);
                let maker = maker.number(order.fps.per_second());
                let count = order.hints.strokes.iter().filter(|s| step(s.frame).is_some_and(|step| step <= upto));
                let found = count.fold(maker, |maker, stroke| with_stroke(maker, stroke)).done();
                let edge = KeyMaker::new("cutout edge", EDGE).text(&found).whole(order.edge as i64).done();
                (upto, Keys { found, edge })
            };
            steps.into_iter().map(named).collect()
        });
        Some(Self { start, parts })
    }

    /// For a film that can not be found: nothing is made of it.
    pub fn nowhere(order: &Order) -> Self {
        Self { start: order.hints.start().unwrap_or_default(), parts: [Vec::new(), Vec::new()] }
    }

    pub fn place(&self, frame: i64) -> (Way, usize) {
        let way = if frame < self.start { Way::Back } else { Way::Forward };
        (way, frame.abs_diff(self.start) as usize)
    }

    pub fn frame(&self, way: Way, step: usize) -> i64 {
        if way == Way::Back { self.start - step as i64 } else { self.start + step as i64 }
    }

    /// The steps where he has painted.
    pub fn painted(&self, way: Way) -> Vec<usize> {
        self.parts[way as usize].iter().map(|(step, _)| *step).collect()
    }

    /// The names for this step, and the step they begin with.
    pub fn part(&self, way: Way, step: usize) -> Option<(usize, &Keys)> {
        self.parts[way as usize].iter().rev().find(|(from, _)| *from <= step).map(|(from, keys)| (*from, keys))
    }

    pub fn keys(&self, frame: i64) -> Option<&Keys> {
        let (way, step) = self.place(frame);
        self.part(way, step).map(|(_, keys)| keys)
    }

    pub fn all_keys(&self) -> impl Iterator<Item = &Keys> {
        self.parts.iter().flatten().map(|(_, keys)| keys)
    }
}

/// `None` = it lies on the other side. The start itself is on both.
fn step_of(start: i64, way: Way, frame: i64) -> Option<usize> {
    let step = if way == Way::Back { start - frame } else { frame - start };
    usize::try_from(step).ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn stroke(frame: i64, out: bool, points: &[[f64; 2]]) -> Arc<HintStroke> {
        Arc::new(HintStroke { frame, out, size: 20.0, points: points.to_vec() })
    }

    pub fn order(film: &std::path::Path, strokes: Vec<Arc<HintStroke>>, edge: Edge) -> Order {
        let fps = Fps::new(25, 1).unwrap();
        Order { film: film.to_owned(), fps, size: [960, 540], hints: Hints { strokes }.into(), edge }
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
        assert_eq!((early.painted(Way::Back), early.painted(Way::Forward)), (vec![0, 10], vec![0]));
        assert_eq!((early.place(38), early.frame(Way::Back, 12)), ((Way::Back, 12), 38));
        // Another edge does not make it look for the thing again.
        let sharp = plan(vec![first], Edge::Sharp);
        let (a, b) = (before.keys(70).unwrap(), sharp.keys(70).unwrap());
        assert!(a.found == b.found && a.edge != b.edge);
    }

    #[test]
    fn what_he_painted_out_first_is_not_where_it_begins() {
        let strokes = vec![stroke(5, true, &[[0.0, 0.0]]), stroke(9, false, &[[0.0, 0.0]])];
        assert_eq!(Hints { strokes }.start(), Some(9));
        assert_eq!(Hints { strokes: vec![stroke(5, true, &[[0.0, 0.0]])] }.start(), None);
    }
}
