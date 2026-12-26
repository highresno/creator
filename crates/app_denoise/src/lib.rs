//! Clean copies of films. Taking the noise out of a frame in 4K takes longer than the frame lasts, so while he does
//! something else it is done for the frames he will play, and kept on the disk. Why: `docs/decisions/0024-denoise.md`.
//!
//! How it is cleaned is known in `app_render`. Nothing here is needed for the picture to be right: what is not made yet is
//! cleaned when it is seen, and an export never looks here.

mod link;
mod pictures;
mod state;

pub use link::{CleanLink, CleanSetup};
pub use pictures::WithClean;
