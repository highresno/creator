//! Cuts things out of films: he paints roughly on something in one picture, and it is found and followed through the
//! rest, with models that others have trained and given away. Why it is done this way:
//! `docs/decisions/0023-cutouts.md`.
//!
//! The app has a [`CutoutLink`], which never keeps anybody waiting who did not ask for that. The models run in a helper
//! ([`help`]), which puts what it makes on the disk (`app_frames`); the app only reads it from there.

mod cover;
mod edges;
mod fault;
mod fetch;
mod film;
mod films;
mod finished;
mod helper;
mod link;
mod matte;
mod model;
mod order;
mod paint;
mod pictures;
mod pixels;
mod run;
mod state;
mod wants;

pub use fault::CutoutFault;
pub use finished::{Finished, Going, TakeIn};
pub use helper::help;
pub use link::{CutoutLink, CutoutSetup, CutoutState, Stage};
pub use matte::{MatteLink, MatteMaker};
pub use order::Edge;
pub use pictures::WithCutouts;
pub use wants::{CUTOUT, film_of, is_film};
