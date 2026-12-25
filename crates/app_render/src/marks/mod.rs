//! Outlines with ink, brush strokes and soft edges, onto a picture. The ONE way anything drawn gets on the card: text,
//! vector layers, paint and masks all hand over marks.
//!
//! `list.rs` collects them, `sheet.rs` finds room for the coverage of each, `draw.rs` talks to the card.

mod draw;
mod list;
mod sheet;

pub(crate) use draw::{MarkPasses, MarkSheet};
pub(crate) use list::{Lay, Marks};
