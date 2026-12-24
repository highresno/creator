use crate::RulerGuideId;
use serde::{Deserialize, Serialize};

/// A line he pulled out of a ruler in the viewer, to place things by. Never in the finished picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulerGuide {
    pub id: RulerGuideId,
    pub axis: Axis,
    /// Whole pixels of the comp, from its top left corner. May lie outside it.
    pub at: i32,
}

/// Which number of a point a line holds still.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// A standing line.
    X,
    /// A lying line.
    Y,
}

impl Axis {
    pub const BOTH: [Self; 2] = [Self::X, Self::Y];

    /// The number of a pair that belongs to it.
    pub fn of<T: Copy>(self, [x, y]: [T; 2]) -> T {
        match self {
            Self::X => x,
            Self::Y => y,
        }
    }

    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::X => Self::Y,
            Self::Y => Self::X,
        }
    }
}
