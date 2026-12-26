//! Grade: light, colour, curves, the colours one by one, colour wheels, detail and a vignette, in that order whatever he
//! sets. The maths is that of Imagine, but nothing is measured in the picture: what is highlight, shadow or haze is fixed,
//! so a film does not flicker. Why: `docs/decisions/0031-grade.md`.

use super::Effect;
use super::gaussian_blur::{Blur, SIGMAS};
use super::tools::{Outside, Sides, wider};
use crate::passes::{Onto, Passes, Shader, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use app_project::Vignette;
use app_project::content::{CurveLine, Curves};
use app_project::schema::MIXED;
use std::sync::{Arc, LazyLock};

/// How finely a curve is written down for the card. The same number is in `colors.wgsl`.
const FINE: u32 = 1024;
/// Highlights and shadows, clarity and haze are found in a picture so many times smaller.
const SMALLER: u32 = 4;
/// How far a guided filter looks, as a part of the longest side of the layer: one sigma.
const TONE_REACH: f64 = 0.022;
const CLARITY_REACH: f64 = 0.012;
const TEXTURE_REACH: f64 = 0.002;
/// The smallest detail that counts as texture, in pixels.
const LEAST_TEXTURE: f64 = 1.5;
/// How large the parts are that haze is looked for in.
const HAZE_REACH: f64 = 1.0 / 60.0;
/// How much difference counts as an edge: in stops, and as he sees it.
const TONE_EDGE: f64 = 0.35;
const CLARITY_EDGE: f64 = 0.005;
/// The darkest the haze can be, so nothing is divided by nothing.
const LEAST_HAZE: f64 = 0.05;
/// What Whites and Blacks do to a grey: which of them, how much of it from -100 to 100, and then the grey that comes out
/// for each from 0 to 1, evenly apart. From Imagine, his own app (docs/licences.md).
static ENDS: LazyLock<Vec<Vec<f64>>> = LazyLock::new(|| {
    let numbers = |line: &str| line.split('\t').skip(2).filter_map(|n| n.parse().ok()).collect();
    include_str!("ends.tsv").lines().map(numbers).collect()
});
const WHEELS: [&str; 4] = ["wheel_shadows", "wheel_midtones", "wheel_highlights", "wheel_global"];

macro_rules! pass {
    ($name:literal) => {
        Shader {
            name: concat!("grade/", $name),
            code: concat!(
                include_str!("../../shaders/grade/parts.wgsl"),
                include_str!(concat!("../../shaders/grade/", $name, ".wgsl"))
            ),
        }
    };
}

/// What he has set, with every section that is off at rest.
#[derive(Debug, Clone, PartialEq)]
struct Set {
    exposure: f64,
    contrast: f64,
    highlights: f64,
    shadows: f64,
    whites: f64,
    blacks: f64,
    temperature: f64,
    tint: f64,
    vibrance: f64,
    saturation: f64,
    curves: Option<Arc<Curves>>,
    /// Hue, saturation and luminance of each of the eight.
    mixer: Option<[[f64; 4]; 8]>,
    /// What is added to red, green and blue, and light.
    wheels: Option<[[f64; 4]; 4]>,
    blending: f64,
    balance: f64,
    texture: f64,
    clarity: f64,
    dehaze: f64,
    haze: [f64; 3],
    /// How much, where it begins, how round, how soft.
    vignette: [f64; 4],
}

impl Set {
    fn of(effect: &Effect<'_>) -> Self {
        let is_on = |key: &str| effect.switch(key);
        let share = |on: bool, key: &str| if on { effect.share(key) } else { 0.0 };
        let [light, color, detail] = ["light_on", "color_on", "detail_on"].map(is_on);
        let [r, g, b, _] = effect.color("haze_color");
        let round = share(true, "vignette_roundness");
        let vignette = [share(is_on("vignette_on"), "vignette"), share(true, "vignette_midpoint"), round];
        let [much, begins, round] = vignette;
        Self {
            exposure: if light { effect.number("exposure") } else { 0.0 },
            contrast: share(light, "contrast"),
            highlights: share(light, "grade_highlights"),
            shadows: share(light, "grade_shadows"),
            whites: share(light, "grade_whites"),
            blacks: share(light, "grade_blacks"),
            temperature: share(color, "temperature"),
            tint: share(color, "tint"),
            vibrance: share(color, "vibrance"),
            saturation: share(color, "saturation"),
            curves: Some(effect.curves("curves")).filter(|c| is_on("curve_on") && !c.is_straight()),
            mixer: is_on("mixer_on").then(|| mixer(effect)).filter(|m| m.iter().flatten().any(|n| *n != 0.0)),
            wheels: is_on("wheels_on").then(|| wheels(effect)).filter(|w| w.iter().flatten().any(|n| *n != 0.0)),
            blending: effect.share("wheel_blending"),
            balance: effect.share("wheel_balance"),
            texture: share(detail, "grade_texture"),
            clarity: share(detail, "grade_clarity"),
            dehaze: share(detail, "grade_dehaze"),
            haze: [r, g, b].map(|n| n.clamp(LEAST_HAZE, 1.0)),
            vignette: [much, begins, round, effect.share("vignette_feather")],
        }
    }

    /// Light is multiplied with this: white balance and exposure.
    fn gain(&self) -> [f64; 3] {
        let e = self.exposure.exp2();
        [(1.0 + 0.35 * self.temperature) * e, (1.0 - 0.25 * self.tint) * e, (1.0 - 0.35 * self.temperature) * e]
    }

    fn has_tones(&self) -> bool {
        self.highlights != 0.0 || self.shadows != 0.0
    }

    fn has_ends(&self) -> bool {
        self.whites != 0.0 || self.blacks != 0.0
    }

    fn has_colors(&self) -> bool {
        let shares = [self.contrast, self.vibrance, self.saturation, self.texture, self.clarity, self.vignette[0]];
        let more = self.curves.is_some() || self.mixer.is_some() || self.wheels.is_some();
        more || self.has_ends() || shares.iter().any(|n| *n != 0.0)
    }
}

fn mixer(effect: &Effect<'_>) -> [[f64; 4]; 8] {
    let [what, colors] = MIXED;
    let mut rows = [[0.0; 4]; 8];
    for (row, color) in rows.iter_mut().zip(colors) {
        for (number, what) in row.iter_mut().zip(what) {
            *number = effect.share(&format!("mix_{what}_{color}"));
        }
    }
    rows
}

/// The angle is the hue, how far out is how much of it: 100 is all.
fn wheels(effect: &Effect<'_>) -> [[f64; 4]; 4] {
    WHEELS.map(|key| {
        let [x, y] = effect.pair(key).map(|n| n / 100.0);
        let much = x.hypot(y).min(1.0) * 0.3;
        let hue = app_color::hue_color(y.atan2(x).to_degrees().rem_euclid(360.0));
        let bright = app_color::brightness(hue);
        let [r, g, b] = hue.map(|n| (n - bright) * much);
        [r, g, b, effect.share(&format!("{key}_light"))]
    })
}

pub fn draw(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let set = Set::of(effect);
    let long = longest(effect);
    let gain = set.gain();
    let mut now = picture.clone();
    if set.dehaze != 0.0 || gain != [1.0; 3] {
        let haze = (set.dehaze != 0.0).then(|| haze(effect, picture, long, set.haze));
        let ([r, g, b], [x, y, z]) = (gain, set.haze);
        let more: Vec<&Texture> = haze.iter().map(|h| &*h.texture).collect();
        now = effect.changed_with(pass!("light"), &[[r, g, b, set.dehaze], [x, y, z, 0.0]], &now, &more);
    }
    if set.has_tones() {
        let line = guided(effect, &now, 0.0, long * TONE_REACH, TONE_EDGE);
        now = effect.changed_with(pass!("tone"), &[[set.highlights, set.shadows, 0.0, 0.0]], &now, &[&line.texture]);
    }
    if set.has_colors() {
        now = colors(effect, &now, long, &set);
    }
    (!Arc::ptr_eq(&now.texture, &picture.texture)).then_some(now)
}

fn longest(effect: &Effect<'_>) -> f64 {
    let [w, h] = effect.size();
    w.max(h)
}

fn colors(effect: &mut Effect<'_>, picture: &Picture, long: f64, set: &Set) -> Picture {
    let empty = effect.passes.room([1, 1]);
    effect.passes.clear(&empty);
    let clarity = (set.clarity != 0.0).then(|| guided(effect, picture, 1.0, long * CLARITY_REACH, CLARITY_EDGE));
    let texture = (set.texture != 0.0).then(|| {
        let bright = effect.changed(pass!("bright"), &[], picture);
        softened(effect, &bright, (long * TEXTURE_REACH).max(LEAST_TEXTURE))
    });
    let has_lines = set.curves.is_some() || set.has_ends();
    let lines = has_lines.then(|| lines(effect, set));
    let flag = |on: bool| f64::from(u8::from(on));
    let [w, h] = effect.size();
    let [much, begins, round, soft] = set.vignette;
    let Vignette { half, power, edge, .. } = Vignette::new([w, h], begins, round, soft);
    let mut rows = vec![
        [set.clarity, set.texture, set.contrast, set.vibrance],
        [set.saturation, set.whites, set.blacks, flag(set.curves.is_some())],
        [flag(set.mixer.is_some()), flag(set.wheels.is_some()), 0.15 + set.blending * 0.35, set.balance * 0.25],
        [half[0], half[1], power, much],
        effect.sides_in(picture),
        [w, h, edge[0], edge[1]],
    ];
    rows.extend(set.mixer.unwrap_or_default());
    rows.extend(set.wheels.unwrap_or_default());
    let of = |p: &Option<Picture>| p.as_ref().map_or_else(|| empty.clone(), |p| p.texture.clone());
    let (clarity, texture, lines) = (of(&clarity), of(&texture), lines.unwrap_or_else(|| empty.clone()));
    effect.changed_with(pass!("colors"), &rows, picture, &[&clarity, &texture, &lines])
}

/// The curves, and after them what Whites and Blacks do.
fn lines(effect: &mut Effect<'_>, set: &Set) -> Arc<Texture> {
    let straight = Arc::new(Curves::straight());
    let [all, red, green, blue] = set.curves.as_ref().unwrap_or(&straight).lines();
    let (whites, blacks) = ENDS.split_at(ENDS.len() / 2);
    let whites = grey_line(whites, set.whites * 100.0);
    // Film has more in its shadows than a photo, so this way it does a little more.
    let more = if set.blacks < 0.0 { 1.2 } else { 1.0 };
    let blacks = grey_line(blacks, set.blacks * 100.0 * more);
    let places = || (0..FINE).map(|i| f64::from(i) / f64::from(FINE - 1));
    let curves = places().map(|x| [&red, &green, &blue, &all].map(|line| line.at(x)));
    let ends = places().map(|x| [whites.at(x), blacks.at(x), 0.0, 1.0]);
    effect.passes.row_of(&curves.chain(ends).collect::<Vec<_>>())
}

fn grey_line(table: &[Vec<f64>], amount: f64) -> CurveLine {
    let last = table.len().saturating_sub(1);
    let row = ((amount.clamp(-100.0, 100.0) + 100.0) / 10.0).min(last as f64);
    let part = row.fract();
    let at = |i: usize| table.get(i.min(last)).into_iter().flatten().copied();
    let first = row.floor() as usize;
    let heights: Vec<_> = at(first).zip(at(first + 1)).map(|(a, b)| a + (b - a) * part).collect();
    let steps = heights.len().max(2) - 1;
    let points: Vec<_> = heights.iter().enumerate().map(|(i, y)| [i as f64 / steps as f64, *y]).collect();
    CurveLine::through(&points)
}

// ---------- pictures that are only looked things up in ----------

/// A picture so many times smaller of the same place. It is laid over the large one by where it is, not texel by texel.
fn smaller(effect: &mut Effect<'_>, shader: Shader, rows: &[[f64; 4]], picture: &Picture) -> Picture {
    let size = picture.texture.size().map(|n| n.div_ceil(SMALLER));
    let texture = effect.draw(shader, rows, &[&picture.texture], size);
    Picture { texture, detail: picture.detail / f64::from(SMALLER), ..picture.clone() }
}

/// `sigma` in pixels of the layer.
fn softened(effect: &mut Effect<'_>, picture: &Picture, sigma: f64) -> Picture {
    Blur::even(sigma * SIGMAS, Outside::Empty).draw(effect, picture)
}

/// A straight line over the brightness for each place, that follows edges and leaves out what is small: a guided filter
/// (He and others). `kind`: see `moments.wgsl`.
fn guided(effect: &mut Effect<'_>, picture: &Picture, kind: f64, sigma: f64, edge: f64) -> Picture {
    let moments = smaller(effect, pass!("moments"), &[[kind, 0.0, 0.0, 0.0]], picture);
    let around = softened(effect, &moments, sigma);
    let line = effect.changed(pass!("slope"), &[[edge, 0.0, 0.0, 0.0]], &around);
    softened(effect, &line, sigma)
}

/// How much haze there is, as a line over the brightness (He and others: in clear air something near is always dark).
fn haze(effect: &mut Effect<'_>, picture: &Picture, long: f64, [r, g, b]: [f64; 3]) -> Picture {
    let mut dark = smaller(effect, pass!("haze_dark"), &[[r, g, b, 0.0]], picture);
    let far = (long * HAZE_REACH * dark.detail).round().max(1.0);
    let [w, h] = dark.texture.size().map(f64::from);
    for way in [1.0, -1.0] {
        for step in [[1.0 / w, 0.0], [0.0, 1.0 / h]] {
            dark = effect.changed(pass!("haze_around"), &[[step[0], step[1], far, way]], &dark);
        }
    }
    let sigma = long * HAZE_REACH * 1.2;
    let blur =
        |effect: &mut Effect<'_>, picture: &Picture| Blur::even(sigma * SIGMAS, Outside::Extend).draw(effect, picture);
    let moments = effect.changed(pass!("haze_moments"), &[], &dark);
    let around = blur(effect, &moments);
    let line = effect.changed(pass!("haze_slope"), &[], &around);
    blur(effect, &line)
}

/// How far around what is looked at it needs to see.
pub fn needed(effect: &Effect<'_>, seen: Sides) -> Sides {
    let (set, long) = (Set::of(effect), longest(effect));
    // Everything is softened twice.
    let far = |on: bool, reach: f64| if on { long * reach * SIGMAS * 2.0 } else { 0.0 };
    let haze = far(set.dehaze != 0.0, HAZE_REACH * 2.0);
    let own = far(set.has_tones(), TONE_REACH) + far(set.clarity != 0.0 || set.texture != 0.0, CLARITY_REACH);
    wider(seen, [haze + own; 2])
}

/// Soft highlights, for a film that came without them because Grade was to reach all of its light.
pub fn soften(passes: &mut Passes, picture: &Picture) -> Picture {
    let texture = passes.room(picture.texture.size());
    passes.draw(shader!("grade/soften"), &[], &[&picture.texture], Onto::Nothing, &texture);
    Picture { texture, ..picture.clone() }
}
