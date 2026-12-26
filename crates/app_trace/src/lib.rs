//! Follows something flat through a film, or single places on it: planar tracking.
//!
//! Why it is done this way: `docs/decisions/0030-tracking.md`. [`run`] has no window and no thread of its own; the way
//! the app uses it is [`TraceLink`].

mod fit;
mod flow;
mod gray;
mod left_out;
mod link;
mod run;
mod search;
mod surface;

pub use fit::{Match, Motion, between, nearest};
pub use gray::{Film, Gray};
pub use left_out::LeftOut;
pub use link::{Job, News, TraceLink, What};
pub use run::{Anchor, Found, LOST, Leg, Told, Work, run};
pub use surface::{Pictures, Sight, Subject, mixed};
