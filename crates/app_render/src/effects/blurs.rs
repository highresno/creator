//! Blurs with a direction and through a lens, and the two effects that are made of a blur: glow and sharpen.

use super::Effect;
use super::gaussian_blur::Blur;
use super::tools::Outside;
use crate::passes::{Shader, shader};
use crate::picture::Picture;

/// A blur along a line is done twice: so many steps along all of it, then some along one of those steps.
const STEPS: f64 = 48.0;
const SMALL_STEPS: f64 = 16.0;
/// The largest opening the lens is drawn with, in texels. The work grows with its square.
const LARGEST_OPENING: f64 = 14.0;

fn with_room(effect: &mut Effect<'_>, picture: &Picture, outside: Outside, reach: [f64; 2]) -> Picture {
    if outside == Outside::Empty { effect.grown(picture, reach) } else { picture.clone() }
}

fn drawn_twice(
    effect: &mut Effect<'_>,
    shader: Shader,
    picture: &Picture,
    rows: impl Fn(f64, f64) -> Vec<[f64; 4]>,
) -> Picture {
    let once = effect.changed(shader, &rows(1.0, STEPS), picture);
    effect.changed(shader, &rows(1.0 / STEPS, SMALL_STEPS), &once)
}

pub fn directional(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let length = effect.number("length");
    if length * picture.detail < 0.5 {
        return None;
    }
    let (sin, cos) = effect.number("angle").to_radians().sin_cos();
    let line = [cos * length, sin * length];
    let outside = effect.blur_edges(picture);
    let start = with_room(effect, picture, outside, line.map(|n| n.abs() / 2.0));
    let [area, how] = effect.edge_rows(&start, &start.texture, outside);
    let ([x, y], [w, h]) = (line, start.covers());
    let rows = |part: f64, steps: f64| vec![[x / w * part, y / h * part, steps, 0.0], area, how];
    Some(drawn_twice(effect, shader!("effects/directional_blur"), &start, rows))
}

pub fn radial(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let strength = effect.share("strength");
    if strength <= 0.0 {
        return None;
    }
    let spins = effect.choice("radial_type") == "spin";
    let far = if spins { strength * std::f64::consts::FRAC_PI_2 } else { strength };
    let ([x, y], [mx, my]) = (effect.pair("center"), effect.middle());
    let center = [mx + x, my + y];
    let outside = effect.blur_edges(picture);
    let start = with_room(effect, picture, outside, smeared(picture, center, far, spins));
    let [area, how] = effect.edge_rows(&start, &start.texture, outside);
    let ([cx, cy], [ox, oy], [w, h]) = (center, start.origin, start.covers());
    let place = [(cx - ox) / w, (cy - oy) / h, w, h];
    let rows = |part: f64, steps: f64| vec![place, area, how, [far * part, f64::from(u8::from(spins)), steps, 0.0]];
    Some(drawn_twice(effect, shader!("effects/radial_blur"), &start, rows))
}

/// How far the corners are moved, across and down: at most twice the picture, for a centre that is far away.
fn smeared(picture: &Picture, [cx, cy]: [f64; 2], far: f64, spins: bool) -> [f64; 2] {
    let [left, top, right, bottom] = picture.edges();
    let mut out = [0.0_f64; 2];
    for (x, y) in [(left, top), (right, top), (right, bottom), (left, bottom)] {
        for i in -16..=16 {
            let part = f64::from(i) / 32.0 * far;
            let ([dx, dy], (sin, cos)) = ([x - cx, y - cy], part.sin_cos());
            let [px, py] =
                if spins { [dx * cos - dy * sin, dx * sin + dy * cos] } else { [dx * part.exp(), dy * part.exp()] };
            let [ox, oy] = out;
            out = [
                ox.max(left - (px + cx)).max(px + cx - right), //
                oy.max(top - (py + cy)).max(py + cy - bottom),
            ];
        }
    }
    let most = 2.0 * (right - left).max(bottom - top);
    out.map(|n| n.min(most))
}

pub fn lens(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let radius = effect.number("radius");
    if radius * picture.detail < 0.5 {
        return None;
    }
    let outside = effect.blur_edges(picture);
    let start = with_room(effect, picture, outside, [radius + 2.0; 2]);
    let texels = radius * start.detail;
    let times = (texels / LARGEST_OPENING).log2().ceil().max(0.0) as u32;
    let small = effect.halved(&start.texture, [times; 2]);
    let blades = effect.number("blades").round();
    let turn = effect.number("rotation").to_radians();
    let opening = [texels / f64::from(times).exp2(), if blades < 3.0 { 0.0 } else { blades }, turn];
    let ([radius, blades, turn], highlights) = (opening, effect.number("highlights"));
    let [area, how] = effect.edge_rows(&start, &small, outside);
    let rows = [[radius, blades, turn, highlights], area, how];
    let texture = effect.draw(shader!("effects/lens_blur"), &rows, &[&small], small.size());
    let texture = effect.full_size(texture, &start, outside);
    Some(Picture { texture, ..start })
}

/// The largest first.
pub fn glow_blurs(effect: &Effect<'_>) -> [Blur; 3] {
    [1.0, 0.45, 0.18].map(|part| Blur::even(effect.number("radius") * part, Outside::Empty))
}

pub fn glow(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let intensity = effect.number("intensity");
    if intensity <= 0.0 {
        return None;
    }
    let sizes = glow_blurs(effect);
    let [large, ..] = &sizes;
    let start = effect.grown(picture, large.reach());
    let bright = [effect.number("threshold"), effect.number("softness"), 0.0, 0.0];
    let bright = effect.changed(shader!("effects/glow_bright"), &[bright], &start);
    let [a, b, c] = sizes.map(|size| size.draw(effect, &bright).texture);
    let [red, green, blue, _] = effect.color("glow_color");
    let rows = [[red, green, blue, intensity]];
    Some(effect.changed_with(shader!("effects/glow"), &rows, &start, &[&a, &b, &c]))
}

pub fn sharpen(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let strength = effect.share("sharpen_strength");
    let blur = Blur::even(effect.number("radius"), Outside::Extend);
    if strength <= 0.0 || !blur.is_seen(picture) {
        return None;
    }
    let blurred = blur.draw(effect, picture);
    let rows = [[strength, effect.number("sharpen_threshold"), 0.0, 0.0]];
    Some(effect.changed_with(shader!("effects/sharpen"), &rows, picture, &[&blurred.texture]))
}
