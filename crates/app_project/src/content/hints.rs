use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Where he has painted, roughly, on what is to be cut out of a film. The rest is found and followed from it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hints {
    /// In the order they were made. Never changed after that, so copies and undo share them.
    #[serde(default)]
    pub strokes: Vec<Arc<HintStroke>>,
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

impl Hints {
    /// The frame all the others are followed from: where he painted first.
    pub fn start(&self) -> Option<i64> {
        self.strokes.iter().find(|s| !s.out).map(|s| s.frame)
    }

    /// Well formed: real numbers, and no stroke without a point.
    pub fn is_fine(&self) -> bool {
        self.strokes.iter().all(|s| {
            let is_real = s.points.iter().flatten().all(|v| v.is_finite());
            s.frame >= 0 && s.size.is_finite() && s.size > 0.0 && !s.points.is_empty() && is_real
        })
    }
}
