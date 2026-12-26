use std::io::{Error, ErrorKind};

/// Why something could not be read or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// The app is making a film with it.
    InFilm,
    /// Another file or folder has the name.
    Taken,
    /// A program holds it open.
    InUse,
    NotAllowed,
    /// It is no longer there.
    Gone,
    /// The drive does not answer.
    Offline,
    Full,
    /// A folder can not be moved into itself.
    IntoItself,
    /// This drive has no bin, so it would be gone for good.
    NoBin,
    /// It is larger than the bin takes, so it would be gone for good.
    TooLargeForBin,
    /// Windows does not allow the name.
    BadName,
    /// He stopped it.
    Stopped,
    Other,
}

impl Trouble {
    pub const ALL: [Self; 13] = [
        Self::InFilm,
        Self::Taken,
        Self::InUse,
        Self::NotAllowed,
        Self::Gone,
        Self::Offline,
        Self::Full,
        Self::IntoItself,
        Self::NoBin,
        Self::TooLargeForBin,
        Self::BadName,
        Self::Stopped,
        Self::Other,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::InFilm => "in_film",
            Self::Taken => "taken",
            Self::InUse => "in_use",
            Self::NotAllowed => "not_allowed",
            Self::Gone => "gone",
            Self::Offline => "offline",
            Self::Full => "full",
            Self::IntoItself => "into_itself",
            Self::NoBin => "no_bin",
            Self::TooLargeForBin => "too_large_for_bin",
            Self::BadName => "bad_name",
            Self::Stopped => "stopped",
            Self::Other => "other",
        }
    }

    pub fn of(error: &Error) -> Self {
        // What Windows says that the standard library has no word for.
        match error.raw_os_error() {
            Some(32 | 33) if cfg!(windows) => return Self::InUse,
            Some(21 | 51 | 53 | 55 | 59 | 64 | 67 | 121 | 1167 | 1203 | 1222 | 1231 | 1232) if cfg!(windows) => {
                return Self::Offline;
            }
            _ => {}
        }
        match error.kind() {
            ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty => Self::Taken,
            ErrorKind::ResourceBusy => Self::InUse,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Self::NotAllowed,
            ErrorKind::NotFound => Self::Gone,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::Full,
            ErrorKind::NetworkUnreachable | ErrorKind::HostUnreachable | ErrorKind::TimedOut => Self::Offline,
            ErrorKind::Interrupted => Self::Stopped,
            _ => Self::Other,
        }
    }

    /// The bin of the system said no.
    pub(crate) fn of_bin(error: &trash::Error) -> Self {
        match error {
            trash::Error::CouldNotAccess { .. } | trash::Error::CanonicalizePath { .. } => Self::Gone,
            trash::Error::TargetedRoot => Self::NotAllowed,
            trash::Error::Os { code, .. } => of_bin_code(*code),
            _ => Self::Other,
        }
    }
}

/// From `sherrors.h`: the codes of the part of Windows that moves files into the bin.
fn of_bin_code(code: i32) -> Trouble {
    match code.cast_unsigned() {
        0x8027_0027 | 0x8027_0028 | 0x8007_0020 | 0x8007_0021 => Trouble::InUse,
        0x8027_0002 | 0x8027_0021 | 0x8027_0022 | 0x8027_003F | 0x8007_0005 => Trouble::NotAllowed,
        0x8027_0023 | 0x8027_0024 => Trouble::Gone,
        0x8027_0025 | 0x8027_0026 | 0x8027_0035 => Trouble::Offline,
        0x8027_0036 | 0x8027_003A => Trouble::NoBin,
        0x8027_0037 => Trouble::TooLargeForBin,
        _ => Trouble::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_without_a_bin_is_told_from_a_file_in_use() {
        assert_eq!(of_bin_code(0x8027_0036_u32.cast_signed()), Trouble::NoBin);
        assert_eq!(of_bin_code(0x8027_0027_u32.cast_signed()), Trouble::InUse);
        assert_eq!(of_bin_code(1), Trouble::Other);
    }
}
