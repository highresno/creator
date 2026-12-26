//! Takes the noise out of a film. Each frame is held up against those before and after it: what looks the same there is
//! averaged, square by square, wherever it has moved to. What the others could not take away is then cleaned in the frame
//! itself, from large to small. It works on the numbers as the camera wrote them, before they become light: there the
//! noise is known. Why it is done this way: `docs/decisions/0024-denoise.md`.

mod noise;

use crate::compose::Stage;
use crate::films::{Films, Frames, ROOM_ABOVE, STORED};
use crate::graph::key_of;
use crate::passes::{Onto, Passes, Shader, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use crate::{MediaPictures, RenderError, Renderer};
use app_media::RgbaImage;
use app_project::{
    CompId, Eval, Family, Item, Layer, LayerKind, MediaItem, Moment, Project, Prop, Thing, Values, schema::DENOISE,
};
use app_time::Frame;
pub(crate) use noise::Noise;
use noise::{SQUARE, Sample};
use std::sync::Arc;

/// So many places from black to white the noise is known for. The same numbers are in `parts.wgsl`.
const BINS: usize = 16;
const BIN_TOP: f64 = 1.1;
/// So many sizes of detail are cleaned, each half as fine as the one before.
const LEVELS: usize = 4;
/// The rows of a pass that are the same for all of them; its own come after.
const ROWS: usize = BINS + LEVELS + 2;
/// Something that moves is first looked for in a picture halved so many times. In 4K that reaches some 120 pixels.
const MOST_HALVINGS: usize = 5;
/// The smallest side of such a picture.
const SMALLEST: u32 = 24;
/// The noise is measured in so many places of the film, two frames in each.
const PLACES: i64 = 4;
/// Squares out of a frame that the noise is measured in, across and down.
const SQUARES: [u32; 2] = [6, 4];

macro_rules! pass {
    ($name:literal $(, $more:literal)*) => {
        Shader {
            name: concat!("denoise/", $name),
            code: concat!(
                include_str!("../shaders/denoise/parts.wgsl"),
                $(include_str!(concat!("../shaders/", $more, ".wgsl")),)*
                include_str!(concat!("../shaders/denoise/", $name, ".wgsl"))
            ),
        }
    };
}

/// What he has set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cleaning {
    /// Of the noise in how bright it is, and of that in the colour. 1 = all that was measured.
    pub strength: f64,
    pub color: f64,
    /// 0 = also what may be fine detail goes, 1 = only what other frames show to be noise.
    pub detail: f64,
    /// So many frames each way.
    pub frames: i64,
}

impl Cleaning {
    /// What the effect does at this moment. `None` = nothing.
    fn of(values: &Values<'_>) -> Option<Self> {
        let cleaning = Self {
            strength: values.share("denoise_strength"),
            color: values.share("denoise_color"),
            detail: values.share("denoise_detail"),
            frames: values.number("denoise_frames").round() as i64,
        };
        let does_something = (cleaning.strength > 0.0 || cleaning.color > 0.0) && values.share("amount") > 0.0;
        does_something.then_some(cleaning)
    }

    /// What is done to a film on this layer, when it is the same in all of it.
    pub fn of_layer(project: &Project, comp: CompId, layer: &Layer) -> Option<Self> {
        let is_on = |item: &&Item| item.kind.as_str() == DENOISE && item.enabled;
        // Each begins with the film itself, so of two the last one is seen.
        let item = layer.items.of(Family::Effect).iter().rev().find(is_on)?;
        let values = item.params.iter().filter(|(key, _)| key.as_str().starts_with(DENOISE));
        let is_fixed = |p: &Prop| !p.is_animated() && p.drivers.is_empty() && p.expression.is_none();
        let is_same = values.map(|(_, prop)| prop).all(is_fixed);
        let eval = Eval::new(project);
        let moment = Moment::new(comp, layer.span.start);
        is_same.then(|| Self::of(&eval.values(Thing::Item(item.id), moment))).flatten()
    }
}

/// A clean picture of a film that was made before, for when there is no time to clean it now.
#[derive(Clone, Copy)]
pub struct CleanAsk<'a> {
    pub item: &'a MediaItem,
    pub frame: Frame,
    pub cleaning: Cleaning,
}

impl Stage<'_> {
    /// The effect. `film` = the layer as it is without it.
    pub(crate) fn denoise(&mut self, layer: &Layer, item: &Item, moment: Moment, film: &Picture) -> Option<Picture> {
        let LayerKind::Video { .. } = &layer.kind else { return None };
        let media = self.eval.project().media_item(self.eval.media_of(layer)?)?.clone();
        // In a small picture for a list there is no noise to see.
        if media.scene.is_some() || media.facts.fps.is_none() || self.films.is_small() {
            return None;
        }
        let values = self.eval.values(Thing::Item(item.id), moment);
        let cleaning = Cleaning::of(&values)?;
        let comp = self.eval.project().comp(moment.comp)?;
        let frame = media.frame_at(layer.picture_time(moment.frame, comp.fps))?;
        // A copy that was cleaned before and what is cleaned now are the same picture.
        let how = [cleaning.strength, cleaning.color, cleaning.detail].map(f64::to_bits);
        let name = key_of(&("clean", film.texture.name(), how, cleaning.frames));
        if self.films.is_dry() {
            let texture = self.passes.room(film.texture.size());
            texture.call(name);
            return Some(Picture { texture, ..film.clone() });
        }
        let is_open = self.opens(layer, moment);
        let made = self.cleaned_film((&media, frame), cleaning, (film, is_open));
        made.inspect(|picture| picture.texture.call(name))
    }

    fn cleaned_film(
        &mut self,
        (media, frame): (&Arc<MediaItem>, Frame),
        cleaning: Cleaning,
        film: (&Picture, bool),
    ) -> Option<Picture> {
        let from = self.sources.media.as_ref();
        // When nothing moves there is time for the film itself. Until it is here he sees the next best.
        let closely = self.is_still.then(|| self.clean_now((media, frame, true), cleaning, film)).flatten();
        if closely.is_some() {
            return closely;
        }
        if !from.is_strict()
            && let Some(clean) = from.cleaned(&CleanAsk { item: media, frame, cleaning })
        {
            return Some(self.films.clean_copy(self.passes, media, &clean, film));
        }
        self.clean_now((media, frame, false), cleaning, film)
    }

    fn clean_now(
        &mut self,
        (item, frame, closely): (&Arc<MediaItem>, Frame, bool),
        cleaning: Cleaning,
        (film, is_open): (&Picture, bool),
    ) -> Option<Picture> {
        let frames = Frames { media: self.sources.media.as_ref(), item, closely };
        // The frames around it, and two that the noise is measured in.
        let others = cleaning.frames.max(0) as usize * 2 + 2;
        if closely && !self.films.have_room(&frames, frame, others) {
            return None;
        }
        let (own, clean) = cleaned(self.passes, self.films, &frames, frame, cleaning)?;
        let how = (item.facts.size, self.films.light_rows(item, is_open));
        Some(developed(self.passes, (&clean, &own), how, cleaning, film))
    }
}

/// The frame as the camera wrote it and the clean one, both with the pixels of the film. `None` = something that is
/// needed is not here yet.
pub(crate) fn cleaned(
    passes: &mut Passes,
    films: &mut Films,
    frames: &Frames<'_>,
    frame: Frame,
    cleaning: Cleaning,
) -> Option<(Arc<Texture>, Arc<Texture>)> {
    let own = films.numbers(passes, frames, (frame, 0));
    let others = frames.around(frame, cleaning.frames);
    let around: Vec<_> = others.map(|n| films.numbers(passes, frames, (n, 1))).collect();
    let own = own?;
    let noise = films.noise(passes, frames, own.size())?;
    // A picture that changes while the others come in would flicker, but what plays goes on with those that are there.
    if frames.closely && around.iter().any(Option::is_none) {
        return None;
    }
    let more = |much: f64| much.max(1.0);
    let rows = noise.rows([more(cleaning.strength), more(cleaning.color), more(cleaning.color)]);
    let mut cleaner = Cleaner { passes, rows };
    let apart = cleaner.apart(&own);
    let others: Vec<_> = around.iter().flatten().map(|other| cleaner.apart(other)).collect();
    let merged = cleaner.merged(&apart, &others);
    let clean = cleaner.settled(merged, (1.0 - cleaning.detail).clamp(0.0, 1.0) * 2.0);
    Some((own, clean))
}

/// The version of all that is done here. Raise it when a clean picture would look another way than before, and those that
/// are kept on the disk are made again.
pub const CLEANED: u32 = 1;

impl Renderer {
    /// A frame of a film, cleaned, as it is kept for later: numbers as the camera wrote them, a little darker, so that
    /// what is brighter than white has room. `size` = that of the picture. Give it `Files::to_export`.
    pub fn clean_frame(
        &mut self,
        media: &dyn MediaPictures,
        (item, frame): (&Arc<MediaItem>, Frame),
        cleaning: Cleaning,
        size: [u32; 2],
    ) -> Result<RgbaImage, RenderError> {
        self.films.begin_small();
        self.passes.begin(false);
        let films = &mut self.films;
        let made = self.passes.watched(|passes| {
            let of = Frames { media, item, closely: false };
            let made = cleaned(passes, films, &of, frame, cleaning);
            films.fault().map_or(Ok(()), Err)?;
            let (own, clean) = made.ok_or_else(|| RenderError::Card("it does not answer".into()))?;
            let smaller = 1.0 / ROOM_ABOVE;
            let [w, h] = [0, 1].map(|side| f64::from(own.size()[side]) / f64::from(size[side].max(1)));
            // No curve, no other colours.
            let rows = [
                [smaller, 0.0, 0.0, f64::from(STORED)],
                [0.0, smaller, 0.0, 0.0],
                [0.0, 0.0, smaller, ROOM_ABOVE],
                [w, h, cleaning.strength, cleaning.color],
            ];
            let target = passes.room(size);
            passes.draw(DEVELOP, &rows, &[&clean, &own], Onto::Nothing, &target);
            passes.made(&target);
            Ok(target)
        });
        self.films.end(media);
        let pixels = self.checked(made).and_then(|picture| self.read(&picture))?;
        let whole = |n: &f32| (n.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16;
        let pixels_16 = pixels.rgba.as_chunks::<4>().0.iter().map(|p| p.each_ref().map(whole)).collect();
        Ok(RgbaImage { size: pixels.size, pixels: pixels_16 })
    }
}

/// From the numbers of the film to light, as large as the picture it takes the place of.
fn developed(
    passes: &mut Passes,
    (clean, own): (&Texture, &Texture),
    (size, [a, b, c]): ([u32; 2], [[f64; 4]; 3]),
    cleaning: Cleaning,
    film: &Picture,
) -> Picture {
    let target = passes.room(film.texture.size());
    let [w, h] = clean.size().map(f64::from);
    let step = [w / f64::from(size[0]) / film.detail, h / f64::from(size[1]) / film.detail];
    let rows = [a, b, c, [step[0], step[1], cleaning.strength, cleaning.color]];
    passes.draw(DEVELOP, &rows, &[clean, own], Onto::Nothing, &target);
    Picture { texture: target, ..film.clone() }
}

/// The passes, one after the other. `rows` = how much noise there is, for all of them.
struct Cleaner<'p> {
    passes: &'p mut Passes,
    rows: Vec<[f64; 4]>,
}

/// A frame, how bright and what colour apart, and the small softened pictures of it that motion is looked for in.
struct Apart {
    texture: Arc<Texture>,
    small: Vec<Arc<Texture>>,
}

impl Cleaner<'_> {
    fn draw(&mut self, shader: Shader, own: &[[f64; 4]], from: &[&Texture], size: [u32; 2]) -> Arc<Texture> {
        let target = self.passes.room(size);
        let rows = [&self.rows, own].concat();
        self.passes.draw(shader, &rows, from, Onto::Nothing, &target);
        target
    }

    /// For what noise plays no part in: it then stays the same whatever he sets, and is not made again.
    fn plain(&mut self, shader: Shader, own: &[[f64; 4]], from: &[&Texture], size: [u32; 2]) -> Arc<Texture> {
        let target = self.passes.room(size);
        let rows = [&vec![[0.0; 4]; ROWS], own].concat();
        self.passes.draw(shader, &rows, from, Onto::Nothing, &target);
        target
    }

    /// Softened and halved.
    fn half(&mut self, texture: &Texture) -> Arc<Texture> {
        let size = texture.size().map(|n| n.div_ceil(2));
        self.plain(pass!("smaller"), &[[2.0, 0.0, 0.0, 0.0]], &[texture], size)
    }

    fn apart(&mut self, film: &Texture) -> Apart {
        let texture = self.plain(pass!("apart"), &[], &[film], film.size());
        self.with_small(texture)
    }

    fn with_small(&mut self, texture: Arc<Texture>) -> Apart {
        let size = texture.size();
        let mut small = vec![self.plain(pass!("smaller"), &[[1.0, 0.0, 0.0, 0.0]], &[&texture], size)];
        while small.len() <= MOST_HALVINGS
            && let Some(last) = small.last().cloned()
            && last.size().iter().all(|n| *n >= SMALLEST * 2)
        {
            small.push(self.half(&last));
        }
        Apart { texture, small }
    }

    /// The frame with all that fits of the others. a = how many frames are in each texel.
    fn merged(&mut self, own: &Apart, others: &[Apart]) -> Arc<Texture> {
        let mut all = own.texture.clone();
        let size = all.size();
        for other in others.iter().filter(|o| o.texture.size() == size) {
            let (motion, side) = self.motion(own, other);
            let moved = self.plain(pass!("moved"), &[[side, 0.0, 0.0, 0.0]], &[&other.texture, &motion], size);
            let Some(soft) = own.small.first() else { continue };
            let mut apart = self.draw(pass!("differ"), &[], &[&own.texture, &moved, soft], size);
            for way in [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]] {
                apart = self.draw(pass!("around"), &[way], &[&apart], size);
            }
            let mut fit = self.draw(pass!("fit", "denoise/fit_parts"), &[], &[&apart], size.map(|n| n.div_ceil(8)));
            while fit.size() != [1, 1] {
                let half = self.passes.room(fit.size().map(|n| n.div_ceil(2)));
                self.passes.draw(shader!("copy"), &[], &[&fit], Onto::Nothing, &half);
                fit = half;
            }
            all = self.draw(pass!("gather", "denoise/fit_parts"), &[], &[&all, &moved, &apart, &fit], size);
        }
        all
    }

    /// Where each square of a frame lies in another, and the side of the squares.
    fn motion(&mut self, own: &Apart, other: &Apart) -> (Arc<Texture>, f64) {
        let mut found: Option<(Arc<Texture>, u32)> = None;
        for (level, (a, b)) in own.small.iter().zip(&other.small).enumerate().rev() {
            let side: u32 = if level > 1 { 8 } else { 16 };
            let flag = |on: bool| f64::from(u8::from(on));
            let (far, before) = if let Some((_, before)) = &found { (1.0, *before) } else { (4.0, side) };
            let rows =
                [[f64::from(side), f64::from(before), far, flag(found.is_some())], [flag(level == 0), 0.0, 0.0, 0.0]];
            let mut from: Vec<&Texture> = vec![a, b];
            from.extend(found.iter().map(|(texture, _)| &**texture));
            let squares = a.size().map(|n| n.div_ceil(side));
            found = Some((self.plain(pass!("motion"), &rows, &from, squares), side));
        }
        found.map_or_else(|| (self.passes.room([1, 1]), 16.0), |(texture, side)| (texture, f64::from(side)))
    }

    /// What the other frames have left, cleaned from the largest detail to the finest. `bright` = how much of that in how
    /// bright it is; the colour always all of it, which nobody sees go.
    fn settled(&mut self, merged: Arc<Texture>, bright: f64) -> Arc<Texture> {
        let mut noisy = vec![merged];
        while noisy.len() <= LEVELS
            && let Some(last) = noisy.last().cloned()
            && last.size().iter().all(|n| *n >= SMALLEST)
        {
            noisy.push(self.half(&last));
        }
        let mut clean = noisy.pop().unwrap_or_else(|| self.passes.room([1, 1]));
        let mut smaller = clean.clone();
        for (level, here) in noisy.iter().enumerate().rev() {
            let size = here.size();
            let how = [[level as f64, bright, 1.0, 0.0]];
            let guide = self.draw(pass!("guide"), &[], &[here, &smaller, &clean], size);
            let detail = self.draw(pass!("clean"), &how, &[&guide, &clean, &smaller], size);
            clean = self.draw(pass!("settle"), &how, &[&detail, &guide, &clean, &smaller], size);
            smaller = here.clone();
        }
        clean
    }
}

/// Where each square of a picture lies in another one of the same size, in texels, and the side of the squares. How
/// bright they are, as he sees it, is in their red.
pub(crate) fn motion(passes: &mut Passes, own: &Arc<Texture>, other: &Arc<Texture>) -> (Arc<Texture>, f64) {
    let mut cleaner = Cleaner { passes, rows: Vec::new() };
    let [own, other] = [own, other].map(|picture| cleaner.with_small(picture.clone()));
    cleaner.motion(&own, &other)
}

/// The squares of a frame that its noise is measured in, and the same places in the next one, wherever they have moved
/// to. `None` = the card does not answer.
pub(crate) fn sample(passes: &mut Passes, film: &Texture, next: &Texture) -> Option<Sample> {
    let size = film.size();
    let side = SQUARE.min(size[0]).min(size[1]);
    let many = [0, 1].map(|n| (size[n] / side).clamp(1, SQUARES[n]));
    let mut cleaner = Cleaner { passes, rows: Vec::new() };
    let (own, next) = (cleaner.apart(film), cleaner.apart(next));
    let (motion, square) = cleaner.motion(&own, &next);
    // Only whole texels: between two there is less noise.
    let next = cleaner.plain(pass!("moved"), &[[square, 1.0, 0.0, 0.0]], &[&next.texture, &motion], size);
    let how = [f64::from(side), f64::from(many[0]), f64::from(many[1]), 0.0];
    let [a, b] = [&own.texture, &next]
        .map(|frame| cleaner.plain(pass!("samples"), &[how], &[frame], many.map(|n| n * side)))
        .map(|squares| cleaner.passes.numbers(&squares));
    Some(Sample(a?, b?))
}

/// Where in a film with so many frames the noise is measured: the first frame of each two.
fn places(frames: i64) -> impl Iterator<Item = Frame> {
    let last = (frames - 2).max(0);
    let mut all: Vec<_> = (0..PLACES).map(|n| last * (2 * n + 1) / (2 * PLACES)).collect();
    all.dedup();
    all.into_iter().map(Frame)
}

/// The noise in a film, or how far the measuring of it has come.
pub(crate) enum Measuring {
    /// A frame and the one after it. `None` = still wanted.
    Asking(Vec<(Frame, Option<Sample>)>),
    Done(Arc<Noise>),
}

impl Measuring {
    pub fn of(frames: i64) -> Self {
        Self::Asking(places(frames).map(|frame| (frame, None)).collect())
    }

    /// Goes on with it, as far as the frames are here.
    pub fn go_on(&mut self, mut sample: impl FnMut(Frame) -> Option<Sample>) -> Option<Arc<Noise>> {
        if let Self::Asking(places) = self {
            for (frame, there) in places.iter_mut().filter(|(_, there)| there.is_none()) {
                *there = sample(*frame);
            }
            if places.iter().any(|(_, there)| there.is_none()) {
                return None;
            }
            let samples: Vec<_> = places.iter_mut().filter_map(|(_, there)| there.take()).collect();
            *self = Self::Done(Arc::new(Noise::of(&samples)));
        }
        if let Self::Done(noise) = self { Some(noise.clone()) } else { None }
    }
}

const DEVELOP: Shader = Shader {
    name: "denoise/develop",
    code: concat!(include_str!("../shaders/film_light.wgsl"), include_str!("../shaders/denoise/develop.wgsl")),
};
