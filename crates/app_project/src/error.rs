use std::fmt;

/// Why a change was refused. The project is then exactly as it was.
#[derive(Debug, Clone, PartialEq)]
pub enum EditError {
    /// The thing is not in the project (any more).
    Missing(&'static str),
    /// The value is of the wrong kind or not a real number.
    BadValue(String),
    /// The change would leave a project that does not hang together. Says what is wrong.
    Broken(String),
    /// It would change a layer on a locked track.
    Locked,
    /// It would change something that is linked to his library.
    Linked,
    /// Another drag is still going on.
    Busy,
    /// `drag` without `begin_drag`.
    NoDrag,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(what) => write!(f, "{what} is not in the project"),
            Self::BadValue(why) => write!(f, "bad value: {why}"),
            Self::Broken(why) => write!(f, "the change would break the project: {why}"),
            Self::Locked => write!(f, "the track is locked"),
            Self::Linked => write!(f, "it is linked to the library"),
            Self::Busy => write!(f, "another change is still going on"),
            Self::NoDrag => write!(f, "no drag is going on"),
        }
    }
}

impl std::error::Error for EditError {}
