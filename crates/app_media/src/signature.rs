//! What a picture looks like in a few numbers. The film that was written is read again, and each of its pictures must
//! have the numbers of the one that was sent: then none is missing, broken, or in the place of another.

use crate::convert::{RgbaImage, to_rgba};
use crate::picture::{Layout, Matrix, Picture, Plane};
use rayon::prelude::*;

const ACROSS: usize = 12;
const DOWN: usize = 8;
/// Every so many pixels is enough to know a picture again.
const EVERY: usize = 4;

/// The middle colour of each part of the picture: light, and the two colour differences.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Signature(Vec<[f32; 3]>);

impl Signature {
    pub fn of_image(image: &RgbaImage, matrix: Matrix) -> Self {
        let [red, blue] = matrix.weights().map(|n| n as f32);
        let width = image.size[0] as usize;
        Self::gathered(image.size, |x, y| {
            let [r, g, b, _] = image.pixels.get(y * width + x)?.map(|v| f32::from(v) / 65_535.0);
            let light = red * r + (1.0 - red - blue) * g + blue * b;
            Some([light, (b - light) / (2.0 * (1.0 - blue)), (r - light) / (2.0 * (1.0 - red))])
        })
    }

    pub fn of_picture(picture: &Picture) -> Self {
        let coding = picture.coding();
        let planes = [0, 1, 2].map(|i| picture.plane(i));
        let (Layout::Yuv { chroma, bits, .. }, [Some(light), Some(u), Some(v)]) = (picture.layout(), planes) else {
            return Self::of_image(&to_rgba(picture), coding.matrix);
        };
        let [black, bright, colour] = coding.range(bits).map(|n| n as f32);
        let middle = f32::from(128_u16 << (bits - 8));
        let [right, down] = chroma.shift();
        Self::gathered(picture.size(), |x, y| {
            let far = |plane| sample(plane, x >> right, y >> down, bits).map(|n| (n - middle) / colour);
            Some([(sample(light, x, y, bits)? - black) / bright, far(u)?, far(v)?])
        })
    }

    fn gathered([width, height]: [u32; 2], at: impl Fn(usize, usize) -> Option<[f32; 3]> + Sync) -> Self {
        let (width, height) = (width as usize, height as usize);
        let part = |n: usize, of: usize, long: usize| (n * long / of..(n + 1) * long / of).step_by(EVERY);
        let cell = |cell: usize| {
            let (mut sum, mut count) = ([0.0_f64; 3], 0.0);
            for y in part(cell / ACROSS, DOWN, height) {
                for texel in part(cell % ACROSS, ACROSS, width).filter_map(|x| at(x, y)) {
                    sum.iter_mut().zip(texel).for_each(|(s, t)| *s += f64::from(t));
                    count += 1.0;
                }
            }
            sum.map(|s| (s / f64::max(count, 1.0)) as f32)
        };
        Self((0..ACROSS * DOWN).into_par_iter().map(cell).collect())
    }

    /// How far off it is, 0 = the same and 1 = black for white: on the whole, and in the part that is worst.
    pub fn off(&self, other: &Self) -> [f32; 2] {
        let far = |(a, b): (&[f32; 3], &[f32; 3])| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        let all: Vec<f32> = self.0.iter().zip(&other.0).map(far).collect();
        [all.iter().sum::<f32>() / all.len().max(1) as f32, all.iter().copied().fold(0.0, f32::max)]
    }

    /// Is this the picture that was sent? A small film is allowed to be further off: it was packed hard.
    pub fn is_like(&self, sent: &Self, is_small: bool) -> bool {
        let [whole, worst] = self.off(sent);
        let [most, most_there] = if is_small { [0.06, 0.3] } else { [0.02, 0.1] };
        whole <= most && worst <= most_there
    }
}

fn sample(plane: Plane<'_>, x: usize, y: usize, bits: u8) -> Option<f32> {
    let at = |i: usize| plane.bytes.get(y * plane.stride + i).copied();
    if bits > 8 { Some(f32::from(u16::from_le_bytes([at(x * 2)?, at(x * 2 + 1)?]))) } else { at(x).map(f32::from) }
}

/// The numbers mean the same whether they come from the picture that was sent or from the film.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::to_yuv;
    use crate::picture::Coding;
    use app_media_ffi::ffmpeg::format::Pixel;

    fn image(part: usize) -> RgbaImage {
        let mut image = RgbaImage::new([96, 64]);
        for (i, pixel) in image.pixels.iter_mut().enumerate() {
            let is_in = i % 96 / 8 == part;
            *pixel = if is_in { [60_000, 9000, 2000, 65_535] } else { [20_000, 30_000, 40_000, 65_535] };
        }
        image
    }

    #[test]
    fn a_picture_is_known_again_and_another_one_is_not() {
        let coding = Coding::default();
        let sent = Signature::of_image(&image(3), coding.matrix);
        for (format, chroma, bits) in [
            (Pixel::YUV420P, crate::Chroma::Quarter, 8),
            (Pixel::YUV422P10LE, crate::Chroma::Half, 10),
            (Pixel::YUV444P10LE, crate::Chroma::Full, 10),
        ] {
            let frame = to_yuv(&image(3), format, coding).unwrap();
            let layout = Layout::Yuv { chroma, bits, alpha: false };
            let back = Signature::of_picture(&Picture::decoded(frame, layout, coding).unwrap());
            assert!(back.is_like(&sent, false), "{format:?}: {:?}", back.off(&sent));
        }
        let moved = Signature::of_image(&image(4), coding.matrix);
        assert!(!moved.is_like(&sent, true), "{:?}", moved.off(&sent));
    }
}
