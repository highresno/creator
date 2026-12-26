//! A colour while he picks it: hue, saturation and value of what the screen can show, how many stops brighter it is
//! than that, and how much of it there is. Hue and saturation stay when the colour itself has none, so nothing jumps.
//!
//! Outside, a colour is red, green, blue and alpha as the screen has them (the curve of sRGB). Above 1 is brighter
//! than white, on the same curve.

use crate::curve::{Curve, from_linear, to_linear};
use serde::{Deserialize, Serialize};

/// The most stops above white.
pub const STOPS: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picked {
    /// 0 to 360.
    pub hue: f64,
    pub saturation: f64,
    pub value: f64,
    /// Stops brighter than what the screen can show.
    pub stops: f64,
    pub alpha: f64,
}

/// The ways to say a colour in numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    #[default]
    Rgb,
    Hsv,
    Oklch,
    /// The light itself, as the picture is worked out with. May go over 1.
    Linear,
    /// Ink, by the plain sum. Without the profile of a printer it is only close.
    Cmyk,
}

/// One number of a model: its code name, its range and its decimals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Channel {
    pub code: &'static str,
    pub max: f64,
    pub decimals: u8,
}

const fn channel(code: &'static str, max: f64, decimals: u8) -> Channel {
    Channel { code, max, decimals }
}

impl Model {
    pub const ALL: [Self; 5] = [Self::Rgb, Self::Hsv, Self::Oklch, Self::Linear, Self::Cmyk];

    pub fn code(self) -> &'static str {
        match self {
            Self::Rgb => "rgb",
            Self::Hsv => "hsv",
            Self::Oklch => "oklch",
            Self::Linear => "linear",
            Self::Cmyk => "cmyk",
        }
    }

    pub fn channels(self) -> &'static [Channel] {
        const RGB: &[Channel] = &[channel("r", 255.0, 0), channel("g", 255.0, 0), channel("b", 255.0, 0)];
        const HSV: &[Channel] = &[channel("h", 360.0, 0), channel("s", 100.0, 0), channel("v", 100.0, 0)];
        const OKLCH: &[Channel] = &[channel("l", 1.0, 3), channel("c", 0.37, 3), channel("h", 360.0, 1)];
        const LINEAR: &[Channel] = &[channel("r", 1.0, 3), channel("g", 1.0, 3), channel("b", 1.0, 3)];
        const CMYK: &[Channel] =
            &[channel("c", 100.0, 0), channel("m", 100.0, 0), channel("y", 100.0, 0), channel("k", 100.0, 0)];
        match self {
            Self::Rgb => RGB,
            Self::Hsv => HSV,
            Self::Oklch => OKLCH,
            Self::Linear => LINEAR,
            Self::Cmyk => CMYK,
        }
    }
}

impl Picked {
    /// `before` = what he had: its hue and saturation stay where the new colour has none.
    pub fn of(color: [f64; 4], before: Option<Self>) -> Self {
        let [r, g, b, alpha] = color;
        let light = [r, g, b].map(|x| to_linear(Curve::Srgb, x.max(0.0)));
        let peak = light.into_iter().fold(0.0, f64::max);
        let stops = if peak > 1.0 + 1e-9 { peak.log2() } else { 0.0 };
        let scale = stops.exp2();
        Self { stops, alpha, hue: 0.0, saturation: 0.0, value: 0.0 }
            .with_screen(light.map(|x| from_linear(x / scale)), before)
    }

    /// Red, green, blue and alpha, as they are kept in a project.
    pub fn color(self) -> [f64; 4] {
        let [r, g, b] = match self.stops {
            0.0 => self.screen(),
            _ => self.light().map(from_linear),
        };
        [r, g, b, self.alpha]
    }

    /// What the screen shows of it: without what is brighter than white, and with all of it there.
    pub fn screen(self) -> [f64; 3] {
        from_hsv(self.hue, self.saturation, self.value)
    }

    fn light(self) -> [f64; 3] {
        self.screen().map(|x| to_linear(Curve::Srgb, x) * self.stops.exp2())
    }

    fn with_screen(self, rgb: [f64; 3], before: Option<Self>) -> Self {
        let (hue, saturation, value) = to_hsv(rgb.map(|x| x.clamp(0.0, 1.0)));
        let before = before.unwrap_or(Self { hue, saturation, ..self });
        Self {
            hue: if saturation > 0.0 && value > 0.0 { hue } else { before.hue },
            saturation: if value > 0.0 { saturation } else { before.saturation },
            value,
            ..self
        }
    }

    /// The numbers of a model, for [`Model::channels`].
    pub fn numbers(self, model: Model) -> Vec<f64> {
        match model {
            Model::Rgb => self.screen().map(|x| x * 255.0).to_vec(),
            Model::Hsv => vec![self.hue, self.saturation * 100.0, self.value * 100.0],
            Model::Oklch => to_oklch(self.screen().map(|x| to_linear(Curve::Srgb, x))).to_vec(),
            Model::Linear => self.light().to_vec(),
            Model::Cmyk => to_cmyk(self.screen()).to_vec(),
        }
    }

    /// With these numbers instead. Too few or too large ones are no colour: they are left as they were.
    #[must_use]
    pub fn with_numbers(self, model: Model, numbers: &[f64]) -> Self {
        let mut all = self.numbers(model);
        for (n, (slot, channel)) in numbers.iter().zip(all.iter_mut().zip(model.channels())) {
            let max = if model == Model::Linear { STOPS.exp2() } else { channel.max };
            *slot = n.clamp(0.0, max);
        }
        match (model, all.as_slice()) {
            (Model::Rgb, [r, g, b]) => self.with_screen([r / 255.0, g / 255.0, b / 255.0], Some(self)),
            (Model::Hsv, [h, s, v]) => Self { hue: *h, saturation: s / 100.0, value: v / 100.0, ..self },
            (Model::Oklch, [l, c, h]) => {
                let new = self.with_screen(of_oklch([*l, *c, *h]).map(|x| from_linear(x.clamp(0.0, 1.0))), Some(self));
                new.kept_hue(self)
            }
            (Model::Linear, [r, g, b]) => {
                let [r, g, b] = [*r, *g, *b].map(from_linear);
                Self::of([r, g, b, self.alpha], Some(self))
            }
            (Model::Cmyk, [c, m, y, k]) => {
                let rgb = [c, m, y].map(|ink| (1.0 - ink / 100.0) * (1.0 - k / 100.0));
                self.with_screen(rgb, Some(self))
            }
            _ => self,
        }
    }

    /// Counting back and forth leaves a trace of colour in a grey: that is no hue.
    fn kept_hue(self, before: Self) -> Self {
        if self.saturation < 1e-4 { Self { hue: before.hue, ..self } } else { self }
    }
}

/// How the value field writes a colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Written {
    #[default]
    Hex,
    Rgb,
    Hsl,
    Oklch,
    Linear,
    Cmyk,
}

impl Written {
    pub const ALL: [Self; 6] = [Self::Hex, Self::Rgb, Self::Hsl, Self::Oklch, Self::Linear, Self::Cmyk];

    pub fn code(self) -> &'static str {
        match self {
            Self::Hex => "hex",
            Self::Rgb => "rgb",
            Self::Hsl => "hsl",
            Self::Oklch => "oklch",
            Self::Linear => "linear",
            Self::Cmyk => "cmyk",
        }
    }

    #[must_use]
    pub fn next(self) -> Self {
        let at = Self::ALL.iter().position(|w| *w == self).unwrap_or(0);
        Self::ALL.get(at + 1).copied().unwrap_or_default()
    }

    fn model(self) -> Option<Model> {
        match self {
            Self::Hex | Self::Hsl => None,
            Self::Rgb => Some(Model::Rgb),
            Self::Oklch => Some(Model::Oklch),
            Self::Linear => Some(Model::Linear),
            Self::Cmyk => Some(Model::Cmyk),
        }
    }

    pub fn write(self, picked: Picked) -> String {
        let Some(model) = self.model() else {
            return match self {
                Self::Hsl => {
                    let [h, s, l] = to_hsl(picked);
                    format!("{h:.0} {s:.0}% {l:.0}%")
                }
                _ => hex(picked),
            };
        };
        let numbers = picked.numbers(model).into_iter().zip(model.channels());
        let words = numbers.map(|(n, c)| format!("{n:.*}", usize::from(c.decimals)));
        words.collect::<Vec<_>>().join(" ")
    }

    /// `None` = it is not a colour. A hex colour is read whatever is chosen: he may have copied it somewhere.
    pub fn read(self, typed: &str, now: Picked) -> Option<Picked> {
        let typed = typed.trim();
        if self == Self::Hex || typed.starts_with('#') {
            return read_hex(typed, now);
        }
        let parts = typed.split(|c: char| c.is_whitespace() || c == ',' || c == '%').filter(|p| !p.is_empty());
        let numbers = parts.map(|p| p.parse::<f64>().ok().filter(|n| n.is_finite())).collect::<Option<Vec<_>>>()?;
        if let Some(model) = self.model() {
            return (numbers.len() == model.channels().len()).then(|| now.with_numbers(model, &numbers));
        }
        let [h, s, l] = <[f64; 3]>::try_from(numbers).ok()?;
        let (s, l) = ((s / 100.0).clamp(0.0, 1.0), (l / 100.0).clamp(0.0, 1.0));
        let value = l + s * l.min(1.0 - l);
        let saturation = if value > 0.0 { 2.0 * (1.0 - l / value) } else { now.saturation };
        Some(Picked { hue: h.rem_euclid(360.0), saturation, value, ..now })
    }
}

/// `#RRGGBB`, with two more letters when something shows through. Without what is brighter than white.
pub fn hex(picked: Picked) -> String {
    let [r, g, b] = picked.screen().map(byte);
    let a = byte(picked.alpha);
    if a == u8::MAX { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{r:02X}{g:02X}{b:02X}{a:02X}") }
}

fn byte(x: f64) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// `#abc`, `#aabbcc`, both also with alpha, and both without the `#`. The stops it had stay.
fn read_hex(typed: &str, now: Picked) -> Option<Picked> {
    let digits =
        typed.strip_prefix('#').unwrap_or(typed).chars().map(|c| c.to_digit(16)).collect::<Option<Vec<_>>>()?;
    let bytes: Vec<u32> = match digits.len() {
        3 | 4 => digits.iter().map(|d| d * 17).collect(),
        6 | 8 => digits.as_chunks::<2>().0.iter().map(|p| p.iter().fold(0, |sum, d| sum * 16 + d)).collect(),
        _ => return None,
    };
    let parts: Vec<f64> = bytes.iter().map(|b| f64::from(*b) / 255.0).collect();
    let [r, g, b, rest @ ..] = parts.as_slice() else { return None };
    let alpha = rest.first().copied().unwrap_or(now.alpha);
    Some(Picked { alpha, ..now }.with_screen([*r, *g, *b], Some(now)))
}

/// The purest colour of a hue in degrees, as he sees it.
pub fn hue_color(hue: f64) -> [f64; 3] {
    from_hsv(hue, 1.0, 1.0)
}

fn from_hsv(hue: f64, saturation: f64, value: f64) -> [f64; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + hue / 60.0) % 6.0;
        value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

fn to_hsv([r, g, b]: [f64; 3]) -> (f64, f64, f64) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let span = max - min;
    let sixth = if span <= 0.0 {
        0.0
    } else if max == r {
        (g - b) / span
    } else if max == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    ((sixth * 60.0).rem_euclid(360.0), if max > 0.0 { span / max } else { 0.0 }, max)
}

fn to_hsl(picked: Picked) -> [f64; 3] {
    let light = picked.value * (1.0 - picked.saturation / 2.0);
    let room = light.min(1.0 - light);
    let saturation = if room > 0.0 { (picked.value - light) / room } else { 0.0 };
    [picked.hue, saturation * 100.0, light * 100.0]
}

fn to_cmyk(rgb: [f64; 3]) -> [f64; 4] {
    let white = rgb.into_iter().fold(0.0, f64::max);
    let ink = rgb.map(|x| if white > 0.0 { (white - x) / white * 100.0 } else { 0.0 });
    let [c, m, y] = ink;
    [c, m, y, (1.0 - white) * 100.0]
}

fn times(rows: [[f64; 3]; 3], by: [f64; 3]) -> [f64; 3] {
    rows.map(|row| row.iter().zip(by).map(|(a, b)| a * b).sum())
}

/// A colour of the screen with another lightness for the eye, from 0 to 1. What it is beside that stays.
pub fn with_lightness(screen: [f64; 3], change: impl Fn(f64) -> f64) -> [f64; 3] {
    let [lightness, chroma, hue] = to_oklch(screen.map(|x| to_linear(Curve::Srgb, x)));
    of_oklch([change(lightness), chroma, hue]).map(from_linear)
}

/// Bjorn Ottosson's OKLab, as lightness, chroma and hue.
pub(crate) fn to_oklch(light: [f64; 3]) -> [f64; 3] {
    let cones = times(
        [
            [0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9],
            [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
            [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
        ],
        light,
    )
    .map(f64::cbrt);
    let [l, a, b] = times(
        [
            [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
            [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
            [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
        ],
        cones,
    );
    [l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0)]
}

pub(crate) fn of_oklch([l, chroma, hue]: [f64; 3]) -> [f64; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    let cones = times(
        [
            [1.0, 0.396_337_777_4, 0.215_803_757_3],
            [1.0, -0.105_561_345_8, -0.063_854_172_8],
            [1.0, -0.089_484_177_5, -1.291_485_548_0],
        ],
        [l, chroma * cos, chroma * sin],
    )
    .map(|x| x.powi(3));
    times(
        [
            [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
            [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
            [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701_0],
        ],
        cones,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORANGE: [f64; 4] = [1.0, 138.0 / 255.0, 61.0 / 255.0, 1.0];

    fn near(a: &[f64], b: &[f64], by: f64) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by), "{a:?} is not {b:?}");
    }

    #[test]
    fn a_colour_comes_back_as_it_was() {
        for color in [ORANGE, [0.0, 0.0, 0.0, 0.5], [0.3, 0.3, 0.3, 1.0], [0.1, 0.9, 0.4, 0.0], [3.0, 1.5, 0.2, 1.0]] {
            near(&Picked::of(color, None).color(), &color, 1e-6);
        }
    }

    #[test]
    fn every_model_gives_back_the_colour_it_was_given() {
        let picked = Picked::of(ORANGE, None);
        for model in Model::ALL {
            let again = Picked::of([0.2, 0.2, 0.9, 1.0], None).with_numbers(model, &picked.numbers(model));
            near(&again.color(), &ORANGE, 1e-4);
        }
    }

    #[test]
    fn known_colours_have_known_numbers() {
        let orange = Picked::of(ORANGE, None);
        near(&orange.numbers(Model::Rgb), &[255.0, 138.0, 61.0], 1e-6);
        near(&orange.numbers(Model::Oklch), &[0.7510, 0.1726, 50.8], 0.6);
        near(&orange.numbers(Model::Cmyk), &[0.0, 45.9, 76.1, 0.0], 0.1);
        near(&Picked::of([1.0; 4], None).numbers(Model::Oklch)[..2], &[1.0, 0.0], 1e-3);
    }

    #[test]
    fn grey_and_black_keep_the_hue_he_had() {
        let blue = Picked { hue: 220.0, saturation: 0.8, value: 0.9, stops: 0.0, alpha: 1.0 };
        let black = Picked::of([0.0, 0.0, 0.0, 1.0], Some(blue));
        assert_eq!((black.hue, black.saturation), (220.0, 0.8));
        let grey = blue.with_numbers(Model::Oklch, &[0.6, 0.0, 220.0]);
        assert_eq!(grey.hue, 220.0);
    }

    #[test]
    fn brighter_than_white_is_counted_in_stops() {
        let bright = Picked { stops: 2.0, ..Picked::of(ORANGE, None) };
        near(&bright.numbers(Model::Linear)[..1], &[4.0], 1e-6);
        assert_eq!(hex(bright), "#FF8A3D");
        let back = Picked::of(bright.color(), None);
        near(&[back.stops], &[2.0], 1e-6);
    }

    #[test]
    fn what_he_types_keeps_what_it_says_nothing_about() {
        let now = Picked { stops: 1.5, alpha: 0.4, ..Picked::of(ORANGE, None) };
        for (written, typed) in [(Written::Hex, "3366ff"), (Written::Hsl, "220 100 60"), (Written::Rgb, "51 102 255")] {
            let typed = written.read(typed, now).unwrap();
            assert_eq!((typed.stops, typed.alpha), (1.5, 0.4), "{written:?}");
            assert!((typed.hue - 225.0).abs() < 6.0, "{written:?}: {}", typed.hue);
        }
        assert_eq!(Written::Hex.read("3366ff80", now).unwrap().stops, 1.5);
    }

    #[test]
    fn what_he_types_is_read_as_it_is_written() {
        let orange = Picked::of(ORANGE, None);
        for written in Written::ALL {
            let again = written.read(&written.write(orange), Picked::of([0.0, 0.0, 1.0, 1.0], None)).unwrap();
            near(&again.color(), &ORANGE, 0.006);
        }
        assert_eq!(hex(Written::Hex.read("f80", orange).unwrap()), "#FF8800");
        assert_eq!(hex(Written::Hex.read("#ff880080", orange).unwrap()), "#FF880080");
        for wrong in ["", "#12", "red", "#gg0000", "1 2"] {
            assert_eq!(Written::Hex.read(wrong, orange), None, "{wrong}");
            assert_eq!(Written::Rgb.read(wrong, orange), None, "{wrong}");
        }
    }
}
