//! Brush strokes: from what the hand did to what is seen, and which drawing shows when.
//!
//! Paint layers and the painted parts of a mask (`strokes` in `Family::Shape`) keep a `Drawing` in the value `drawing` and
//! use the same functions. A stroke is data and never changes after it is made, so everything worked out from it can
//! be kept as long as the stroke is.

mod drawings;
mod hand;
mod picture;
mod walk;

pub use drawings::{around, drawing_at, drawing_in_mask, is_ever_painted, new_drawing, paint, paint_once};
pub use hand::{Smoother, on_layer};
pub use picture::{Mark, PaintedStroke, bounds, dab_opacity, is_painted, painted};
pub use walk::{Dab, StrokeShape, StrokeShapes};
