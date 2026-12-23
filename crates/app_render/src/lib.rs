//! A project and a moment in, a picture out. The viewer, small pictures and the export all use this, so they can not
//! differ. Knows nothing about the window.
//!
//! Everything is worked out in linear light with Rec.709 colours, 16 bit float, premultiplied, with no end upwards:
//! light above white is kept until the very end. `docs/decisions/0005-picture.md` says why.

mod blend;
mod compose;
mod effects;
mod engine;
mod error;
mod gpu;
mod passes;
mod picture;
mod pool;
mod read;

pub use compose::{MediaPictures, NoMedia, Renderer, Shot};
pub use engine::{Engine, Finished, Job};
pub use error::RenderError;
pub use gpu::Gpu;
pub use picture::Picture;
pub use read::Pixels;
