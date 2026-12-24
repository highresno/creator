//! The big values: outlines, gradients, curves, text with styles, fonts and drawings. Each is ONE value, so a keyframe holds all of it.

mod curve;
mod drawing;
mod font;

pub use drawing::{BrushStroke, Drawing};
pub(crate) use font::tags_are_fine;
pub use font::{Font, FontAxis, Tags};

use crate::{ParamKey, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// An outline, or several that belong together.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub contours: Vec<Contour>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contour {
    pub closed: bool,
    pub points: Vec<PathPoint>,
}

/// A point and its two handles, which are counted from the point.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathPoint {
    pub at: [f64; 2],
    #[serde(default)]
    pub before: [f64; 2],
    #[serde(default)]
    pub after: [f64; 2],
    /// Soft edge at this point, when the outline is a mask.
    #[serde(default)]
    pub feather: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    /// Sorted by `at`, at least one.
    pub stops: Vec<Stop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    /// 0..1 along the gradient.
    pub at: f64,
    /// As `Value::Color`.
    pub color: [f64; 4],
}

/// Curves of the kind that change brightness: one for all, then red, green and blue. Points are sorted by x, 0..1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Curves {
    pub channels: [Vec<[f64; 2]>; 4],
}

/// Text and how each part of it looks. They change together, so they are one value.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyledText {
    pub text: String,
    /// One after the other; together exactly as long as the text. No runs = everything has the layer's own style.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<TextRun>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextRun {
    /// In bytes, always on a character border.
    pub length: usize,
    /// Only what differs from the layer's own style.
    pub style: BTreeMap<ParamKey, Value>,
}

fn part(a: f64, b: f64, amount: f64) -> f64 {
    a + (b - a) * amount
}

fn part2(a: [f64; 2], b: [f64; 2], amount: f64) -> [f64; 2] {
    let ([ax, ay], [bx, by]) = (a, b);
    [part(ax, bx, amount), part(ay, by, amount)]
}

impl Path {
    pub fn is_finite(&self) -> bool {
        let points = self.contours.iter().flat_map(|c| &c.points);
        points.flat_map(|p| [p.at, p.before, p.after, [p.feather, 0.0]]).flatten().all(f64::is_finite)
    }

    /// `None` when the two are not built alike. (Different numbers of points: `app_path` evens them out first.)
    pub fn mix(&self, other: &Self, amount: f64) -> Option<Self> {
        let alike = |(a, b): (&Contour, &Contour)| a.closed == b.closed && a.points.len() == b.points.len();
        if self.contours.len() != other.contours.len() || !self.contours.iter().zip(&other.contours).all(alike) {
            return None;
        }
        let point = |(a, b): (&PathPoint, &PathPoint)| PathPoint {
            at: part2(a.at, b.at, amount),
            before: part2(a.before, b.before, amount),
            after: part2(a.after, b.after, amount),
            feather: part(a.feather, b.feather, amount),
        };
        let contour = |(a, b): (&Contour, &Contour)| Contour {
            closed: a.closed,
            points: a.points.iter().zip(&b.points).map(point).collect(),
        };
        Some(Self { contours: self.contours.iter().zip(&other.contours).map(contour).collect() })
    }
}

impl Gradient {
    pub fn black_to_white() -> Self {
        let stop = |at, [r, g, b]: [f64; 3]| Stop { at, color: [r, g, b, 1.0] };
        Self { stops: vec![stop(0.0, [0.0; 3]), stop(1.0, [1.0; 3])] }
    }

    pub fn is_finite(&self) -> bool {
        !self.stops.is_empty() && self.stops.iter().all(|s| s.at.is_finite() && s.color.iter().all(|c| c.is_finite()))
    }

    pub fn mix(&self, other: &Self, amount: f64) -> Option<Self> {
        let stop = |(a, b): (&Stop, &Stop)| {
            let ([ar, ag, ab, aa], [br, bg, bb, ba]) = (a.color, b.color);
            let color = [part(ar, br, amount), part(ag, bg, amount), part(ab, bb, amount), part(aa, ba, amount)];
            Stop { at: part(a.at, b.at, amount), color }
        };
        (self.stops.len() == other.stops.len())
            .then(|| Self { stops: self.stops.iter().zip(&other.stops).map(stop).collect() })
    }
}

impl Curves {
    pub fn straight() -> Self {
        Self { channels: std::array::from_fn(|_| vec![[0.0, 0.0], [1.0, 1.0]]) }
    }

    pub fn is_finite(&self) -> bool {
        self.channels.iter().all(|c| !c.is_empty() && c.iter().flatten().all(|n| n.is_finite()))
    }

    pub fn mix(&self, other: &Self, amount: f64) -> Option<Self> {
        let mut out = self.clone();
        for (own, to) in out.channels.iter_mut().zip(&other.channels) {
            if own.len() != to.len() {
                return None;
            }
            own.iter_mut().zip(to).for_each(|(p, to)| *p = part2(*p, *to, amount));
        }
        Some(out)
    }
}

impl StyledText {
    pub fn plain(text: &str) -> Self {
        Self { text: text.to_owned(), runs: Vec::new() }
    }

    /// Other words that look the same: with one style all the way it stays, with several the layer's own is used.
    #[must_use]
    pub fn with_text(&self, text: &str) -> Self {
        match self.runs.as_slice() {
            _ if self.text == text => self.clone(),
            [one] => Self { text: text.to_owned(), runs: vec![TextRun { length: text.len(), ..one.clone() }] },
            _ => Self::plain(text),
        }
    }

    /// Well formed: the runs fit the text and every number in them is real.
    pub fn is_finite(&self) -> bool {
        let mut end = 0;
        let on_borders = self.runs.iter().all(|r| {
            end += r.length;
            self.text.is_char_boundary(end)
        });
        let whole = self.runs.is_empty() || end == self.text.len();
        on_borders && whole && self.runs.iter().flat_map(|r| r.style.values()).all(Value::is_finite)
    }
}

impl From<&str> for StyledText {
    fn from(text: &str) -> Self {
        Self::plain(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn paths_built_alike_mix_and_others_hold() {
        let line = |x: f64, n: usize| {
            let point = PathPoint { at: [x, 0.0], ..PathPoint::default() };
            Value::Path(Arc::new(Path { contours: vec![Contour { closed: true, points: vec![point; n] }] }))
        };
        assert_eq!(line(0.0, 3).mix(&line(10.0, 3), 0.5), line(5.0, 3));
        assert_eq!(line(0.0, 3).mix(&line(10.0, 4), 0.5), line(0.0, 3));
    }

    #[test]
    fn text_runs_must_cover_the_text_and_never_split_a_letter() {
        let run = |length| TextRun { length, style: BTreeMap::new() };
        let text = |runs| StyledText { text: "a\u{e9}".to_owned(), runs };
        assert!(text(vec![]).is_finite() && text(vec![run(1), run(2)]).is_finite());
        assert!(!text(vec![run(2), run(1)]).is_finite() && !text(vec![run(1)]).is_finite());
    }
}
