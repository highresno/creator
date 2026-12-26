//! What was slow to work out for each frame of a film, kept on the disk so it is worked out once.
//!
//! What it is depends on who made it: this only stores bytes. All that was made in the same way from the same file lies
//! together on one [`Shelf`], whose name is made of everything that went into it ([`KeyMaker`]). Change one thing and it
//! is another shelf; change it back and the old one is still there. When the disk has given all it may, the shelves that
//! have not been used for the longest go first. Everything here can be made again, except what was put in a store
//! without a limit.

mod key;
mod shelf;

pub use key::{FileMark, KeyMaker, look_of};
pub use shelf::{FrameStore, Shelf};
