//! What is on the disks: folders, drives, and what can be done with files there. It knows nothing about the app that
//! asks, so any app can show it in its own way. Everything that touches a disk happens on another thread, for a drive may
//! be slow or gone.

pub mod drives;
mod folder;
mod item;
pub mod names;
mod places;
mod trouble;
mod work;

pub use drives::{Drive, Drives, free_on};
pub use folder::{Fits, Look, MOST, Reader, State};
pub use item::{Item, SortBy, sort};
pub use places::{add, below, moved, same};
pub use trouble::Trouble;
pub use work::{Done, Job, Undo, Worker};

use std::sync::Arc;

/// Tells the window that there is something new to show.
pub type Wake = Arc<dyn Fn() + Send + Sync>;
