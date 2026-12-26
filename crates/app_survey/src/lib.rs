//! The camera track of a film: from its frames to a `Survey` in the project.
//!
//! What is slow is [`follow`]: it reads every frame. What it gives, [`Followed`], is worth keeping beside the project. With it
//! [`solve`] can be asked again after he has taken points away, without reading the film. [`lay`] is quick: floor and size.

mod again;
mod answer;
mod film;
mod kept;
mod link;
mod marks;
mod reel;
mod seen;
mod work;

pub use again::{carried, joined, kept_size};
pub use answer::{is_floor, lay, solve};
pub use app_solve::SolveFault;
pub use film::{Film, follow};
pub use kept::Followed;
pub use link::{Job, News, SurveyFault, SurveyLink, What};
pub use marks::follow_own;
pub use seen::{Look, bent, straightened};

/// Points of his own have numbers from here on.
pub const FIRST_MARK: u32 = 1 << 30;
