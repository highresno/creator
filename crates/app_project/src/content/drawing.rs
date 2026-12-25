use app_geom::Mat3;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// What is painted with the brush: strokes in the order they were made. One value, so a keyframe holds a whole drawing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawing {
    /// A stroke is never changed after it is made, so drawings, copies and undo share it.
    #[serde(default)]
    pub strokes: Vec<Arc<BrushStroke>>,
}

/// One movement of the brush or the eraser. Data, never pixels: sharp at any size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrushStroke {
    /// Takes away instead of painting.
    #[serde(default)]
    pub erase: bool,
    /// Across, in pixels of what it is painted on.
    pub size: f64,
    /// 1 = a sharp edge, 0 = soft all the way in.
    pub hardness: f64,
    /// Of the stroke as a whole, however often it crosses itself.
    pub opacity: f64,
    /// Of each dab: below 1 they build up.
    pub flow: f64,
    /// As `Value::Color`.
    pub color: [f64; 4],
    /// x, y and pressure (0..1).
    pub points: Vec<[f64; 3]>,
}

impl Drawing {
    /// The same strokes somewhere else.
    #[must_use]
    pub fn moved(&self, shift: &Mat3) -> Self {
        let place = |[x, y, pressure]: &[f64; 3]| {
            let [x, y] = shift.point([*x, *y]);
            [x, y, *pressure]
        };
        let moved = |s: &BrushStroke| BrushStroke { points: s.points.iter().map(place).collect(), ..s.clone() };
        Self { strokes: self.strokes.iter().map(|s| Arc::new(moved(s))).collect() }
    }

    /// Well formed: real numbers, shares inside 0..1 and no stroke without a point.
    pub fn is_finite(&self) -> bool {
        self.strokes.iter().all(|s| s.is_fine())
    }
}

impl BrushStroke {
    fn is_fine(&self) -> bool {
        let share = |n: &f64| (0.0..=1.0).contains(n);
        let shares = [self.hardness, self.opacity, self.flow];
        self.size.is_finite()
            && self.size > 0.0
            && shares.iter().all(share)
            && self.color.iter().all(|c| c.is_finite())
            && !self.points.is_empty()
            && self.points.iter().all(|[x, y, p]| x.is_finite() && y.is_finite() && share(p))
    }
}
