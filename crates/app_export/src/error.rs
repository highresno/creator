use app_media::MediaError;
use app_time::Frame;
use std::fmt;

/// Why a picture could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureFault {
    /// A file in it could not be read.
    File { path: String, error: MediaError },
    /// Something in the engine or the graphics card, in words.
    Engine(String),
}

/// Why there is no film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// The comp is not in the project any more.
    NoComp,
    /// The range has no frames.
    NoFrames,
    /// There is a file already, and nobody has said that it may be replaced.
    Exists(String),
    /// The film would take the place of a file that the project uses.
    InUse(String),
    /// These files are used in the comp and are not there. All of them, so he can find them in one go.
    FilesMissing(Vec<String>),
    /// This picture could not be made.
    Picture {
        frame: Frame,
        fault: PictureFault,
    },
    /// The sound of this file could not be read.
    Sound {
        path: String,
        error: MediaError,
    },
    /// The film could not be written.
    Film(MediaError),
    Canceled,
    /// Something in the app itself went wrong.
    Stopped,
}

impl ExportError {
    /// The code name, for a text in `labels.txt`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoComp => "error.export.no_comp",
            Self::NoFrames => "error.export.no_frames",
            Self::Exists(_) => "error.export.exists",
            Self::InUse(_) => "error.export.in_use",
            Self::FilesMissing(_) => "error.export.files_missing",
            Self::Picture { fault: PictureFault::File { error, .. }, .. } => error.code(),
            Self::Picture { .. } => "error.export.picture",
            Self::Sound { .. } => "error.export.sound",
            Self::Film(MediaError::Missing(_)) => "error.export.no_folder",
            Self::Film(MediaError::Disk(_)) => "error.export.folder",
            Self::Film(error) => error.code(),
            Self::Canceled => "error.export.canceled",
            Self::Stopped => "error.export.stopped",
        }
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoComp => write!(f, "the comp is not there"),
            Self::NoFrames => write!(f, "there are no frames in the range"),
            Self::Exists(path) => write!(f, "there is a file already: {path}"),
            Self::InUse(path) => write!(f, "the project uses this file: {path}"),
            Self::FilesMissing(paths) => write!(f, "files are not there: {}", paths.join(", ")),
            Self::Picture { frame, fault: PictureFault::File { path, error } } => {
                write!(f, "frame {}, {path}: {error}", frame.0)
            }
            Self::Picture { frame, fault: PictureFault::Engine(what) } => write!(f, "frame {}: {what}", frame.0),
            Self::Sound { path, error } => write!(f, "sound of {path}: {error}"),
            Self::Film(error) => write!(f, "{error}"),
            Self::Canceled => write!(f, "canceled"),
            Self::Stopped => write!(f, "the export stopped"),
        }
    }
}

impl std::error::Error for ExportError {}
