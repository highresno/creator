use app_media::MediaError;
use std::fmt;

/// Why a scene can not be shown. The words are in `app_labels` under the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneFault {
    /// No 3D program was found on this computer.
    NoProgram,
    /// It is there, but did not start or did not answer.
    NotStarted(String),
    /// It broke down twice on the same thing.
    Crashed(String),
    Missing(String),
    Damaged(String),
    NoScene(String),
    NoCamera(String),
    /// There is not one camera in the whole scene.
    WithoutCamera(String),
    /// The program said no. Its own words.
    Failed(String),
    /// Saved anew while a film was made from it, so the film would have had two versions in it.
    Changed(String),
    Canceled,
}

impl SceneFault {
    pub(crate) fn of(code: &str, about: String) -> Self {
        match code {
            "missing" => Self::Missing(about),
            "damaged" => Self::Damaged(about),
            "no_scene" => Self::NoScene(about),
            "no_camera" => Self::NoCamera(about),
            "without_camera" => Self::WithoutCamera(about),
            _ => Self::Failed(about),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::NoProgram => "error.scene.no_program",
            Self::NotStarted(_) => "error.scene.not_started",
            Self::Crashed(_) => "error.scene.crashed",
            Self::Missing(_) => "error.media.missing",
            Self::Damaged(_) => "error.media.damaged",
            Self::NoScene(_) => "error.scene.no_scene",
            Self::NoCamera(_) => "error.scene.no_camera",
            Self::WithoutCamera(_) => "error.scene.without_camera",
            Self::Failed(_) => "error.scene.failed",
            Self::Changed(_) => "error.scene.changed",
            Self::Canceled => "error.media.canceled",
        }
    }

    /// The file, or what the program said about it.
    pub fn about(&self) -> &str {
        match self {
            Self::NoProgram | Self::Canceled => "",
            Self::NotStarted(about)
            | Self::Crashed(about)
            | Self::Missing(about)
            | Self::Damaged(about)
            | Self::NoScene(about)
            | Self::NoCamera(about)
            | Self::WithoutCamera(about)
            | Self::Failed(about)
            | Self::Changed(about) => about,
        }
    }
}

impl fmt::Display for SceneFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.about())
    }
}

impl std::error::Error for SceneFault {}

impl From<SceneFault> for MediaError {
    fn from(fault: SceneFault) -> Self {
        match fault {
            SceneFault::Missing(about) => Self::Missing(about),
            SceneFault::Damaged(about) => Self::Damaged(about),
            SceneFault::Canceled => Self::Canceled,
            other => Self::NotMade { code: other.code(), about: other.about().to_owned() },
        }
    }
}
