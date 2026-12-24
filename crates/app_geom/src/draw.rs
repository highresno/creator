//! What text, shapes and paint hand to the engine: outlines with ink, bottom first. One type for all three, so they are
//! drawn by one function.

use crate::Point;
use kurbo::{Affine, BezPath, Rect};
use std::sync::Arc;

/// One outline, filled or stroked. Overlapping parts count once (non-zero winding).
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub outline: Arc<BezPath>,
    pub mark: Mark,
    pub ink: Ink,
    /// 0..1, on top of what the ink has.
    pub opacity: f64,
    /// From the outline to the layer. A pen is in the outline's pixels, so it is stretched too.
    pub place: Affine,
    /// How soft, in pixels of the layer. The blur is gaussian; its sigma is half of this.
    pub blur: f64,
    /// Nothing is seen outside it. In pixels of the layer.
    pub clip: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Fill,
    Stroke(Pen),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    pub width: f64,
    pub side: Side,
    pub join: Join,
    pub cap: Cap,
    /// A sharp corner longer than this many half widths is cut off.
    pub miter_limit: f64,
    /// Length and gap.
    pub dash: Option<[f64; 2]>,
    pub dash_shift: f64,
}

/// Where the pen goes along a closed outline. An open one has no inside: the pen is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Center,
    Inside,
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

/// Colours are as shown on screen: red, green, blue, alpha. Places are in the outline's pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum Ink {
    Color([f64; 4]),
    Linear { from: Point, to: Point, stops: Arc<[InkStop]> },
    Radial { center: Point, radius: f64, stops: Arc<[InkStop]> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InkStop {
    /// 0..1.
    pub at: f64,
    pub color: [f64; 4],
}

impl Side {
    /// From the code name of the choice. The same names for shapes and text.
    pub fn from_code(code: &str) -> Self {
        match code {
            "inside" => Self::Inside,
            "outside" => Self::Outside,
            _ => Self::Center,
        }
    }
}

impl Join {
    pub fn from_code(code: &str) -> Self {
        match code {
            "round" => Self::Round,
            "bevel" => Self::Bevel,
            _ => Self::Miter,
        }
    }
}

impl Cap {
    pub fn from_code(code: &str) -> Self {
        match code {
            "round" => Self::Round,
            "square" => Self::Square,
            _ => Self::Butt,
        }
    }
}
