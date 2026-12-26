//! Project files: reading, writing, bringing old ones up to date, autosave and recovery.
//!
//! A new field needs `#[serde(default)]` and nothing more. An older app that meets it says that the file is too new, so
//! nothing is lost. A new value in the schema gets its default in old files, so the default must leave their picture as it
//! was. Something renamed, moved or removed: `FORMAT` goes up by one and `upgrade.rs` gets one step.
//! The files in `tests/files` stay as they are, for ever, and must open.

mod autosave;
mod chains;
mod error;
mod file;
mod home;
mod upgrade;

pub use autosave::{Autosave, Recovered, Work};
pub use error::FileError;
pub use file::{About, Opened, open, read, save, save_work, write, write_whole};
pub use home::data_home;
pub use upgrade::FORMAT;

/// The end of the name of a project file.
pub const EXTENSION: &str = "create";
