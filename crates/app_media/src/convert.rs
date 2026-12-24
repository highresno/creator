//! From YUV to RGB and back, in one place. The engine does the same on the graphics card and is measured against this.
//! Here it makes small pictures for the lists and the pictures that go into a new file.

use crate::error::MediaError;
use crate::picture::{Chroma, Coding, Layout, Matrix, Picture, Plane};
use app_media_ffi::ffmpeg::format::Pixel;
use app_media_ffi::ffmpeg::frame;
use rayon::prelude::*;

/// A whole picture as RGBA with 16 bits each, 0 to 65535, alpha straight. The colours are as they are shown or stored
/// (already bent by the profile's curve), not linear light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub size: [u32; 2],
    pub pixels: Vec<[u16; 4]>,
}

const TOP: f32 = 65_535.0;

impl RgbaImage {
    pub fn new(size: [u32; 2]) -> Self {
        Self { size, pixels: vec![[0; 4]; size[0] as usize * size[1] as usize] }
    }

    fn row(&self, y: usize) -> &[[u16; 4]] {
        let width = self.size[0] as usize;
        self.pixels.get(y * width..(y + 1) * width).unwrap_or_default()
    }

    /// No side longer than `longest`. Never larger than it was.
    pub fn smaller(&self, longest: u32) -> Self {
        let [width, height] = self.size;
        let part = f64::from(longest.max(1)) / f64::from(width.max(height).max(1));
        if part >= 1.0 {
            return self.clone();
        }
        self.resized(self.size.map(|n| ((f64::from(n) * part).round() as u32).max(1)))
    }

    /// Each new pixel is the average of those it covers.
    pub(crate) fn resized(&self, size: [u32; 2]) -> Self {
        let [width, height] = self.size;
        let mut out = Self::new(size);
        let place = |new: usize, new_size: u32, old_size: u32| {
            let at = |n: usize| (n as u64 * u64::from(old_size) / u64::from(new_size)) as usize;
            at(new)..at(new + 1).max(at(new) + 1)
        };
        out.pixels.par_chunks_mut(size[0] as usize).enumerate().for_each(|(y, row)| {
            for (x, pixel) in row.iter_mut().enumerate() {
                // Weighted with alpha, so what is hidden does not colour the edge.
                let mut sum = [0_u64; 4];
                let mut count = 0;
                for old in place(y, size[1], height).map(|y| self.row(y)) {
                    for [r, g, b, a] in old.get(place(x, size[0], width)).unwrap_or_default() {
                        let weight = u64::from(*a);
                        [r, g, b].iter().zip(&mut sum).for_each(|(v, s)| *s += u64::from(**v) * weight);
                        sum[3] += weight;
                        count += 1;
                    }
                }
                let [r, g, b, a] = sum;
                *pixel = [r / a.max(1), g / a.max(1), b / a.max(1), a / count.max(1)].map(|v| v as u16);
            }
        });
        out
    }
}

/// How much of the brightness is red and blue.
fn weights(matrix: Matrix) -> [f32; 2] {
    match matrix {
        Matrix::Rec601 => [0.299, 0.114],
        Matrix::Rec709 => [0.2126, 0.0722],
        Matrix::Rec2020 => [0.2627, 0.0593],
    }
}

/// Black, and the length from black to white and of the whole colour difference, in stored numbers.
fn range(coding: Coding, bits: u8) -> [f32; 3] {
    let step = f32::from(1_u16 << (bits - 8));
    if coding.full_range {
        [0.0, 256.0 * step - 1.0, 256.0 * step - 1.0]
    } else {
        [16.0, 219.0, 224.0].map(|v| v * step)
    }
}

/// What a picture looks like in RGB.
pub fn to_rgba(picture: &Picture) -> RgbaImage {
    let mut out = RgbaImage::new(picture.size());
    let width = (out.size[0] as usize).max(1);
    let Some(first) = picture.plane(0) else { return out };
    let Layout::Yuv { chroma, bits, alpha } = picture.layout() else {
        let layout = picture.layout();
        out.pixels.par_chunks_mut(width).enumerate().for_each(|(y, row)| copy_rgba(layout, first, y, row));
        return out;
    };
    let (Some(u), Some(v)) = (picture.plane(1), picture.plane(2)) else { return out };
    let a = if alpha { picture.plane(3) } else { None };
    let [black, bright, colour] = range(picture.coding(), bits);
    let middle = f32::from(128_u16 << (bits - 8));
    let top = f32::from(u16::MAX >> (16 - bits));
    let [red, blue] = weights(picture.coding().matrix);
    let green = 1.0 - red - blue;

    out.pixels.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
        let mut line = [vec![0.0; width], vec![0.0; width], vec![0.0; width], vec![top; width]];
        let [line_y, line_u, line_v, line_a] = &mut line;
        samples(first, y, bits, line_y);
        colours(u, chroma, y, bits, line_u);
        colours(v, chroma, y, bits, line_v);
        if let Some(a) = a {
            samples(a, y, bits, line_a);
        }
        let lines = line_y.iter().zip(line_u.iter()).zip(line_v.iter()).zip(line_a.iter());
        for (pixel, (((y, u), v), a)) in row.iter_mut().zip(lines) {
            let y = (y - black) / bright;
            let r = y + (v - middle) / colour * 2.0 * (1.0 - red);
            let b = y + (u - middle) / colour * 2.0 * (1.0 - blue);
            let g = (y - red * r - blue * b) / green;
            *pixel = [r, g, b, a / top].map(whole);
        }
    });
    out
}

/// 0 to 1 as 0 to 65535, rounded. `as` stops at the ends.
fn whole(value: f32) -> u16 {
    (value * TOP + 0.5) as u16
}

fn copy_rgba(layout: Layout, plane: Plane<'_>, y: usize, out: &mut [[u16; 4]]) {
    match layout {
        Layout::Rgba8 => {
            let pixels = plane.row(y, 4).as_chunks::<4>().0;
            out.iter_mut().zip(pixels).for_each(|(o, p)| *o = p.map(|v| u16::from(v) * 257));
        }
        Layout::Rgba16 => {
            let pixels = plane.row(y, 8).as_chunks::<8>().0;
            for (o, [r0, r1, g0, g1, b0, b1, a0, a1]) in out.iter_mut().zip(pixels) {
                *o = [[*r0, *r1], [*g0, *g1], [*b0, *b1], [*a0, *a1]].map(u16::from_le_bytes);
            }
        }
        Layout::RgbaF16 => {
            let halves = plane.row(y, 8).as_chunks::<2>().0.as_chunks::<4>().0;
            let number = |v| whole(half::f16::from_le_bytes(v).to_f32());
            out.iter_mut().zip(halves).for_each(|(o, p)| *o = p.map(number));
        }
        _ => {
            let floats = plane.row(y, 16).as_chunks::<4>().0.as_chunks::<4>().0;
            out.iter_mut().zip(floats).for_each(|(o, p)| *o = p.map(|v| whole(f32::from_le_bytes(v))));
        }
    }
}

/// One row of a plane as numbers.
fn samples(plane: Plane<'_>, y: usize, bits: u8, out: &mut [f32]) {
    if bits > 8 {
        let row = plane.row(y, 2).as_chunks::<2>().0;
        out.iter_mut().zip(row).for_each(|(o, v)| *o = f32::from(u16::from_le_bytes(*v)));
    } else {
        out.iter_mut().zip(plane.row(y, 1)).for_each(|(o, v)| *o = f32::from(*v));
    }
}

/// One row of a colour plane at full size. Colour samples stand on every second pixel sideways, and, where they are
/// halved downwards too, between two rows.
fn colours(plane: Plane<'_>, chroma: Chroma, y: usize, bits: u8, out: &mut [f32]) {
    let narrow = plane.size[0] as usize;
    let mut row = vec![0.0; narrow];
    match chroma {
        Chroma::Full => return samples(plane, y, bits, out),
        Chroma::Half => samples(plane, y, bits, &mut row),
        Chroma::Quarter => {
            let other = if y.is_multiple_of(2) {
                (y / 2).saturating_sub(1)
            } else {
                (y / 2 + 1).min(plane.size[1] as usize - 1)
            };
            let mut far = vec![0.0; narrow];
            samples(plane, y / 2, bits, &mut row);
            samples(plane, other, bits, &mut far);
            row.iter_mut().zip(&far).for_each(|(near, far)| *near = *near * 0.75 + far * 0.25);
        }
    }
    for (x, o) in out.iter_mut().enumerate() {
        let here = row.get(x / 2).copied().unwrap_or_default();
        let next = row.get(x / 2 + 1).copied().unwrap_or(here);
        *o = if x % 2 == 0 { here } else { (here + next) / 2.0 };
    }
}

/// A picture as the ProRes encoder takes it, in 10 bits. `chroma` is `Half` or `Full`.
pub(crate) fn to_yuv(
    image: &RgbaImage,
    chroma: Chroma,
    alpha: bool,
    coding: Coding,
) -> Result<frame::Video, MediaError> {
    let format = match (chroma, alpha) {
        (Chroma::Full, true) => Pixel::YUVA444P10LE,
        (Chroma::Full, false) => Pixel::YUV444P10LE,
        _ => Pixel::YUV422P10LE,
    };
    let [width, height] = image.size;
    if image.pixels.len() != width as usize * height as usize || width == 0 || height == 0 {
        return Err(MediaError::Impossible("a picture without a size, or with too few pixels".into()));
    }
    let mut out = frame::Video::new(format, width, height);
    let [black, bright, colour] = range(coding, 10);
    let [red, blue] = weights(coding.matrix);
    let green = 1.0 - red - blue;
    let value = |v: u16| f32::from(v) / TOP;
    let light = move |p: &[u16; 4]| red * value(p[0]) + green * value(p[1]) + blue * value(p[2]);
    let of_blue = move |p: &[u16; 4]| (value(p[2]) - light(p)) / (2.0 * (1.0 - blue));
    let of_red = move |p: &[u16; 4]| (value(p[0]) - light(p)) / (2.0 * (1.0 - red));

    fill(&mut out, 0, image, |row, x| row.get(x).map_or(0.0, |p| black + bright * light(p)));
    if chroma == Chroma::Full {
        fill(&mut out, 1, image, |row, x| row.get(x).map_or(0.0, |p| 512.0 + colour * of_blue(p)));
        fill(&mut out, 2, image, |row, x| row.get(x).map_or(0.0, |p| 512.0 + colour * of_red(p)));
    } else {
        fill(&mut out, 1, image, |row, x| 512.0 + colour * halved(row, x, &of_blue));
        fill(&mut out, 2, image, |row, x| 512.0 + colour * halved(row, x, &of_red));
    }
    if alpha && chroma == Chroma::Full {
        fill(&mut out, 3, image, |row, x| row.get(x).map_or(0.0, |p| 1023.0 * value(p[3])));
    }
    Ok(out)
}

/// The colour that stands on pixel `2x`: half of its own and a quarter of each neighbour's.
fn halved(row: &[[u16; 4]], x: usize, of: &impl Fn(&[u16; 4]) -> f32) -> f32 {
    let at = |x: usize| row.get(x.min(row.len().saturating_sub(1))).map_or(0.0, of);
    at(2 * x) * 0.5 + (at((2 * x).saturating_sub(1)) + at(2 * x + 1)) * 0.25
}

fn fill(out: &mut frame::Video, plane: usize, image: &RgbaImage, value: impl Fn(&[[u16; 4]], usize) -> f32 + Sync) {
    let stride = out.stride(plane);
    let width = out.plane_width(plane) as usize;
    out.data_mut(plane).par_chunks_mut(stride).enumerate().for_each(|(y, bytes)| {
        let row = image.row(y);
        for (x, sample) in bytes.as_chunks_mut::<2>().0.iter_mut().take(width).enumerate() {
            *sample = ((value(row, x) + 0.5) as u16).min(1023).to_le_bytes();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patches() -> RgbaImage {
        // Broad patches, so halving the colour changes nothing inside them.
        let colours = [
            [65535, 0, 0, 65535],
            [0, 65535, 0, 65535],
            [0, 0, 65535, 32768],
            [65535, 65535, 65535, 65535],
            [0, 0, 0, 0],
            [32768, 32768, 32768, 1234],
            [50000, 20000, 10000, 60000],
        ];
        let mut image = RgbaImage::new([colours.len() as u32 * 8, 4]);
        for (i, pixel) in image.pixels.iter_mut().enumerate() {
            *pixel = colours[i % (colours.len() * 8) / 8];
        }
        image
    }

    #[test]
    fn colours_survive_the_way_to_yuv_and_back() {
        let image = patches();
        for matrix in [Matrix::Rec601, Matrix::Rec709, Matrix::Rec2020] {
            for (chroma, alpha, full_range) in
                [(Chroma::Half, false, false), (Chroma::Full, false, true), (Chroma::Full, true, false)]
            {
                let coding = Coding { matrix, full_range };
                let frame = to_yuv(&image, chroma, alpha, coding).unwrap();
                let picture = Picture::decoded(frame, Layout::Yuv { chroma, bits: 10, alpha }, coding).unwrap();
                let back = to_rgba(&picture);
                for (i, (old, new)) in image.pixels.iter().zip(&back.pixels).enumerate() {
                    if !(2..6).contains(&(i % 8)) {
                        continue;
                    }
                    // One step of 10 bits is 64; three of them come together in each colour.
                    let near = |a: u16, b: u16| a.abs_diff(b) <= 200;
                    assert!((0..3).all(|c| near(old[c], new[c])), "{matrix:?} {chroma:?}: {old:?} {new:?}");
                    assert!(if alpha { near(old[3], new[3]) } else { new[3] == 65535 });
                }
            }
        }
    }

    #[test]
    fn white_and_red_have_the_numbers_of_the_standard() {
        let frame = to_yuv(&patches(), Chroma::Full, false, Coding::default()).unwrap();
        let at = |plane: usize, x: usize| {
            let bytes = &frame.data(plane)[x * 2..];
            u16::from_le_bytes([bytes[0], bytes[1]])
        };
        // BT.709, 10 bits: white is 940 and 512, black 64, red 250, 409 and 960.
        assert_eq!([at(0, 28), at(1, 28), at(2, 28)], [940, 512, 512]);
        assert_eq!(at(0, 36), 64);
        assert_eq!([at(0, 4), at(1, 4), at(2, 4)], [250, 409, 960]);
    }

    #[test]
    fn a_smaller_picture_keeps_its_shape_and_colour() {
        let mut image = RgbaImage::new([400, 100]);
        image.pixels.fill([40000, 30000, 20000, 65535]);
        let small = image.smaller(100);
        assert_eq!(small.size, [100, 25]);
        assert!(small.pixels.iter().all(|p| *p == [40000, 30000, 20000, 65535]));
        assert_eq!(image.smaller(1000).size, [400, 100]);
    }
}
