//! Effects that change the colour of each texel by itself. They count in display values, black 0 and white 1, and light
//! above white is never cut off. Exposure and white balance are about light, so they work on that.

use super::Effect;
use crate::passes::shader;
use crate::picture::Picture;
use app_project::content::{Between, CurveLine};

/// How finely a curve or a gradient is written down for the card.
const FINE: u32 = 4096;

fn places() -> impl Iterator<Item = f64> {
    (0..FINE).map(|i| f64::from(i) / f64::from(FINE - 1))
}

pub fn curves(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let curves = effect.curves("curves");
    if curves.is_straight() {
        return None;
    }
    let [all, red, green, blue] = curves.lines();
    let at = |x| [&red, &green, &blue, &all].map(|line: &CurveLine| line.at(x));
    let heights: Vec<_> = places().map(at).collect();
    let heights = effect.passes.row_of(&heights);
    Some(effect.changed_with(shader!("effects/curves"), &[], picture, &[&heights]))
}

/// The colours of the ramp of an effect, from left to right.
pub fn ramp(effect: &mut Effect<'_>) -> std::sync::Arc<crate::recorded::Texture> {
    let (ramp, between) = (effect.gradient("ramp"), Between::of(&effect.choice("ramp_between")));
    let colors: Vec<_> = places().map(|at| ramp.color_at(at, between)).collect();
    effect.passes.row_of(&colors)
}

pub fn gradient_map(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let ramp = ramp(effect);
    Some(effect.changed_with(shader!("effects/gradient_map"), &[], picture, &[&ramp]))
}

pub fn map_range(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let range = ["from_min", "from_max", "to_min", "to_max"].map(|param| effect.number(param));
    let between = effect.place_of("range_between", &["linear", "stepped", "smooth", "smoother"]);
    let rows = [range, [between, effect.number("steps").round(), effect.flag("clamp"), 0.0]];
    Some(effect.changed(shader!("effects/map_range"), &rows, picture))
}

pub fn hue_saturation(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let shares = ["saturation", "vibrance", "lightness"].map(|param| effect.share(param));
    let (hue, [saturation, vibrance, lightness]) = (effect.number("hue") / 360.0, shares);
    let row = [hue, saturation, vibrance, lightness];
    if row == [0.0, 1.0, 0.0, 0.0] {
        return None;
    }
    Some(effect.changed(shader!("effects/hue_saturation"), &[row], picture))
}

pub fn exposure(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let [stops, offset, gamma] = ["exposure", "exposure_offset", "exposure_gamma"].map(|param| effect.number(param));
    let row = [stops.exp2(), offset, 1.0 / gamma.max(0.01), 0.0];
    if row == [1.0, 0.0, 1.0, 0.0] {
        return None;
    }
    Some(effect.changed(shader!("effects/exposure"), &[row], picture))
}

pub fn brightness_contrast(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let (brightness, contrast) = (effect.share("brightness"), effect.share("contrast"));
    let steep = if contrast < 0.0 { 1.0 + contrast } else { 1.0 / (1.0 - contrast).max(0.004) };
    if brightness == 0.0 && contrast == 0.0 {
        return None;
    }
    Some(effect.changed(shader!("effects/brightness_contrast"), &[[brightness, steep, 0.0, 0.0]], picture))
}

/// Lift moves the dark end, gamma the middle, gain the bright end. Their colours only tint: any grey is no tint.
pub fn color_balance(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let tint = |param: &str| {
        let [r, g, b, _] = effect.color(param);
        [r, g, b].map(|n| n - app_color::brightness([r, g, b]))
    };
    let [lift, gamma, gain] = ["lift", "gamma", "gain"].map(|param| effect.number(param));
    let row = |[r, g, b]: [f64; 3]| [r, g, b, 0.0];
    let rows = [
        row(tint("lift_color").map(|t| lift + t * 0.5)),
        row(tint("gamma_color").map(|t| 1.0 / (gamma * (1.0 + t)).max(0.01))),
        row(tint("gain_color").map(|t| gain * (1.0 + t))),
    ];
    let still = [[0.0; 3], [1.0; 3], [1.0; 3]].map(row);
    let is_still = rows.iter().flatten().zip(still.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-9);
    if is_still { None } else { Some(effect.changed(shader!("effects/color_balance"), &rows, picture)) }
}

/// Warmer or colder, and greener or more magenta, and just as bright.
pub fn white_balance(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let (warm, tint) = (effect.share("temperature"), effect.share("tint"));
    if warm == 0.0 && tint == 0.0 {
        return None;
    }
    let times = [warm * 0.6 + tint * 0.2, tint * -0.4, warm * -0.9 + tint * 0.2].map(f64::exp2);
    let [r, g, b] = times.map(|n| n / app_color::brightness(times));
    Some(effect.changed(shader!("effects/white_balance"), &[[r, g, b, 0.0]], picture))
}

pub fn invert(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let what = [effect.flag("invert_color"), effect.flag("invert_alpha"), 0.0, 0.0];
    if what == [0.0; 4] {
        return None;
    }
    let rows = [what, effect.sides_in(picture)];
    Some(effect.changed(shader!("effects/invert"), &rows, picture))
}

pub fn posterize(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let steps = effect.number("steps").round().max(2.0);
    Some(effect.changed(shader!("effects/posterize"), &[[steps, 0.0, 0.0, 0.0]], picture))
}
