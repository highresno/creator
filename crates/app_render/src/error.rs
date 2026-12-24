use app_media::MediaError;

/// Why there is no picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    NoGraphicsCard(String),
    /// The card said no: out of memory, a driver that was reset.
    Card(String),
    /// The comp is gone. Happens when it was deleted while its picture was being made.
    NoComp,
    /// A file that could not be read, when that must not be passed over.
    File {
        path: String,
        error: MediaError,
    },
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGraphicsCard(why) => write!(f, "no graphics card can be used: {why}"),
            Self::Card(why) => write!(f, "the graphics card stopped: {why}"),
            Self::File { path, error } => write!(f, "{path}: {error}"),
            Self::NoComp => write!(f, "the comp is not there"),
        }
    }
}

impl std::error::Error for RenderError {}
