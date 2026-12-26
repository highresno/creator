//! How his brush and his eraser are set. Each remembers its own; the colour is the brush's.

use crate::{App, Shelf, ViewTool};
use app_project::schema::{ParamSpec, Unit};
use serde::{Deserialize, Serialize};

/// Across, in pixels of the comp.
const SIZES: [f64; 2] = [1.0, 2000.0];
const PERCENT: [f64; 2] = [0.0, 100.0];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brush {
    /// In pixels of the comp. The rest in percent.
    pub size: f64,
    pub hardness: f64,
    pub opacity: f64,
    pub flow: f64,
    pub smoothing: f64,
}

impl Default for Brush {
    fn default() -> Self {
        Self { size: 24.0, hardness: 100.0, opacity: 100.0, flow: 100.0, smoothing: 20.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brushes {
    pub color: [f64; 4],
    pub brush: Brush,
    pub eraser: Brush,
    /// Only its size counts.
    pub cutout: Brush,
}

impl Default for Brushes {
    fn default() -> Self {
        let brush = Brush::default();
        Self { color: [1.0; 4], brush, eraser: Brush { size: 60.0, ..brush }, cutout: Brush { size: 40.0, ..brush } }
    }
}

/// One of the numbers of a brush.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushPart {
    Size,
    Hardness,
    Opacity,
    Flow,
    Smoothing,
}

impl BrushPart {
    pub const ALL: [Self; 5] = [Self::Size, Self::Hardness, Self::Opacity, Self::Flow, Self::Smoothing];

    /// Its words are under `brush.` and this.
    pub fn code(self) -> &'static str {
        match self {
            Self::Size => "size",
            Self::Hardness => "hardness",
            Self::Opacity => "opacity",
            Self::Flow => "flow",
            Self::Smoothing => "smoothing",
        }
    }

    /// Whether it counts for this tool.
    pub fn is_for(self, tool: ViewTool) -> bool {
        tool != ViewTool::Cutout || self == Self::Size
    }

    pub fn spec(self) -> ParamSpec {
        let number = ParamSpec::number(self.code(), 0.0).not_keyable();
        match self {
            Self::Size => number.at_least(SIZES[0]).unit(Unit::Pixels).feel(1.0, 10.0, 0),
            _ => number.range(PERCENT[0], PERCENT[1]).unit(Unit::Percent).feel(0.5, 5.0, 0),
        }
    }

    pub fn of(self, brush: &Brush) -> f64 {
        match self {
            Self::Size => brush.size,
            Self::Hardness => brush.hardness,
            Self::Opacity => brush.opacity,
            Self::Flow => brush.flow,
            Self::Smoothing => brush.smoothing,
        }
    }

    pub fn set(self, brush: &mut Brush, to: f64) {
        let slot = match self {
            Self::Size => &mut brush.size,
            Self::Hardness => &mut brush.hardness,
            Self::Opacity => &mut brush.opacity,
            Self::Flow => &mut brush.flow,
            Self::Smoothing => &mut brush.smoothing,
        };
        let [least, most] = if self == Self::Size { SIZES } else { PERCENT };
        *slot = if to.is_finite() { to.clamp(least, most) } else { *slot };
    }
}

impl Brushes {
    pub fn of(&self, tool: ViewTool) -> &Brush {
        match tool {
            ViewTool::Eraser => &self.eraser,
            ViewTool::Cutout => &self.cutout,
            _ => &self.brush,
        }
    }

    /// Read from a file, it may be anything.
    #[must_use]
    pub(crate) fn sound(self) -> Self {
        let whole = |from: Brush, usual: Brush| {
            let mut brush = usual;
            BrushPart::ALL.iter().for_each(|p| p.set(&mut brush, p.of(&from)));
            brush
        };
        let usual = Self::default();
        let fine = self.color.iter().all(|n| n.is_finite() && *n >= 0.0);
        Self {
            color: if fine { self.color } else { usual.color },
            brush: whole(self.brush, usual.brush),
            eraser: whole(self.eraser, usual.eraser),
            cutout: whole(self.cutout, usual.cutout),
        }
    }
}

impl Shelf {
    pub fn brush(&self, tool: ViewTool) -> &Brush {
        self.brushes.of(tool)
    }

    pub fn brush_mut(&mut self, tool: ViewTool) -> &mut Brush {
        match tool {
            ViewTool::Eraser => &mut self.brushes.eraser,
            ViewTool::Cutout => &mut self.brushes.cutout,
            _ => &mut self.brushes.brush,
        }
    }
}

impl App {
    /// The one he paints with.
    pub fn brush(&self) -> &Brush {
        self.shelf.brush(self.session.view_tool)
    }

    pub fn set_brush(&mut self, part: BrushPart, to: f64) {
        part.set(self.shelf.brush_mut(self.session.view_tool), to);
    }
}
