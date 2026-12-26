//! A project and a moment in, a picture out. The viewer, small pictures and the export all use this, so they can not
//! differ. Knows nothing about the window.
//!
//! Everything is worked out in linear light with Rec.709 colours, 16 bit float, premultiplied, with no end upwards:
//! light above white is kept until the very end. `docs/decisions/0011-picture.md` says why.

mod blend;
mod compose;
mod content;
mod cutouts;
mod deliver;
mod denoise;
mod effects;
mod engine;
mod error;
mod films;
mod flare;
mod glance;
mod gpu;
mod graph;
mod make;
mod marks;
mod masks;
mod paintings;
mod passes;
mod picture;
mod pool;
mod read;
mod recorded;
mod renderer;
mod small;
mod sorting;
mod sources;
mod space;
mod stack;
mod tapped;

pub use deliver::Delivery;
pub use denoise::{CLEANED, CleanAsk, Cleaning};
pub use engine::{Engine, Finished, FinishedSmall, Job, SmallJob};
pub use error::RenderError;
pub use glance::Reading;
pub use gpu::Gpu;
pub use graph::{Look, SeenNode, Watched, WatchedNode};
pub use picture::Picture;
pub use read::Pixels;
pub use recorded::Texture;
pub use renderer::{FreeLook, Renderer, Shot};
pub use small::{Small, SmallPicture};
pub use sources::{Cover, CoverAsk, Files, HAIR_ASKED, HairAsk, HairPixels, MediaPictures, NoMedia, Sources};
pub use tapped::{SeenAfter, SeenBefore, SeenEffect, Tapped};

/// How much stack a thread that makes pictures needs: a graph is followed from its end to its start, one step into the
/// other, also through groups and repeats inside each other.
pub const STACK: usize = 32 << 20;
