//! Project files: reading, writing, bringing old ones up to date, autosave and recovery.
//!
//! What the project looks like in memory can change freely as long as the names in the file stay the same. When they
//! can not, `FORMAT` goes up by one and `upgrade.rs` gets one step; the old test files must still open.

mod autosave;
mod error;
mod file;
mod upgrade;

pub use autosave::{Autosave, Recovered};
pub use error::FileError;
pub use file::{Opened, open, read, save, write};
pub use upgrade::FORMAT;

/// The end of the name of a project file.
pub const EXTENSION: &str = "create";
