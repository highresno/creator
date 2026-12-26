//! Frames of a film as the camera wrote them, for what has to work before they become light: which ones there are around
//! this one, and how much noise there is in them.

use super::card::{FilmPass, Into, curve_number};
use super::{AHEAD, Ahead, Films, Kept, Key};
use crate::denoise::{Measuring, Noise, sample};
use crate::passes::Passes;
use crate::picture::Picture;
use crate::recorded::Texture;
use crate::{MediaPictures, RenderError};
use app_color::Group;
use app_project::{MediaId, MediaItem};
use app_time::Frame;
use std::collections::HashMap;
use std::sync::Arc;

/// What the noise was measured in: the film, how large its file is, if it was in a light copy of it, which has much less
/// noise, and how many pixels the frames had.
type Measured = (MediaId, String, u64, bool, [u32; 2]);

pub(super) type Noises = HashMap<Measured, Measuring>;

/// The light of a clean copy is written smaller by this much: cameras write brighter than white, and a film for the
/// disk ends there.
pub(crate) const ROOM_ABOVE: f64 = 1.1;

/// The frames of one film.
#[derive(Clone, Copy)]
pub(crate) struct Frames<'a> {
    pub media: &'a dyn MediaPictures,
    pub item: &'a Arc<MediaItem>,
    /// Of the film itself, not of a light copy.
    pub closely: bool,
}

/// So many more may be decoded on the way to the frames that are wanted.
const ON_THE_WAY: usize = 8;

impl Frames<'_> {
    /// They come from a light copy.
    fn are_light(&self) -> bool {
        !self.closely && self.media.is_light(self.item)
    }

    /// The last one there is.
    fn last(&self) -> Frame {
        self.item.frame_at(f64::MAX).unwrap_or(Frame(0))
    }

    /// So many before and after, the nearest first. At the ends of the film there are fewer.
    pub fn around(&self, frame: Frame, many: i64) -> impl Iterator<Item = Frame> + use<> {
        let last = self.last().0;
        let beside = (1..=many).flat_map(move |far| [frame.0 - far, frame.0 + far]);
        beside.filter(move |n| (0..=last).contains(n)).map(Frame)
    }
}

impl Films {
    /// There is room for the original of this frame and so many others of the film, beside those of the other films in this
    /// picture. Without it they would push each other out for ever.
    pub fn have_room(&mut self, of: &Frames<'_>, frame: Frame, others: usize) -> bool {
        let [width, height] = of.item.facts.size.map(|n| n as usize);
        // Two numbers of 16 bits for each pixel, as in 4:2:2.
        let one = width * height * 4;
        let is_counted = self.sharp.contains(&(of.item.id, frame));
        let needed = self.originals + one * (others + usize::from(!is_counted));
        let fits = needed + one * ON_THE_WAY <= of.media.room_for_originals();
        if fits {
            self.originals = needed;
        }
        fits
    }

    /// Red, green and blue as they were written, straight, with the pixels there are. `None` = not here yet. `after` =
    /// what is asked for with a lower number is read before it.
    pub fn numbers(
        &mut self,
        passes: &mut Passes,
        of: &Frames<'_>,
        (frame, after): (Frame, u32),
    ) -> Option<Arc<Texture>> {
        let item = of.item;
        let answer = if of.closely { of.media.original(item, frame) } else { of.media.picture(item, frame) };
        let source = match answer {
            Some(Ok(source)) => source,
            Some(Err(why)) => {
                if of.media.is_strict() {
                    self.fault = Some(RenderError::File { path: item.path.clone(), error: why });
                }
                return None;
            }
            None => {
                self.is_waiting = true;
                // What is not said at the end of the picture is forgotten there. Originals are asked for by themselves.
                if !of.closely || !of.media.is_light(item) {
                    self.wanted.push(Ahead { after, item: item.clone(), frame });
                }
                return None;
            }
        };
        let key = Key {
            media: item.id,
            path: item.path.clone(),
            frame,
            // A light copy and the film itself may both be here.
            size: source.size(),
            halvings: 0,
            profile: "",
            is_soft: false,
            is_distance: false,
            is_stored: true,
            is_original: false,
        };
        if let Some(kept) = self.found(&key).filter(|k| k.source.as_ptr() == Arc::as_ptr(&source)) {
            return Some(kept.picture.texture.clone());
        }
        let card = self.card.get_or_insert_with(|| FilmPass::new(&passes.gpu));
        let picture = card.draw(passes, &source, source.size(), 1.0, Into::Stored);
        let texture = picture.texture.clone();
        self.kept.insert(key, Kept { picture, source: Arc::downgrade(&source), used: self.clock });
        Some(texture)
    }

    /// How much noise there is in the film. Measured once, in a few places. `None` = they are not all here yet.
    pub fn noise(&mut self, passes: &mut Passes, of: &Frames<'_>, size: [u32; 2]) -> Option<Arc<Noise>> {
        let item = of.item;
        let of_what = (item.id, item.path.clone(), item.about.bytes, of.are_light(), size);
        let last = of.last();
        let mut noise = self.noises.remove(&of_what).unwrap_or_else(|| Measuring::of(last.0 + 1));
        let known = noise.go_on(|frame| {
            let next = Frame((frame.0 + 1).min(last.0));
            // Both are asked for, also when the first is not here.
            let [film, next] =
                [frame, next].map(|n| self.numbers(passes, of, (n, AHEAD + 1)).filter(|f| f.size() == size));
            sample(passes, film.as_deref()?, next.as_deref()?)
        });
        self.noises.insert(of_what, noise);
        known
    }

    /// How numbers of this film become light, for `develop.wgsl`. `is_open` as in [`super::Ask`].
    pub fn light_rows(&self, item: &MediaItem, is_open: bool) -> [[f64; 4]; 3] {
        let (profile, _) = item.color();
        // The curves for HDR have an end of their own. No other film goes further than this.
        let top = if profile.group == Group::Hdr { 1.0 } else { 65_504.0 };
        let [[a, b, c], [d, e, f], [g, h, i]] = profile.to_rec709;
        let is_soft = f64::from(u8::from(self.softens(item) && !is_open));
        [[a, b, c, f64::from(curve_number(profile.curve))], [d, e, f, is_soft], [g, h, i, top]]
    }

    /// A clean copy, in the place of this picture of the film.
    pub fn clean_copy(
        &mut self,
        passes: &mut Passes,
        item: &MediaItem,
        clean: &app_media::Picture,
        (film, is_open): (&Picture, bool),
    ) -> Picture {
        let is_soft = self.softens(item) && !is_open;
        let into = Into::LightTimes { profile: item.color().0, is_soft, times: ROOM_ABOVE };
        let card = self.card.get_or_insert_with(|| FilmPass::new(&passes.gpu));
        card.draw(passes, clean, item.facts.size, film.detail, into)
    }
}
