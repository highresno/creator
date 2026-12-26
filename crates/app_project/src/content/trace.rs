use app_geom::{Mat3, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How something flat in a film moves: where he has said it lies, and where it was found in between. Frames are counted
/// in the film's own rate and places in its pixels, so it is the same wherever the film is moved and however it is
/// trimmed. What is followed is drawn on the layer itself, as it lies in the frame `base`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    /// The frame it was drawn in. `None` = nothing is drawn yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<i64>,
    /// Frames he has put right by hand.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anchors: BTreeMap<i64, Pose>,
    /// What was found out about the others.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub found: BTreeMap<i64, FoundPose>,
    /// Four corners he has laid on it, as they lie in the frame `base`: top left, top right, bottom right, bottom left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<[Point; 4]>,
}

/// From the frame it was drawn in to another one: the rows of a matrix whose last number is 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Pose([f64; 8]);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundPose {
    pub at: Pose,
    /// How sure it is, 0 to 1. 0 = it was not seen, and it goes straight across.
    pub sure: f32,
}

impl From<Mat3> for Pose {
    fn from(matrix: Mat3) -> Self {
        let Mat3([[a, b, c], [d, e, f], [g, h, i]]) = matrix;
        Self([a, b, c, d, e, f, g, h].map(|n| n / i))
    }
}

impl From<Pose> for Mat3 {
    fn from(pose: Pose) -> Self {
        let [a, b, c, d, e, f, g, h] = pose.0;
        Self([[a, b, c], [d, e, f], [g, h, 1.0]])
    }
}

impl Trace {
    /// Where it is said or found to be in a frame. `None` = nobody has looked there yet.
    pub fn known(&self, frame: i64) -> Option<Mat3> {
        if self.base == Some(frame) {
            return Some(Mat3::IDENTITY);
        }
        let vouched = self.anchors.get(&frame).copied();
        vouched.or_else(|| self.found.get(&frame).map(|f| f.at)).map(Into::into)
    }

    /// The same for every frame: past what is known it lies still.
    pub fn pose(&self, frame: i64) -> Mat3 {
        self.known(frame).or_else(|| self.known(self.nearest(frame)?)).unwrap_or(Mat3::IDENTITY)
    }

    /// The nearest frame something is known about.
    pub fn nearest(&self, frame: i64) -> Option<i64> {
        fn beside<T>(of: &BTreeMap<i64, T>, frame: i64) -> impl Iterator<Item = i64> {
            let before = of.range(..=frame).next_back().map(|(f, _)| *f);
            before.into_iter().chain(of.range(frame..).next().map(|(f, _)| *f))
        }
        let all = self.base.into_iter().chain(beside(&self.anchors, frame)).chain(beside(&self.found, frame));
        all.min_by_key(|f| f.abs_diff(frame))
    }

    /// Frames he has vouched for, the one it was drawn in among them, from the first to the last.
    pub fn vouched(&self) -> Vec<i64> {
        let mut all: Vec<i64> = self.anchors.keys().copied().chain(self.base).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The first and the last frame something is known about.
    pub fn reach(&self) -> Option<[i64; 2]> {
        let ends = [self.vouched().first().copied(), self.vouched().last().copied()];
        let [first, last] = [ends[0]?, ends[1]?];
        let found = |f: Option<(&i64, &FoundPose)>, or: i64| f.map_or(or, |(f, _)| *f);
        Some([
            first.min(found(self.found.first_key_value(), first)),
            last.max(found(self.found.last_key_value(), last)),
        ])
    }

    /// Well formed: real numbers, and nothing squeezed flat.
    pub fn is_fine(&self) -> bool {
        let poses = self.anchors.values().chain(self.found.values().map(|f| &f.at));
        let is_whole = |p: &Pose| p.0.iter().all(|n| n.is_finite()) && Mat3::from(*p).inverse().is_some();
        let surface = self.surface.iter().flatten().flatten().all(|n| n.is_finite());
        surface && poses.into_iter().all(is_whole) && self.found.values().all(|f| f.sure.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_what_is_known_it_lies_still() {
        let at = |x: f64| Pose::from(Mat3::moved([x, 0.0]));
        let mut trace = Trace { base: Some(10), ..Trace::default() };
        trace.found.extend((11..=14).map(|f| (f, FoundPose { at: at((f - 10) as f64), sure: 1.0 })));
        trace.anchors.insert(13, at(30.0));
        let x = |frame| trace.pose(frame).point([0.0; 2])[0];
        assert_eq!([x(0), x(10), x(12), x(13), x(14), x(99)], [0.0, 0.0, 2.0, 30.0, 4.0, 4.0]);
        assert_eq!((trace.vouched(), trace.reach()), (vec![10, 13], Some([10, 14])));
        assert!(trace.is_fine() && trace.known(15).is_none());
        assert!(!Trace { surface: Some([[f64::NAN; 2]; 4]), ..trace }.is_fine());
    }
}
