//! The one colour that says what a picture is, for the label of its clip.

use crate::curve::{Curve, from_linear, to_linear};
use crate::picked::{of_oklch, to_oklch};

/// This many hues are told apart.
const HUES: usize = 36;
/// Fewer pixels are enough to know.
const LOOKED_AT: usize = 1024;
/// Less colour than this is grey.
const GREY: f64 = 0.04;
/// With less colour than this a label would look grey.
const LEAST: f64 = 0.06;
/// A picture with fewer pixels of any colour, of all of them, is a grey one.
const FEW: f64 = 0.05;

/// How light and how strong label colours are, so that a name can be read on each of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelTone {
    lightness: f64,
    most: f64,
}

impl LabelTone {
    /// As light as these are together, and never stronger than the strongest.
    pub fn of(labels: &[[f64; 3]]) -> Self {
        let all = labels.iter().map(|c| to_oklch(c.map(|x| to_linear(Curve::Srgb, x))));
        let (sum, most) = all.fold((0.0, 0.0_f64), |(sum, most), [l, chroma, _]| (sum + l, most.max(chroma)));
        Self { lightness: sum / labels.len().max(1) as f64, most }
    }
}

/// The hue there is most of, in the tone of a label. `rgba` = 8 bits each, multiplied with alpha. `None` = a grey one.
pub fn main_color(rgba: &[u8], tone: LabelTone) -> Option<[f64; 3]> {
    let pixels = rgba.as_chunks::<4>().0;
    // Not a whole number of steps in a row, or only some of its columns would be seen.
    let step = (pixels.len() / LOOKED_AT).max(1) | 1;
    let mut hues = [(0.0, [0.0; 2], 0.0); HUES];
    let (mut seen, mut colored) = (0.0, 0.0);
    for pixel in pixels.iter().step_by(step).filter(|p| p[3] >= 128) {
        seen += 1.0;
        let alpha = f64::from(pixel[3]);
        let screen = [pixel[0], pixel[1], pixel[2]].map(|c| (f64::from(c) / alpha).min(1.0));
        let [_, chroma, hue] = to_oklch(screen.map(|x| to_linear(Curve::Srgb, x)));
        if chroma < GREY {
            continue;
        }
        colored += 1.0;
        let (sin, cos) = hue.to_radians().sin_cos();
        if let Some((amount, [a, b], count)) = hues.get_mut((hue / 360.0 * HUES as f64) as usize % HUES) {
            *amount += chroma;
            *a += chroma * cos;
            *b += chroma * sin;
            *count += 1.0;
        }
    }
    if colored == 0.0 || colored < seen * FEW {
        return None;
    }
    let (_, [a, b], count) = hues.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    let chroma = (a.hypot(b) / count).max(LEAST).min(tone.most);
    Some(of_oklch([tone.lightness, chroma, b.atan2(a).to_degrees()]).map(from_linear))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TONE: LabelTone = LabelTone { lightness: 0.7, most: 0.15 };

    fn picture(parts: &[([u8; 4], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|(color, count)| color.repeat(*count)).collect()
    }

    #[test]
    fn the_colour_there_is_most_of_wins_and_is_as_light_as_a_label() {
        let mostly_blue =
            picture(&[([10, 10, 90, 255], 3000), ([200, 30, 20, 255], 900), ([128, 128, 128, 255], 9000)]);
        let [r, g, b] = main_color(&mostly_blue, TONE).expect("it has colours");
        assert!(b > r && b > g, "{r} {g} {b}");
        let light = to_oklch([r, g, b].map(|x| to_linear(Curve::Srgb, x)))[0];
        assert!((light - 0.7).abs() < 0.05, "{light}");
    }

    #[test]
    fn a_grey_picture_and_an_empty_one_have_none() {
        assert_eq!(main_color(&picture(&[([90, 90, 90, 255], 5000), ([255, 0, 0, 255], 20)]), TONE), None);
        assert_eq!(main_color(&picture(&[([0, 0, 0, 0], 5000)]), TONE), None);
        assert_eq!(main_color(&[], TONE), None);
    }
}
