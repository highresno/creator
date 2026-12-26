use app_media_ffi::ffmpeg;
use std::fmt;
use std::io;
use std::path::Path;

/// Why a file can not be read or written. Can be copied, so that a bad file gives the same answer each time it is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    /// The file is not there: moved, renamed, or on a disk that is not connected.
    Missing(String),
    /// The disk said no: full, write-protected, in use.
    Disk(String),
    /// There is no more room on it.
    Full(String),
    /// Nothing we know how to read, or a part of it that we do not know.
    Unknown(String),
    /// Not one byte in it: a copy that never began, for example.
    Empty(String),
    /// The right kind of file, but something in it is broken.
    Damaged(String),
    /// Asked for something the format can not do.
    Impossible(String),
    /// The graphics card can not make a film of this kind.
    NoEncoder(String),
    /// A picture that has to be made first, and could not be. `code` is for `labels.txt`, as `code()` gives it.
    NotMade {
        code: &'static str,
        about: String,
    },
    Canceled,
}

impl MediaError {
    /// The code name, for a text in `labels.txt`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Missing(_) => "error.media.missing",
            Self::Disk(_) => "error.media.disk",
            Self::Full(_) => "error.media.full",
            Self::Unknown(_) => "error.media.unknown",
            Self::Empty(_) => "error.media.empty",
            Self::Damaged(_) => "error.media.damaged",
            Self::Impossible(_) => "error.media.impossible",
            Self::NoEncoder(_) => "error.media.no_encoder",
            Self::NotMade { code, .. } => code,
            Self::Canceled => "error.media.canceled",
        }
    }

    pub fn disk(path: &Path, e: &io::Error) -> Self {
        let text = format!("{}: {e}", path.display());
        match e.kind() {
            io::ErrorKind::NotFound => Self::Missing(text),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::Full(text),
            _ => Self::Disk(text),
        }
    }

    pub(crate) fn video(what: &str, e: ffmpeg::Error) -> Self {
        let text = format!("{what}: {e}");
        match e {
            ffmpeg::Error::InvalidData => Self::Damaged(text),
            ffmpeg::Error::DecoderNotFound | ffmpeg::Error::DemuxerNotFound => Self::Unknown(text),
            ffmpeg::Error::Other { errno: ffmpeg::error::ENOSPC } => Self::Full(text),
            ffmpeg::Error::Other { .. } => Self::Disk(text),
            _ => Self::Damaged(text),
        }
    }
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(what) => write!(f, "the file is not there: {what}"),
            Self::Disk(what) => write!(f, "disk: {what}"),
            Self::Full(what) => write!(f, "the disk is full: {what}"),
            Self::Empty(what) => write!(f, "the file is empty: {what}"),
            Self::Unknown(what) => write!(f, "unknown kind of file: {what}"),
            Self::Damaged(what) => write!(f, "damaged file: {what}"),
            Self::Impossible(what) => write!(f, "can not be done: {what}"),
            Self::NoEncoder(what) => write!(f, "the graphics card can not make it: {what}"),
            Self::NotMade { about, .. } => write!(f, "not made: {about}"),
            Self::Canceled => write!(f, "canceled"),
        }
    }
}

impl std::error::Error for MediaError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_has_words_of_its_own() {
        let from_disk = MediaError::disk(Path::new("a.mov"), &io::ErrorKind::StorageFull.into());
        let from_film = MediaError::video("a.mov", ffmpeg::Error::Other { errno: ffmpeg::error::ENOSPC });
        assert_eq!([from_disk.code(), from_film.code()], ["error.media.full"; 2]);
    }
}
