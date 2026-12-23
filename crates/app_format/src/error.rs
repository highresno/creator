use app_project::EditError;
use std::fmt;
use std::io;

#[derive(Debug)]
pub enum FileError {
    Disk(io::Error),
    /// Not one of our files, or damaged.
    Unreadable(String),
    /// Made by a newer version of the app.
    TooNew {
        format: u64,
    },
    /// It can be read, but does not hang together.
    Broken(EditError),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disk(e) => write!(f, "disk: {e}"),
            Self::Unreadable(why) => write!(f, "not a readable project: {why}"),
            Self::TooNew { format } => write!(f, "made by a newer version (format {format})"),
            Self::Broken(e) => write!(f, "damaged project: {e}"),
        }
    }
}

impl std::error::Error for FileError {}

impl From<io::Error> for FileError {
    fn from(e: io::Error) -> Self {
        Self::Disk(e)
    }
}
