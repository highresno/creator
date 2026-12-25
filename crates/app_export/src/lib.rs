//! Puts a comp in a film file: every picture from the same place as the viewer, the sound from the same mix as playing.
//! The original files are used, never the light copies. Everything stops at the first fault, so a finished film is
//! never one with something missing in it.

mod error;
mod job;
mod plan;
mod write;

pub use error::{ExportError, PictureFault};
pub use job::{Export, ExportState};
pub use plan::{ExportPlan, Holes, PictureAsk, PictureSource};
