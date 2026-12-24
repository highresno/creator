//! Project files: reading, writing, bringing old ones up to date, autosave and recovery.
//!
//! A new field needs `#[serde(default)]` and nothing more. An older app that meets it says that the file is too new, so
//! nothing is lost. Something renamed, moved or removed: `FORMAT` goes up by one and `upgrade.rs` gets one step.
//! The files in `tests/files` stay as they are, for ever, and must open.

mod autosave;
mod error;
mod file;
mod upgrade;

pub use autosave::{Autosave, Recovered, Work};
pub use error::FileError;
pub use file::{Opened, open, read, save, save_work, write, write_whole};
pub use upgrade::FORMAT;

/// The end of the name of a project file.
pub const EXTENSION: &str = "create";
