//! Exact up to a sigma of 6 texels. Above that the picture is halved until the rest is small, and what the halving
//! blurred already is taken off, so the look is the same and a radius that is animated does not jump.

use super::Effect;
use crate::passes::shader;
use crate::picture::Picture;

const LARGEST_SIGMA: f64 = 6.0;
/// The radius he sets is three sigma: where the blur has all but faded.
const SIGMAS: f64 = 3.0;
/// How far the shader reaches, in sigma.
const REACH: f64 = 3.5;
/// Below this nothing can be seen.
const SMALLEST_SIGMA: f64 = 0.15;

pub fn draw(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let radius = effect.number("radius");
    let sigma = radius * picture.detail / SIGMAS;
    if sigma < SMALLEST_SIGMA {
        return None;
    }
    let dimensions = effect.choice("dimensions");
    let along = [dimensions != "vertical", dimensions != "horizontal"];
    let edges = effect.choice("edges");
    // Not cut at the layer: nothing lies outside it, and the blur runs on until it has faded.
    let runs_on = !(effect.on_adjustment && edges != "transparent" || effect.switch("clip"));
    let grown = if runs_on && !effect.on_adjustment {
        effect.grown(picture, along.map(|on| if on { radius * REACH / SIGMAS } else { 0.0 }))
    } else {
        picture.clone()
    };
    let mode = match edges.as_str() {
        _ if runs_on => 2.0,
        "transparent" => 3.0,
        "mirror" => 1.0,
        _ => 0.0,
    };
    let full = grown.texture.size();
    let halvings = along.map(|on| if on { halvings(sigma) } else { 0 });
    let [[mut w, mut h], [across, down]] = [full, halvings];
    let mut now = grown.texture.clone();
    for i in 0..across.max(down) {
        w = if i < across { w.div_ceil(2) } else { w };
        h = if i < down { h.div_ceil(2) } else { h };
        now = effect.draw(shader!("copy"), &[], &[&now], [w, h]);
    }
    let texel = [1.0 / f64::from(w), 1.0 / f64::from(h)];
    let covers = grown.covers();
    let [left, top, right, bottom] = effect.area;
    let area = [
        (left - grown.origin[0]) / covers[0],
        (top - grown.origin[1]) / covers[1],
        (right - grown.origin[0]) / covers[0],
        (bottom - grown.origin[1]) / covers[1],
    ];
    let on_display = f64::from(u8::from(!effect.switch("linear_light")));
    let last = [texel[0] / 2.0, texel[1] / 2.0, on_display, 0.0];
    let ways = [([texel[0], 0.0], across, along[0]), ([0.0, texel[1]], down, along[1])];
    for ([x, y], times, _) in ways.into_iter().filter(|(_, _, on)| *on) {
        let rows = [[x, y, left_over(sigma, times), mode], area, last];
        now = effect.draw(shader!("blur"), &rows, &[&now], [w, h]);
    }
    if !effect.switch("blur_alpha") {
        now = effect.draw(shader!("keep_alpha"), &[], &[&grown.texture, &now], full);
    } else if now.size() != full {
        now = effect.draw(shader!("copy"), &[], &[&now], full);
    }
    Some(Picture { texture: now, ..grown })
}

fn halvings(sigma: f64) -> u32 {
    (sigma / LARGEST_SIGMA).log2().ceil().max(0.0) as u32
}

/// The sigma still to do, in texels of the halved picture. Halving n times and scaling up again blurs too.
fn left_over(sigma: f64, times: u32) -> f64 {
    let four = 4f64.powi(times as i32);
    let done = if times == 0 { 0.0 } else { 0.25 * (four - 1.0) / 3.0 + four / 6.0 };
    (sigma * sigma - done).max(0.04).sqrt() / 2f64.powi(times as i32)
}
