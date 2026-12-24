//! Pictures that stand still: PNG, JPEG, TIFF, WebP, BMP, GIF (its first picture), EXR and TGA.

use crate::color_profile;
use crate::error::MediaError;
use crate::picture::{Coding, Layout, OwnPlane, Picture};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// More than this in one picture is a fault in the file, not a photo.
const MOST_BYTES: u64 = 2 << 30;

pub(crate) struct Head {
    pub size: [u32; 2],
    /// Before turning.
    pub stored_size: [u32; 2],
    pub kind: &'static str,
    pub bits: u8,
    pub alpha: bool,
    pub color_profile: Option<&'static str>,
}

/// What kind of picture it is, by what is in it and not by its name. `None`: not one of these.
fn format(path: &Path) -> Result<Option<ImageFormat>, MediaError> {
    let file = File::open(path).map_err(|e| MediaError::disk(path, &e))?;
    let reader = ImageReader::new(BufReader::new(file));
    let reader = reader.with_guessed_format().map_err(|e| MediaError::disk(path, &e))?;
    // TGA has no mark of its own, so there the name decides.
    let by_name = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tga"));
    Ok(reader.format().or(by_name.then_some(ImageFormat::Tga)))
}

fn decoder(path: &Path, format: ImageFormat) -> Result<impl ImageDecoder, MediaError> {
    let file = File::open(path).map_err(|e| MediaError::disk(path, &e))?;
    let mut reader = ImageReader::with_format(BufReader::new(file), format);
    let mut limits = image::Limits::no_limits();
    limits.max_alloc = Some(MOST_BYTES);
    reader.limits(limits);
    reader.into_decoder().map_err(|e| wrong(path, &e))
}

fn wrong(path: &Path, e: &ImageError) -> MediaError {
    let text = format!("{}: {e}", path.display());
    match e {
        ImageError::Unsupported(_) => MediaError::Unknown(text),
        ImageError::IoError(io) if io.kind() != std::io::ErrorKind::UnexpectedEof => MediaError::disk(path, io),
        _ => MediaError::Damaged(text),
    }
}

/// The facts, without reading the pixels. `None`: not a still picture.
pub(crate) fn head(path: &Path) -> Result<Option<Head>, MediaError> {
    let Some(format) = format(path)? else { return Ok(None) };
    let mut decoder = decoder(path, format)?;
    let (width, height) = decoder.dimensions();
    let lies = matches!(
        decoder.orientation().unwrap_or(Orientation::NoTransforms),
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
    );
    let color = decoder.color_type();
    let icc = decoder.icc_profile().ok().flatten();
    let by_format = || match format {
        ImageFormat::OpenExr => Some("linear"),
        ImageFormat::Png => {
            let mut start = Vec::new();
            let file = File::open(path).ok()?;
            std::io::Read::read_to_end(&mut std::io::Read::take(file, 4096), &mut start).ok()?;
            color_profile::of_png(&start)
        }
        _ => None,
    };
    let bits = color.bits_per_pixel() / u16::from(color.channel_count()).max(1);
    Ok(Some(Head {
        stored_size: [width, height],
        size: if lies { [height, width] } else { [width, height] },
        kind: format.extensions_str().first().copied().unwrap_or("image"),
        bits: u8::try_from(bits).unwrap_or(8),
        alpha: color.has_alpha(),
        color_profile: by_format().or_else(|| color_profile::of_icc(&icc?)),
    }))
}

/// Reads a still picture, turned as the camera was held.
pub fn read_still(path: &Path) -> Result<Picture, MediaError> {
    let Some(format) = format(path)? else {
        return Err(MediaError::Unknown(format!("{}: not a still picture", path.display())));
    };
    let mut decoder = decoder(path, format)?;
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    // What it takes with four channels. A damaged file can ask for more memory than there is, and that ends the app.
    let (width, height) = decoder.dimensions();
    let deep = u64::from(decoder.color_type().bits_per_pixel()) / u64::from(decoder.color_type().channel_count()) / 8;
    let bytes = u64::from(width).saturating_mul(u64::from(height)).saturating_mul(deep.max(1) * 4);
    if bytes > MOST_BYTES {
        return Err(MediaError::Damaged(format!("{}: {width} x {height} pixels", path.display())));
    }
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| wrong(path, &e))?;
    image.apply_orientation(turn);
    let size = [image.width(), image.height()];
    let color = image.color();
    let deep = color.bytes_per_pixel() / color.channel_count();
    let (layout, bytes) = match deep {
        1 => (Layout::Rgba8, image.into_rgba8().into_raw()),
        2 => (Layout::Rgba16, image.into_rgba16().iter().flat_map(|v| v.to_le_bytes()).collect()),
        _ => (Layout::RgbaF32, image.into_rgba32f().iter().flat_map(|v| v.to_le_bytes()).collect()),
    };
    let stride = bytes.len() / (size[1] as usize).max(1);
    Ok(Picture::own(size, layout, Coding::default(), vec![OwnPlane { bytes, stride }]))
}
