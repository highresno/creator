use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Where he has painted, roughly, on what is to be cut out of a film. The rest is found and followed from it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hints {
    /// In the order they were made. Never changed after that, so copies and undo share them.
    #[serde(default)]
    pub strokes: Vec<Arc<HintStroke>>,
    /// Where a part of the film was to be worked out again, in the order he asked for it. The last one that covers a
    /// frame is the one that counts there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Arc<HintRun>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HintStroke {
    /// The picture of the film he painted on, counted in the film's own rate. It is the same wherever the layer is
    /// moved and however it is trimmed.
    pub frame: i64,
    /// This is not a part of it.
    #[serde(default)]
    pub out: bool,
    /// Across, in pixels of the film.
    pub size: f64,
    /// In pixels of the film.
    pub points: Vec<[f64; 2]>,
}

/// It is followed anew from one frame, as what was cut out there looked then, and nothing outside its reach changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HintRun {
    /// Where it begins.
    pub frame: i64,
    /// The first and the last frame it changes. `None` = as far as the film goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<i64>,
    /// So many strokes were there before it. Those after, until the next run, are what he painted for it.
    pub strokes: usize,
    /// What he had put right by hand in that frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed: Vec<Arc<HintStroke>>,
}

/// Which way in time something is worked out again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintWay {
    Forward,
    Back,
}

impl HintRun {
    pub fn covers(&self, frame: i64) -> bool {
        self.first.is_none_or(|first| first <= frame) && self.last.is_none_or(|last| frame <= last)
    }
}

impl Hints {
    /// The strokes from before anything was worked out again.
    pub fn base(&self) -> &[Arc<HintStroke>] {
        self.runs.first().and_then(|run| self.strokes.get(..run.strokes)).unwrap_or(&self.strokes)
    }

    /// What he painted for this run.
    pub fn painted_for(&self, run: usize) -> &[Arc<HintStroke>] {
        let Some(from) = self.runs.get(run).map(|r| r.strokes) else { return &[] };
        let to = self.runs.get(run + 1).map_or(self.strokes.len(), |next| next.strokes);
        self.strokes.get(from..to).unwrap_or(&[])
    }

    /// The frame all the others are followed from: where he painted first.
    pub fn start(&self) -> Option<i64> {
        self.base().iter().find(|s| !s.out).map(|s| s.frame)
    }

    /// The frames something begins at, and whether he has painted there.
    pub fn marks(&self) -> BTreeMap<i64, bool> {
        let runs = self.runs.iter().map(|run| (run.frame, false));
        runs.chain(self.strokes.iter().map(|stroke| (stroke.frame, true))).collect()
    }

    /// What would change if it was worked out again from here. `None` = as far as the film goes. It stops before the
    /// nearest frame where something else begins.
    pub fn reach(&self, frame: i64, way: HintWay) -> [Option<i64>; 2] {
        let marks = self.marks();
        match way {
            HintWay::Forward => [Some(frame), marks.range(frame + 1..).next().map(|(at, _)| at - 1)],
            HintWay::Back => [marks.range(..frame).next_back().map(|(at, _)| at + 1), Some(frame)],
        }
    }

    /// To be worked out again from here. `false` = that is what was done last.
    pub fn run(&mut self, frame: i64, way: HintWay, fixed: Vec<Arc<HintStroke>>) -> bool {
        let reach = self.reach(frame, way);
        self.begin(frame, reach, fixed)
    }

    /// He has painted. The first times all that comes after it follows. Once something was worked out again, or put right
    /// by hand here, only what lies between this frame and the next where something begins does.
    pub fn paint(&mut self, stroke: HintStroke, fixed: Vec<Arc<HintStroke>>) {
        if let Some(start) = self.start().filter(|_| !self.runs.is_empty() || !fixed.is_empty()) {
            let frame = stroke.frame;
            let [mut first, mut last] = [Some(frame); 2];
            if frame <= start {
                first = self.reach(frame, HintWay::Back)[0];
            }
            if frame >= start {
                last = self.reach(frame, HintWay::Forward)[1];
            }
            self.begin(frame, [first, last], fixed);
        }
        self.strokes.push(Arc::new(stroke));
    }

    fn begin(&mut self, frame: i64, [first, last]: [Option<i64>; 2], fixed: Vec<Arc<HintStroke>>) -> bool {
        // More of the same is one run, however many times he paints for it.
        if let Some(run) = self.runs.last_mut().filter(|r| (r.frame, r.first, r.last) == (frame, first, last)) {
            let is_new = run.fixed != fixed;
            if is_new {
                Arc::make_mut(run).fixed = fixed;
            }
            return is_new;
        }
        self.runs.push(Arc::new(HintRun { frame, first, last, strokes: self.strokes.len(), fixed }));
        true
    }

    /// Well formed: real numbers, no stroke without a point, and no run that begins outside its reach.
    pub fn is_fine(&self) -> bool {
        let is_fine = |s: &Arc<HintStroke>| {
            let is_real = s.points.iter().flatten().all(|v| v.is_finite());
            s.frame >= 0 && s.size.is_finite() && s.size > 0.0 && !s.points.is_empty() && is_real
        };
        let runs = self.runs.iter().all(|run| run.frame >= 0 && run.covers(run.frame) && run.fixed.iter().all(is_fine));
        let counts = self.runs.iter().map(|run| run.strokes).chain([self.strokes.len()]);
        let has_start = self.runs.is_empty() || self.start().is_some();
        self.strokes.iter().all(is_fine) && runs && counts.is_sorted() && has_start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(frame: i64) -> HintStroke {
        HintStroke { frame, out: false, size: 9.0, points: vec![[1.0, 1.0]] }
    }

    fn reaches(hints: &Hints) -> Vec<(i64, Option<i64>, Option<i64>)> {
        hints.runs.iter().map(|r| (r.frame, r.first, r.last)).collect()
    }

    #[test]
    fn it_is_worked_out_again_up_to_the_nearest_mark_and_the_rest_is_left_alone() {
        let mut hints = Hints::default();
        [50, 80].into_iter().for_each(|frame| hints.paint(stroke(frame), vec![]));
        assert!(hints.runs.is_empty(), "as long as he only paints it is one line from the first");
        assert!(hints.run(80, HintWay::Back, vec![]) && !hints.run(80, HintWay::Back, vec![]));
        assert!(hints.run(65, HintWay::Forward, vec![]));
        assert_eq!(reaches(&hints), [(80, Some(51), Some(80)), (65, Some(65), Some(79))]);
        // What he paints from now on is worked out away from the first stroke, and stops at the next mark.
        hints.paint(stroke(60), vec![]);
        hints.paint(stroke(60), vec![]);
        hints.paint(stroke(90), vec![]);
        hints.paint(stroke(40), vec![]);
        assert_eq!(reaches(&hints)[2..], [(60, Some(60), Some(64)), (90, Some(90), None), (40, None, Some(40))]);
        assert_eq!((hints.painted_for(2).len(), hints.painted_for(0).len(), hints.base().len()), (2, 0, 2));
        let marks: Vec<_> = hints.marks().into_iter().collect();
        assert_eq!(marks, [(40, true), (50, true), (60, true), (65, false), (80, true), (90, true)]);
        assert!(hints.is_fine() && hints.start() == Some(50));
        let written = serde_json::to_string(&hints).unwrap();
        assert_eq!(serde_json::from_str::<Hints>(&written).unwrap(), hints);
    }

    #[test]
    fn what_he_has_put_right_by_hand_is_where_a_stroke_begins_from() {
        let mut hints = Hints::default();
        hints.paint(stroke(5), vec![]);
        hints.paint(stroke(9), vec![stroke(9).into()]);
        assert_eq!(reaches(&hints), [(9, Some(9), None)]);
        assert_eq!(hints.runs[0].fixed.len(), 1);
        hints.runs.clear();
        assert!(!serde_json::to_string(&hints).unwrap().contains("runs"), "as it was written before");
        hints.runs.push(HintRun { frame: 9, first: Some(10), last: None, strokes: 1, fixed: vec![] }.into());
        assert!(!hints.is_fine());
    }
}
