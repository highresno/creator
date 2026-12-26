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

/// So many frames each way are looked at to steady it.
const AROUND: i32 = 2;

/// The layer at some moment. `whole` = as it is without anything cutting it.
pub(crate) struct Sight {
    pub picture: Picture,
    pub whole: Picture,
    /// The edge a model has found, as `asked` asks for it.
    pub hair: Option<Picture>,
}

/// The longest side of what a model gets.
const LONGEST_ASKED: f64 = 1920.0;

/// How many texels for each pixel a model gets of a layer. It is always the same, however he looks at the layer, so an
/// edge is found once. `None` = no model is asked.
pub(super) fn detail_asked(effect: &Effect<'_>) -> Option<f64> {
    let is_wanted = effect.amount() > 0.0
        && effect.choice("matte_from") != "brightness"
        && effect.choice("matte_hair_by") == "model"
        && effect.number("matte_hair") > LEAST;
    let [w, h] = effect.size();
    is_wanted.then(|| (LONGEST_ASKED / w.max(h).max(1.0)).min(1.0))
}

/// What a model gets: the layer uncut as he sees it, and in alpha what is known already.
pub(super) fn asked(effect: &mut Effect<'_>, sight: &Sight) -> Picture {
    let values = Values::of(effect);
    let (layer, matte) = effect.uncut(sight, &values);
    let zones = effect.zones(&matte, values.hair);
    effect.changed_with(shader!("clean_matte/ask"), &[], &layer, &[&zones.texture])
}

/// So many frames earlier or later are needed to draw it. The nearest come first.
pub(super) fn frames_around(effect: &Effect<'_>) -> Vec<f64> {
    if effect.amount() <= 0.0 || effect.share("matte_steady") <= 0.0 {
        return Vec::new();
    }
    (1..=AROUND).flat_map(|n| [-n, n]).map(f64::from).collect()
}

struct Values {
    by_light: bool,
    clean: f64,
    hair: f64,
    contrast: f64,
    size: f64,
    feather: Blur,
    steady: f64,
    edge_color: f64,
}

impl Values {
    fn of(effect: &Effect<'_>) -> Self {
        let by_light = effect.choice("matte_from") == "brightness";
        let behind = |n: f64| if by_light { 0.0 } else { n };
        Self {
            by_light,
            clean: effect.number("matte_clean"),
            hair: behind(effect.number("matte_hair")),
            contrast: effect.share("matte_contrast"),
            size: effect.number("matte_size"),
            feather: Blur::even(effect.number("matte_feather"), Outside::Empty),
            steady: effect.share("matte_steady"),
            edge_color: behind(effect.share("matte_edge_color")),
        }
    }

    fn move_the_edge(&self, picture: &Picture) -> bool {
        [self.clean, self.hair, self.size].iter().any(|n| n.abs() * picture.detail >= LEAST)
            || self.feather.is_seen(picture)
    }
}

/// `others` = the frames around it, as many of `frames_around` as there are.
pub(super) fn draw(effect: &mut Effect<'_>, now: &Sight, others: &[Sight]) -> Option<Picture> {
    let picture = &now.picture;
    let mut values = Values::of(effect);
    if others.is_empty() {
        values.steady = 0.0;
    }
    let shows_matte = effect.place_of("key_view", &["result", "matte"]) > 0.5;
    let moves = values.move_the_edge(picture);
    if !moves && values.steady <= 0.0 && values.contrast <= 0.0 && values.edge_color <= 0.0 && !shows_matte {
        return values.by_light.then(|| effect.changed(shader!("clean_matte/by_light"), &[], picture));
    }
    let (mut layer, mut matte) = effect.cut_out(now, &values);
    if values.steady > 0.0 {
        let others: Vec<_> = others.iter().map(|other| effect.cut_out(other, &values)).collect();
        matte = effect.steadied((&layer, &matte), &others, values.steady);
    }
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
    let front = if !shows_matte && (moves || values.steady > 0.0 || values.edge_color > 0.0) {
        effect.front(&layer, &matte)
    } else {
        layer.texture.clone()
    };
    let row = [values.edge_color, f64::from(u8::from(shows_matte)), 0.0, 0.0];
    let done = effect.changed_with(shader!("clean_matte/result"), &[row], &layer, &[&matte.texture, &front]);
    Some(Picture { loose: matte.loose, ..done })
}

impl Effect<'_> {
    /// The layer uncut and what is there of it, without specks.
    fn uncut(&mut self, sight: &Sight, values: &Values) -> (Picture, Picture) {
        let picture = &sight.picture;
        let (layer, matte) = if values.by_light {
            let made = self.changed(shader!("clean_matte/by_light"), &[], picture);
            (made.clone(), made)
        } else {
            let whole = self.moved(&sight.whole, picture);
            (self.changed_with(shader!("clean_matte/layer"), &[], &whole, &[&picture.texture]), picture.clone())
        };
        let matte = self.without_specks(&matte, values.clean * picture.detail);
        (layer, matte)
    }

    /// The same with its hair.
    fn cut_out(&mut self, sight: &Sight, values: &Values) -> (Picture, Picture) {
        let (layer, matte) = self.uncut(sight, values);
        if values.hair * matte.detail < LEAST {
            return (layer, matte);
        }
        let zones = self.zones(&matte, values.hair);
        let matte = if let Some(hair) = &sight.hair {
            let hair = self.moved(hair, &layer);
            self.changed_with(shader!("clean_matte/found"), &[], &layer, &[&hair.texture, &zones.texture])
        } else {
            self.with_hair(&layer, &zones, values.hair)
        };
        (layer, matte)
    }

    /// Each texel is looked up where it was and will be in the frames around. Of all that look the same there, those in
    /// the middle count: a hole in one frame goes, and what trembles comes to rest.
    fn steadied(&mut self, (layer, matte): (&Picture, &Picture), others: &[(Picture, Picture)], much: f64) -> Picture {
        let own = self.changed(shader!("clean_matte/bright"), &[], layer);
        let mut beside = Vec::new();
        for (other, its_matte) in others {
            let [other, its_matte] = [other, its_matte].map(|p| self.moved(p, layer));
            let bright = self.changed(shader!("clean_matte/bright"), &[], &other);
            let (motion, side) = crate::denoise::motion(self.passes, &own.texture, &bright.texture);
            let more = [&other.texture, &motion, &its_matte.texture].map(|t| &**t);
            beside.push(self.changed_with(shader!("clean_matte/beside"), &[[side, 0.0, 0.0, 0.0]], layer, &more));
        }
        let pairs: Vec<_> = beside
            .chunks(2)
            .filter_map(|pair| match pair {
                [first, last] => Some(self.changed_with(shader!("clean_matte/pair"), &[], first, &[&last.texture])),
                _ => pair.first().cloned(),
            })
            .collect();
        let Some(near) = pairs.first() else { return matte.clone() };
        let far = pairs.get(1);
        let row = [much, f64::from(u8::from(far.is_some())), 0.0, 0.0];
        let far = far.unwrap_or(near);
        self.changed_with(shader!("clean_matte/steady"), &[row], matte, &[&near.texture, &far.texture])
    }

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

    /// What is surely in, what is surely out, and what lies between, this far out in pixels of the layer.
    fn zones(&mut self, matte: &Picture, far: f64) -> Picture {
        let texels = far * matte.detail;
        let half = self.changed(shader!("clean_matte/half"), &[], matte);
        let [inside, not_outside, near] = [-0.5, 1.0, 0.6].map(|part| reached(self, &half, part * texels));
        let near = Blur::even(far * 0.45, Outside::Extend).draw(self, &near);
        let more = [&not_outside.texture, &near.texture, &matte.texture].map(|t| &**t);
        self.changed_with(shader!("clean_matte/zones"), &[], &inside, &more)
    }

    /// The matte with the edge as the picture shows it. The colours that are surely in and surely out are spread over
    /// what lies between, and each texel there is placed between the two.
    fn with_hair(&mut self, layer: &Picture, zones: &Picture, far: f64) -> Picture {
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
