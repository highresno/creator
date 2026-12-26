//! What a new film is to be like.

use crate::error::MediaError;
use crate::picture::{Chroma, Matrix};
use app_media_ffi::ffmpeg::util::color;
use app_time::Fps;

/// The kinds of film: ProRes, lightest first, and those that are made small on the graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilmKind {
    Prores422Proxy,
    Prores422Lt,
    Prores422,
    Prores422Hq,
    Prores4444,
    Prores4444Xq,
    H264,
    Hevc,
    Av1,
}

impl FilmKind {
    pub const ALL: [Self; 9] = [
        Self::Prores422Proxy,
        Self::Prores422Lt,
        Self::Prores422,
        Self::Prores422Hq,
        Self::Prores4444,
        Self::Prores4444Xq,
        Self::H264,
        Self::Hevc,
        Self::Av1,
    ];

    /// Those for working on, made without loss that can be seen.
    pub fn prores() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|k| !k.is_small())
    }

    /// Made for looking at: small, with half the colour both ways, and only in even sizes.
    pub fn is_small(self) -> bool {
        matches!(self, Self::H264 | Self::Hevc | Self::Av1)
    }

    /// What the name of its file ends in.
    pub fn ending(self) -> &'static str {
        if self.is_small() { "mp4" } else { "mov" }
    }

    /// Can it have 10 bits for each colour? The others have what they have.
    pub fn can_choose_depth(self) -> bool {
        matches!(self, Self::Hevc | Self::Av1)
    }

    /// The code name, for settings and projects. The text is `film_kind.<code>` in `labels.txt`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Prores422Proxy => "prores_422_proxy",
            Self::Prores422Lt => "prores_422_lt",
            Self::Prores422 => "prores_422",
            Self::Prores422Hq => "prores_422_hq",
            Self::Prores4444 => "prores_4444",
            Self::Prores4444Xq => "prores_4444_xq",
            Self::H264 => "h264",
            Self::Hevc => "hevc",
            Self::Av1 => "av1",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }

    /// Only the 4444 kinds have room for alpha, and keep all of the colour.
    pub fn can_have_alpha(self) -> bool {
        matches!(self, Self::Prores4444 | Self::Prores4444Xq)
    }

    pub(crate) fn chroma(self) -> Chroma {
        match self {
            _ if self.is_small() => Chroma::Quarter,
            _ if self.can_have_alpha() => Chroma::Full,
            _ => Chroma::Half,
        }
    }
}

/// How hard a small film is packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Squeeze {
    /// 0 to 100: the size is what it takes.
    Quality(u8),
    /// About so many bits in a second: the quality is what there is room for.
    Bits(u64),
}

impl Default for Squeeze {
    fn default() -> Self {
        Self::Quality(75)
    }
}

/// What the colours in a new film mean. The code names are those of the colour profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilmColor {
    #[default]
    Rec709,
    DisplayP3,
    Rec2020,
    Rec2100Pq,
    Rec2100Hlg,
}

impl FilmColor {
    /// `None` for a profile a film is not delivered in, such as a camera's log.
    pub fn from_profile(code: &str) -> Option<Self> {
        Some(match code {
            "rec709" => Self::Rec709,
            "display_p3" => Self::DisplayP3,
            "rec2020" => Self::Rec2020,
            "rec2100_pq" => Self::Rec2100Pq,
            "rec2100_hlg" => Self::Rec2100Hlg,
            _ => return None,
        })
    }

    pub fn matrix(self) -> Matrix {
        match self {
            Self::Rec709 | Self::DisplayP3 => Matrix::Rec709,
            _ => Matrix::Rec2020,
        }
    }

    pub(crate) fn tags(self) -> (color::Primaries, color::TransferCharacteristic, color::Space) {
        use color::{Primaries, Space, TransferCharacteristic as Curve};
        match self {
            Self::Rec709 => (Primaries::BT709, Curve::BT709, Space::BT709),
            Self::DisplayP3 => (Primaries::SMPTE432, Curve::BT709, Space::BT709),
            Self::Rec2020 => (Primaries::BT2020, Curve::BT709, Space::BT2020NCL),
            Self::Rec2100Pq => (Primaries::BT2020, Curve::SMPTE2084, Space::BT2020NCL),
            Self::Rec2100Hlg => (Primaries::BT2020, Curve::ARIB_STD_B67, Space::BT2020NCL),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilmSound {
    pub rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilmSpec {
    pub size: [u32; 2],
    pub fps: Fps,
    pub kind: FilmKind,
    /// Only with a kind that can have it. Written straight.
    pub alpha: bool,
    pub color: FilmColor,
    pub sound: Option<FilmSound>,
    /// Only for the small kinds.
    pub squeeze: Squeeze,
    /// 10 bits for each colour instead of 8, in the kinds that can choose.
    pub deep: bool,
}

impl FilmSpec {
    pub(crate) fn is_deep(&self) -> bool {
        !self.kind.is_small() || self.deep && self.kind.can_choose_depth()
    }
}

pub(crate) fn check(spec: &FilmSpec) -> Result<(), MediaError> {
    let wrong = |what: &str| Err(MediaError::Impossible(what.into()));
    if spec.size.iter().any(|n| !(16..=16_384).contains(n)) {
        return wrong("a film is at least 16 and at most 16384 pixels each way");
    }
    if spec.alpha && !spec.kind.can_have_alpha() {
        return wrong("only ProRes 4444 has room for alpha");
    }
    if spec.kind.is_small() && spec.size.iter().any(|n| n % 2 != 0) {
        return wrong("such a film has only even sizes");
    }
    if spec.sound.is_some_and(|s| !(1..=16).contains(&s.channels) || !(8_000..=192_000).contains(&s.rate)) {
        return wrong("sound has 1 to 16 channels and a rate of 8000 to 192000");
    }
    fps_parts(spec.fps).map(|_| ())
}

pub(crate) fn fps_parts(fps: Fps) -> Result<(i32, i32), MediaError> {
    let (num, den) = fps.into();
    let whole = |n: u32| i32::try_from(n).map_err(|_| MediaError::Impossible("this frame rate".into()));
    Ok((whole(num)?, whole(den)?))
}
