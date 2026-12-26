//! Keying: making a part of the picture see-through, and cleaning up its edges.

use super::Effect;
use super::gaussian_blur::Blur;
use super::tools::Outside;
use crate::passes::shader;
use crate::picture::Picture;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

/// The strongest of red, green and blue in the key colour is what the screen is made of.
pub fn chroma_key(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let key @ [red, green, blue, _] = effect.color("key_color");
    let screen = if red >= green && red >= blue { 0.0 } else { f64::from(1 + u8::from(blue > green)) };
    let how = [effect.share("key_gain"), effect.number("key_balance"), effect.share("despill"), screen];
    let matte = effect.place_of("key_view", &["result", "matte"]);
    let whole = f64::from(u8::from(effect.is_whole));
    let rows = [key, how, [effect.number("key_black"), effect.number("key_white"), matte, whole]];
    Some(effect.changed(shader!("effects/chroma_key"), &rows, picture))
}

pub fn luma_key(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let row = [effect.number("luma_low"), effect.number("luma_high"), effect.flag("luma_invert"), 0.0];
    Some(effect.changed(shader!("effects/luma_key"), &[row], picture))
}

pub fn spill_suppressor(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let spill = effect.place_of("spill_color", &["red", "green", "blue"]);
    let row = [effect.share("spill_strength"), effect.number("key_balance"), spill, 0.0];
    Some(effect.changed(shader!("effects/spill_suppressor"), &[row], picture))
}

/// Up to here every texel along the line is looked at. Beyond it, steps as long as this.
const NEAR: f64 = 12.0;

pub fn shrink_grow_matte(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let size = effect.number("matte_size");
    let feather = Blur::even(effect.number("matte_feather"), Outside::Empty);
    let far = size.abs() * picture.detail;
    if far < 0.05 && !feather.is_seen(picture) {
        return None;
    }
    // It shrinks away from what is see-through, not from the edge of the picture: somebody cut off by the frame stays.
    let start = effect.grown(picture, [size.max(0.0); 2]);
    let matte = reached(effect, &start, size * picture.detail);
    let start = effect.grown(&start, feather.reach());
    let matte = effect.moved(&matte, &start);
    let matte = feather.draw(effect, &matte);
    Some(effect.changed_with(shader!("effects/matte"), &[], &start, &[&matte.texture]))
}

/// The matte grown, or shrunk, by so many texels, with the colours it grew from.
pub(super) fn reached(effect: &mut Effect<'_>, picture: &Picture, by: f64) -> Picture {
    let (mut matte, far) = (picture.clone(), by.abs());
    if far < 0.05 {
        return matte;
    }
    let [w, h] = matte.texture.size().map(f64::from);
    let lowest = f64::from(u8::from(by < 0.0));
    // Four directions after each other give a shape with eight sides, close to a circle.
    let side = far / (1.0 + SQRT_2);
    let near = side.min(NEAR);
    for [x, y] in [[1.0, 0.0], [0.0, 1.0], [FRAC_1_SQRT_2; 2], [FRAC_1_SQRT_2, -FRAC_1_SQRT_2]] {
        for (length, steps) in [(near, near.ceil()), (side - near, ((side - near) / NEAR).ceil())] {
            if length > 0.0 {
                let row = [x * length / w, y * length / h, steps, lowest];
                matte = effect.changed(shader!("effects/matte_reach"), &[row], &matte);
            }
        }
    }
    matte
}
