use app_media::MediaError;
use std::fmt;

/// Why a cutout can not be made, in words he can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CutoutFault {
    /// The models could not be fetched: no net, or the place they come from does not answer.
    Offline,
    /// What came is not what was asked for.
    Damaged(String),
    /// The disk said no.
    Disk(String),
    /// The library that runs the models.
    Runtime(String),
    /// The graphics card has no more memory.
    Memory,
    /// The film can not be read.
    Film(String),
    /// The helper ended by itself.
    Crashed,
    /// Nobody wants it any more.
    Canceled,
}

impl CutoutFault {
    /// Its words are in `app_labels`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Offline => "error.cutout.offline",
            Self::Damaged(_) => "error.cutout.damaged",
            Self::Disk(_) => "error.cutout.disk",
            Self::Runtime(_) => "error.cutout.runtime",
            Self::Memory => "error.cutout.memory",
            Self::Film(_) => "error.cutout.film",
            Self::Crashed => "error.cutout.crashed",
            Self::Canceled => "error.cutout.canceled",
        }
    }

    pub fn about(&self) -> &str {
        match self {
            Self::Damaged(about) | Self::Disk(about) | Self::Runtime(about) | Self::Film(about) => about,
            Self::Offline | Self::Memory | Self::Crashed | Self::Canceled => "",
        }
    }

    pub(crate) fn of(code: &str, about: String) -> Self {
        match code {
            "error.cutout.offline" => Self::Offline,
            "error.cutout.damaged" => Self::Damaged(about),
            "error.cutout.disk" => Self::Disk(about),
            "error.cutout.memory" => Self::Memory,
            "error.cutout.film" => Self::Film(about),
            "error.cutout.canceled" => Self::Canceled,
            "error.cutout.crashed" => Self::Crashed,
            _ => Self::Runtime(about),
        }
    }

    pub(crate) fn disk(path: &std::path::Path, why: &std::io::Error) -> Self {
        Self::Disk(format!("{}: {why}", path.display()))
    }
}

impl fmt::Display for CutoutFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.about())
    }
}

impl std::error::Error for CutoutFault {}

impl From<CutoutFault> for MediaError {
    fn from(fault: CutoutFault) -> Self {
        match fault {
            CutoutFault::Canceled => Self::Canceled,
            other => Self::NotMade { code: other.code(), about: other.about().to_owned() },
        }
    }
}
