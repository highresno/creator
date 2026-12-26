//! Follows something flat through a film, or single places on it: planar tracking.
//!
//! Why it is done this way: `docs/decisions/0030-tracking.md`. [`run`] has no window and no thread of its own.

mod fit;
mod flow;
mod gray;
mod run;
mod search;
mod surface;

pub use fit::{Motion, between};
pub use gray::{Film, Gray};
pub use run::{Anchor, Found, LOST, Leg, Told, Work, run};
pub use surface::{Pictures, Sight, Subject, mixed};
