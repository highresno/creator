//! Cleans what is seen of a layer, whatever cut it: holes and specks, hair that was lost, the shape of the edge, and the
//! background in its colours. Why it is done this way: `docs/decisions/0029-clean-matte.md`.
//!
//! A matte here is a picture whose alpha counts. Sizes are in texels unless they say otherwise.

use super::Effect;
use super::gaussian_blur::Blur;
use super::key::reached;
use super::tools::Outside;
use crate::passes::shader;
use crate::picture::Picture;
use crate::recorded::Texture;
use std::sync::Arc;

/// Holes and specks are looked for in a picture no longer than this.
const LONGEST: u32 = 2048;
/// So many texels a matte is followed in one pass, and so many passes: hair longer than all of it may be cut there.
const FOLLOWED: f64 = 12.0;
const TIMES: usize = 6;
/// What is narrower than this is neither hole nor hair.
const LEAST: f64 = 0.05;

struct Values {
    clean: f64,
    hair: f64,
    contrast: f64,
    size: f64,
    feather: Blur,
    edge_color: f64,
}

impl Values {
    fn move_the_edge(&self, picture: &Picture) -> bool {
        [self.clean, self.hair, self.size].iter().any(|n| n.abs() * picture.detail >= LEAST)
            || self.feather.is_seen(picture)
    }
}

/// `whole` = the layer as it is without anything cutting it.
pub fn draw(effect: &mut Effect<'_>, picture: &Picture, whole: &Picture) -> Option<Picture> {
    let by_light = effect.choice("matte_from") == "brightness";
    let behind = |n: f64| if by_light { 0.0 } else { n };
    let values = Values {
        clean: effect.number("matte_clean"),
        hair: behind(effect.number("matte_hair")),
        contrast: effect.share("matte_contrast"),
        size: effect.number("matte_size"),
        feather: Blur::even(effect.number("matte_feather"), Outside::Empty),
        edge_color: behind(effect.share("matte_edge_color")),
    };
    let shows_matte = effect.place_of("key_view", &["result", "matte"]) > 0.5;
    let moves = values.move_the_edge(picture);
    if !moves && values.contrast <= 0.0 && values.edge_color <= 0.0 && !shows_matte {
        return by_light.then(|| effect.changed(shader!("clean_matte/by_light"), &[], picture));
    }
    let (mut layer, mut matte) = if by_light {
        let made = effect.changed(shader!("clean_matte/by_light"), &[], picture);
        (made.clone(), made)
    } else {
        let whole = effect.moved(whole, picture);
        (effect.changed_with(shader!("clean_matte/layer"), &[], &whole, &[&picture.texture]), picture.clone())
    };
    matte = effect.without_specks(&matte, values.clean * picture.detail);
    matte = effect.with_hair(&layer, &matte, values.hair);
    if values.contrast > 0.0 {
        let row = [(1.0 - values.contrast).max(0.02), 0.0, 0.0, 0.0];
        matte = effect.changed(shader!("clean_matte/contrast"), &[row], &matte);
    }
    // It shrinks away from what is see-through, not from the edge of the picture, so the room for the blur comes after.
    matte = effect.grown(&matte, [values.size.max(0.0); 2]);
    matte = reached(effect, &matte, values.size * matte.detail);
    if values.feather.is_seen(&matte) {
        matte = effect.grown(&matte, values.feather.reach());
        matte = values.feather.draw(effect, &matte);
    }
    layer = effect.moved(&layer, &matte);
    let front = if !shows_matte && (moves || values.edge_color > 0.0) {
        effect.front(&layer, &matte)
    } else {
        layer.texture.clone()
    };
    let row = [values.edge_color, f64::from(u8::from(shows_matte)), 0.0, 0.0];
    let done = effect.changed_with(shader!("clean_matte/result"), &[row], &layer, &[&matte.texture, &front]);
    Some(Picture { loose: matte.loose, ..done })
}

impl Effect<'_> {
    /// Without what is smaller than this and touches nothing, filled where a hole is.
    fn without_specks(&mut self, matte: &Picture, radius: f64) -> Picture {
        if radius < LEAST {
            return matte.clone();
        }
        let longest = matte.texture.size().into_iter().fold(1, u32::max);
        let halvings = longest.div_ceil(LONGEST).next_power_of_two().ilog2();
        let part = 0.5_f64.powi(halvings as i32);
        let texture = self.halved(&matte.texture, [halvings; 2]);
        let small = Picture { texture, detail: matte.detail * part, ..matte.clone() };
        let [less, more] = [-1.0, 1.0].map(|way| reached(self, &small, way * radius * part));
        let mut now = self.changed_with(shader!("clean_matte/spans"), &[], &less, &[&more.texture, &small.texture]);
        let [w, h] = small.texture.size().map(f64::from);
        for _ in 0..TIMES {
            now = self.changed(shader!("clean_matte/follow"), &[[1.0 / w, 1.0 / h, FOLLOWED, 0.0]], &now);
        }
        self.changed_with(shader!("clean_matte/cleaned"), &[], matte, &[&now.texture])
    }

    /// The edge as the picture shows it, looked for this far out, in pixels of the layer. The colours that are surely in
    /// and surely out are spread over what lies between, and each texel there is placed between the two.
    fn with_hair(&mut self, layer: &Picture, matte: &Picture, far: f64) -> Picture {
        if far * matte.detail < LEAST {
            return matte.clone();
        }
        let texels = far * matte.detail;
        let half = self.changed(shader!("clean_matte/half"), &[], matte);
        let [inside, not_outside, near] = [-0.5, 1.0, 0.6].map(|part| reached(self, &half, part * texels));
        let near = Blur::even(far * 0.45, Outside::Extend).draw(self, &near);
        let more = [&not_outside.texture, &near.texture, &matte.texture].map(|t| &**t);
        let zones = self.changed_with(shader!("clean_matte/zones"), &[], &inside, &more);
        let mut spread = |is_out: f64, squared: f64| {
            let row = [is_out, squared, 0.0, 0.0];
            let known = self.changed_with(shader!("clean_matte/known"), &[row], layer, &[&zones.texture]);
            let all = [1.0, 3.0, 9.0].map(|wide| Blur::even(far * wide, Outside::Extend).draw(self, &known));
            let [first, second, third] = &all;
            self.changed_with(shader!("clean_matte/spread"), &[], first, &[&second.texture, &third.texture])
        };
        let colors = [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)].map(|(out, squared)| spread(out, squared));
        let [a, b, c, d] = &colors;
        let mut line = |which: f64| {
            let more = [&b.texture, &c.texture, &d.texture].map(|t| &**t);
            self.changed_with(shader!("clean_matte/line"), &[[which, 0.0, 0.0, 0.0]], a, &more)
        };
        let (line, sure) = (line(0.0), line(1.0));
        let more = [&line.texture, &sure.texture, &zones.texture].map(|t| &**t);
        let guess = self.changed_with(shader!("clean_matte/guess"), &[], layer, &more);
        let planes = self.changed_with(shader!("clean_matte/guide"), &[], layer, &[&guess.texture]);
        self.changed_with(shader!("clean_matte/hair"), &[], layer, &[&planes.texture, &zones.texture])
    }

    /// The colours in front, also where the background shines through and where the layer has none: first in a tiny
    /// picture, then in larger and larger ones.
    fn front(&mut self, layer: &Picture, matte: &Picture) -> Arc<Texture> {
        let mut sizes = vec![(layer.texture.clone(), matte.texture.clone())];
        while let Some((color, shape)) = sizes.last().cloned()
            && color.size() != [1, 1]
        {
            sizes.push((self.halved(&color, [1; 2]), self.halved(&shape, [1; 2])));
        }
        let smallest = sizes.last().map_or_else(|| layer.texture.clone(), |(color, _)| color.clone());
        let (mut front, mut behind) = (smallest.clone(), smallest);
        for (color, shape) in sizes.iter().rev() {
            let size = color.size();
            let times = if size[0].max(size[1]) <= 256 { 6 } else { 3 };
            for _ in 0..times {
                let mut round = |which: f64| {
                    let from: [&Texture; 4] = [color, shape, &front, &behind];
                    self.draw(shader!("clean_matte/colors"), &[[which, 0.0, 0.0, 0.0]], &from, size)
                };
                (front, behind) = (round(0.0), round(1.0));
            }
        }
        front
    }
}
