//! One decoded picture, as the decoder gave it: nothing is converted until somebody needs it to be.

use app_media_ffi::ffmpeg::frame;
use std::fmt;

/// How the colours of a YUV picture are packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chroma {
    /// Half the colour both ways (4:2:0).
    Quarter,
    /// Half the colour sideways (4:2:2).
    Half,
    /// All of it (4:4:4).
    Full,
}

impl Chroma {
    /// How many steps of two the colour planes are smaller: sideways, downwards.
    pub fn shift(self) -> [u32; 2] {
        match self {
            Self::Quarter => [1, 1],
            Self::Half => [1, 0],
            Self::Full => [0, 0],
        }
    }
}

/// What the bytes in the planes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Planes Y, U, V and, with `alpha`, A (always full range). 8 bits: a byte each. More: 16-bit little-endian, the
    /// value in the lowest bits.
    Yuv { chroma: Chroma, bits: u8, alpha: bool },
    /// One plane, 4 bytes for each pixel.
    Rgba8,
    /// One plane, 4 times 16 bits little-endian for each pixel.
    Rgba16,
    /// One plane, 4 floats of 16 bits little-endian for each pixel.
    RgbaF16,
    /// One plane, 4 floats little-endian for each pixel.
    RgbaF32,
}

impl Layout {
    pub fn has_alpha(self) -> bool {
        !matches!(self, Self::Yuv { alpha: false, .. })
    }
}

/// How YUV becomes RGB. What the RGB then means is the file's colour profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Matrix {
    Rec601,
    #[default]
    Rec709,
    Rec2020,
}

impl Matrix {
    /// How much of the brightness is red and blue.
    pub fn weights(self) -> [f64; 2] {
        match self {
            Self::Rec601 => [0.299, 0.114],
            Self::Rec709 => [0.2126, 0.0722],
            Self::Rec2020 => [0.2627, 0.0593],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Coding {
    pub matrix: Matrix,
    /// 0 to the top value, instead of the video range (16 to 235 in 8 bits).
    pub full_range: bool,
}

impl Coding {
    /// Black, and the length from black to white and of the whole colour difference, in stored numbers.
    pub fn range(self, bits: u8) -> [f64; 3] {
        let step = f64::from(1_u32 << (bits - 8));
        if self.full_range {
            [0.0, 256.0 * step - 1.0, 256.0 * step - 1.0]
        } else {
            [16.0, 219.0, 224.0].map(|v| v * step)
        }
    }
}

/// A decoded picture. `alpha` is straight: the colour is not multiplied with it.
///
/// It always stands for the whole picture area of its file. A light copy, or video with oblong pixels, has another
/// number of pixels than the file's `MediaFacts::size`; stretch it to that size.
pub struct Picture {
    size: [u32; 2],
    layout: Layout,
    coding: Coding,
    pixels: Pixels,
}

enum Pixels {
    /// Straight from the decoder, not copied.
    Decoded(frame::Video),
    Own(Vec<OwnPlane>),
}

pub(crate) struct OwnPlane {
    pub bytes: Vec<u8>,
    pub stride: usize,
}

/// One plane: `stride` bytes from the start of a row to the next.
#[derive(Clone, Copy)]
pub struct Plane<'a> {
    pub bytes: &'a [u8],
    pub stride: usize,
    /// In samples (pixels for RGBA).
    pub size: [u32; 2],
}

impl<'a> Plane<'a> {
    /// The bytes of one row, without the filling at its end. Empty below the last row.
    pub fn row(&self, y: usize, bytes_each: usize) -> &'a [u8] {
        let start = y.saturating_mul(self.stride);
        self.bytes.get(start..start + self.size[0] as usize * bytes_each).unwrap_or_default()
    }
}

impl Picture {
    /// `None` when the frame is not laid out as it says.
    pub(crate) fn decoded(frame: frame::Video, layout: Layout, coding: Coding) -> Option<Self> {
        let size = [frame.width(), frame.height()];
        let picture = Self { size, layout, coding, pixels: Pixels::Decoded(frame) };
        let Pixels::Decoded(frame) = &picture.pixels else { return None };
        // Upside-down pictures have a negative stride, which the bindings read as a huge one.
        let whole = (0..picture.planes())
            .all(|i| i < frame.planes() && frame.stride(i) < 1 << 30 && frame.stride(i) >= picture.row_bytes(i));
        whole.then_some(picture)
    }

    pub(crate) fn own(size: [u32; 2], layout: Layout, coding: Coding, planes: Vec<OwnPlane>) -> Self {
        Self { size, layout, coding, pixels: Pixels::Own(planes) }
    }

    /// A picture made from numbers: each plane without filling at the end of its rows. `None` when a plane is not as
    /// long as the layout says.
    pub fn from_planes(size: [u32; 2], layout: Layout, coding: Coding, planes: Vec<Vec<u8>>) -> Option<Self> {
        let planes = planes.into_iter().map(|bytes| OwnPlane { bytes, stride: 0 }).collect();
        let mut picture = Self::own(size, layout, coding, planes);
        let strides: Vec<_> = (0..picture.planes()).map(|i| picture.row_bytes(i)).collect();
        let heights: Vec<_> = (0..picture.planes()).map(|i| picture.plane_size(i)[1] as usize).collect();
        let Pixels::Own(planes) = &mut picture.pixels else { return None };
        let whole = planes.len() == strides.len()
            && planes.iter_mut().zip(strides).zip(heights).all(|((plane, stride), height)| {
                plane.stride = stride;
                plane.bytes.len() == stride * height
            });
        whole.then_some(picture)
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    pub fn coding(&self) -> Coding {
        self.coding
    }

    pub(crate) fn set_coding(&mut self, coding: Coding) {
        self.coding = coding;
    }

    pub fn planes(&self) -> usize {
        match self.layout {
            Layout::Yuv { alpha, .. } => 3 + usize::from(alpha),
            _ => 1,
        }
    }

    pub fn plane(&self, index: usize) -> Option<Plane<'_>> {
        if index >= self.planes() {
            return None;
        }
        let size = self.plane_size(index);
        Some(match &self.pixels {
            Pixels::Decoded(frame) => Plane { bytes: frame.data(index), stride: frame.stride(index), size },
            Pixels::Own(planes) => {
                let plane = planes.get(index)?;
                Plane { bytes: &plane.bytes, stride: plane.stride, size }
            }
        })
    }

    /// Bytes of one sample, or of one RGBA pixel.
    pub fn bytes_each(&self) -> usize {
        match self.layout {
            Layout::Yuv { bits, .. } => 1 + usize::from(bits > 8),
            Layout::Rgba8 => 4,
            Layout::Rgba16 | Layout::RgbaF16 => 8,
            Layout::RgbaF32 => 16,
        }
    }

    /// The memory it takes, for a cache.
    pub fn bytes(&self) -> usize {
        (0..self.planes()).filter_map(|i| self.plane(i)).map(|p| p.bytes.len()).sum()
    }

    pub(crate) fn frame(&self) -> Option<&frame::Video> {
        match &self.pixels {
            Pixels::Decoded(frame) => Some(frame),
            Pixels::Own(_) => None,
        }
    }

    fn plane_size(&self, index: usize) -> [u32; 2] {
        match self.layout {
            Layout::Yuv { chroma, .. } if index == 1 || index == 2 => {
                let [x, y] = chroma.shift();
                [self.size[0].div_ceil(1 << x), self.size[1].div_ceil(1 << y)]
            }
            _ => self.size,
        }
    }

    fn row_bytes(&self, index: usize) -> usize {
        self.plane_size(index)[0] as usize * self.bytes_each()
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture({}x{}, {:?}, {:?})", self.size[0], self.size[1], self.layout, self.coding)
    }
}
