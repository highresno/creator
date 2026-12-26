//! Pictures of files on the card, in linear light. `card.rs` hands them over, here is which ones, and how long they stay.
//!
//! The viewer never waits for a file. A picture that is not here yet is replaced by the last one of the same layer, and the
//! engine is asked again when it comes.

mod card;
mod covers;
mod numbers;

use crate::engine::BEFORE_BESIDE;
use crate::graph::key_of;
use crate::passes::Passes;
use crate::picture::Picture;
use crate::{MediaPictures, RenderError};
use app_project::{ItemId, LayerId, MediaId, MediaItem, ScenePass};
use app_time::Frame;
pub(crate) use card::STORED;
use card::{FilmPass, Into};
use covers::Covers;
use numbers::Noises;
pub(crate) use numbers::{Frames, ROOM_ABOVE};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};

/// So many frames of the comp are asked for before they are needed.
pub(crate) const AHEAD: u32 = 8;
/// The memory on the card for pictures that may be needed again. He has 16 GB; this is some 25 in 4K.
const MOST_BYTES: usize = 1536 << 20;
/// For each texel: four numbers of 16 bits.
const TEXEL: usize = 8;

pub(crate) struct Ask<'a> {
    pub layer: LayerId,
    pub item: &'a Arc<MediaItem>,
    /// Where in the file.
    pub seconds: f64,
    /// How much further the next frame of the comp is.
    pub step: f64,
    /// Texels for each pixel of the file.
    pub detail: f64,
    /// It is for looking at. Distances are then seen from near to far; as they are, nearly all of them are above white.
    pub to_look_at: bool,
    /// Highlights are not softened: whoever asks does it later.
    pub is_open: bool,
    /// From the film itself, not from a light copy of it, as soon as that is here.
    pub closely: bool,
}

/// What makes two pictures the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    media: MediaId,
    path: String,
    frame: Frame,
    size: [u32; 2],
    halvings: u32,
    profile: &'static str,
    is_soft: bool,
    is_distance: bool,
    /// As the camera wrote it, not light.
    is_stored: bool,
    /// From the film itself, where there is a light copy of it too.
    is_original: bool,
}

impl Key {
    /// What the picture is called on the disk, however large it is here and whether it came from a light copy or not.
    fn name(&self, item: &MediaItem) -> u64 {
        let Self { path, frame, profile, is_soft, is_distance, is_stored, .. } = self;
        let scene = item.scene.as_ref().map(|scene| format!("{scene:?}"));
        key_of(&(("film", path, item.about.bytes, scene, frame), (profile, is_soft, is_distance, is_stored)))
    }
}

struct Kept {
    picture: Picture,
    /// What it was made from. A light copy that has come, or a file that has changed, is another one.
    source: Weak<app_media::Picture>,
    used: u64,
}

#[derive(Default)]
pub(crate) struct Films {
    card: Option<FilmPass>,
    kept: HashMap<Key, Kept>,
    covers: Covers,
    noises: Noises,
    /// The memory that is needed for the originals of films in this picture.
    originals: usize,
    /// The frames that are taken from the film itself in this picture, and in the one before.
    sharp: HashSet<(MediaId, Frame)>,
    was_sharp: HashSet<(MediaId, Frame)>,
    /// The last one that was here, for each layer. `true` = in the small picture beside the viewer's.
    last: HashMap<(LayerId, MediaId, bool), Key>,
    clock: u64,
    wanted: Vec<Ahead>,
    /// What the picture in the viewer wanted last, and the small one beside it. Neither takes the place of the other.
    wanted_in: [Vec<Ahead>; 2],
    /// So many have been made for the viewer since the last one beside it.
    since_beside: u8,
    is_beside: bool,
    is_waiting: bool,
    /// A film was left out, because not even an earlier picture of it is here.
    has_hole: bool,
    /// The picture shows light above white, so it is not softened.
    is_hdr: bool,
    /// Only small pictures for a list are made. They are not what the viewer showed last, and need no next frame.
    is_small: bool,
    /// Nothing will be looked at, only what the pictures are called counts: films are not read.
    is_dry: bool,
    /// What a model has not made yet.
    no_hair: Vec<(ItemId, u64)>,
    fault: Option<RenderError>,
    /// Files that the log has been told about.
    said: HashSet<String>,
}

#[derive(Clone)]
struct Ahead {
    /// 0 = now.
    after: u32,
    item: Arc<MediaItem>,
    frame: Frame,
}

impl Films {
    pub fn begin(&mut self, is_hdr: bool, is_beside: bool) {
        (self.is_hdr, self.is_beside) = (is_hdr, is_beside);
        (self.is_small, self.is_dry) = (false, false);
        self.no_hair.clear();
        self.wanted.clear();
        (self.is_waiting, self.has_hole) = (false, false);
        self.originals = 0;
        self.sharp.clear();
        self.fault = None;
    }

    pub fn begin_small(&mut self) {
        self.begin(false, false);
        self.is_small = true;
    }

    pub fn begin_dry(&mut self, is_hdr: bool) {
        self.begin(is_hdr, false);
        self.is_dry = true;
    }

    /// What a model has to make before this picture is as it should be. `None` = something else is not here yet either.
    pub fn no_hair(&mut self) -> Option<Vec<(ItemId, u64)>> {
        let left = std::mem::take(&mut self.no_hair);
        (!self.is_waiting).then_some(left)
    }

    pub fn is_dry(&self) -> bool {
        self.is_dry
    }

    /// Now that all films in the picture are known, what they need next is fetched, the soonest first.
    pub fn end(&mut self, media: &dyn MediaPictures) {
        if self.is_dry {
            return self.covers.tidy();
        }
        if !self.is_small {
            self.since_beside = if self.is_beside { 0 } else { self.since_beside.saturating_add(1) };
            if self.since_beside > BEFORE_BESIDE {
                self.wanted_in[1].clear();
            }
            let (own, other) = (usize::from(self.is_beside), usize::from(!self.is_beside));
            self.wanted_in[own].clone_from(&self.wanted);
            self.wanted.extend(self.wanted_in[other].iter().cloned());
        }
        self.wanted.sort_by_key(|w| w.after);
        let mut seen = HashSet::new();
        self.wanted.retain(|w| seen.insert((w.item.id, w.frame)));
        if !self.is_small {
            if !self.is_beside {
                self.was_sharp = std::mem::take(&mut self.sharp);
            }
            media.prepare(self.wanted.drain(..).map(|w| (w.item, w.frame)).collect());
        }
        if let Some(card) = &mut self.card {
            card.let_go();
        }
        self.tidy();
        self.covers.tidy();
    }

    pub fn is_small(&self) -> bool {
        self.is_small
    }

    pub fn is_waiting(&self) -> bool {
        self.is_waiting
    }

    pub fn has_hole(&self) -> bool {
        self.has_hole
    }

    pub fn forget(&mut self) {
        self.card = None;
        self.kept.clear();
        self.covers = Covers::default();
        self.last.clear();
        self.noises = Noises::default();
    }

    /// The next frames are fetched, from the one that is `first` frames of the comp from now, which is at `seconds`.
    pub fn expect(&mut self, item: &Arc<MediaItem>, first: u32, seconds: f64, step: f64) {
        for after in first..=AHEAD {
            let Some(frame) = item.frame_at(seconds + step * f64::from(after - first)) else { continue };
            self.wanted.push(Ahead { after, item: item.clone(), frame });
        }
    }

    /// A file that could not be read, when that must stop the whole picture.
    pub fn fault(&mut self) -> Option<RenderError> {
        self.fault.take()
    }

    /// Light above white is made soft when this film is read.
    pub fn softens(&self, item: &MediaItem) -> bool {
        item.color().1 && !self.is_hdr
    }

    pub fn picture(&mut self, passes: &mut Passes, media: &dyn MediaPictures, ask: &Ask<'_>) -> Option<Picture> {
        let item = ask.item;
        if item.facts.size.contains(&0) {
            return None;
        }
        self.expect(item, 0, ask.seconds, ask.step);
        let (profile, _) = item.color();
        let is_soft = self.softens(item) && !ask.is_open;
        let has_distances = item.scene.as_ref().is_some_and(|s| s.pass == ScenePass::Depth);
        let is_distance = has_distances && (ask.to_look_at || self.is_small);
        let key = Key {
            media: item.id,
            path: item.path.clone(),
            frame: item.frame_at(ask.seconds)?,
            size: item.facts.size,
            halvings: (1.0 / ask.detail.clamp(1e-3, 1.0)).log2().round() as u32,
            profile: profile.code,
            is_soft,
            is_distance,
            is_stored: false,
            is_original: false,
        };
        let place = (ask.layer, item.id, self.is_beside);
        let into = Into::Light { profile, is_soft, is_distance };
        if self.is_dry {
            let (texels, detail) = passes.fit(item.facts.size.map(f64::from), ask.detail);
            let texture = passes.room(texels);
            texture.call(key.name(item));
            return Some(Picture::new(texture, [0.0; 2], detail));
        }
        if media.is_light(item) && !self.is_small && !self.is_beside {
            let key = Key { is_original: true, ..key.clone() };
            if let Some(picture) = self.original(passes, media, ask, (&key, into)) {
                self.last.insert(place, key);
                return Some(picture);
            }
        }
        let answer = match self.is_small {
            true => media.picture_for_list(item, key.frame),
            false => media.picture(item, key.frame),
        };
        match answer {
            Some(Ok(source)) => {
                let picture = self.drawn(passes, &source, ask, (&key, into));
                if !self.is_small {
                    self.last.insert(place, key);
                }
                Some(picture)
            }
            Some(Err(why)) => {
                if media.is_strict() {
                    self.fault = Some(RenderError::File { path: item.path.clone(), error: why });
                } else if self.said.insert(item.path.clone()) {
                    log::warn!("{} is left out: {why}", item.path);
                }
                None
            }
            None => {
                self.is_waiting = true;
                // On its way out of the memory of the decoder, but still on the card.
                if let Some(kept) = self.found(&key) {
                    return Some(kept.picture.clone());
                }
                let last = self.last.get(&place).filter(|_| !self.is_small).cloned();
                let picture = last.and_then(|last| self.found(&last).map(|k| k.picture.clone()));
                self.has_hole |= picture.is_none();
                picture
            }
        }
    }

    /// The film itself in the place of its light copy. `None` = he does not stand still, or it is not here yet, can not be
    /// read or has no room: then the light copy is good enough.
    fn original(
        &mut self,
        passes: &mut Passes,
        media: &dyn MediaPictures,
        ask: &Ask<'_>,
        (key, into): (&Key, Into),
    ) -> Option<Picture> {
        // He changes something in the picture he stood at. It must not get coarser each time.
        let frame = (ask.item.id, key.frame);
        if !ask.closely && !self.was_sharp.contains(&frame) {
            return None;
        }
        if !self.have_room(&Frames { media, item: ask.item, closely: true }, key.frame, 0) {
            return None;
        }
        self.sharp.insert(frame);
        match media.original(ask.item, key.frame) {
            Some(Ok(source)) => Some(self.drawn(passes, &source, ask, (key, into))),
            Some(Err(_)) => None,
            None => {
                self.is_waiting = true;
                self.found(key).map(|kept| kept.picture.clone())
            }
        }
    }

    /// The picture on the card, drawn if it is not there already.
    fn drawn(
        &mut self,
        passes: &mut Passes,
        source: &Arc<app_media::Picture>,
        ask: &Ask<'_>,
        (key, into): (&Key, Into),
    ) -> Picture {
        if let Some(kept) = self.found(key).filter(|k| k.source.as_ptr() == Arc::as_ptr(source)) {
            return kept.picture.clone();
        }
        let card = self.card.get_or_insert_with(|| FilmPass::new(&passes.gpu));
        let picture = card.draw(passes, source, ask.item.facts.size, ask.detail, into);
        picture.texture.call(key.name(ask.item));
        let (source, used) = (Arc::downgrade(source), self.clock);
        self.kept.insert(key.clone(), Kept { picture: picture.clone(), source, used });
        picture
    }

    fn found(&mut self, key: &Key) -> Option<&Kept> {
        self.clock += 1;
        let kept = self.kept.get_mut(key)?;
        kept.used = self.clock;
        Some(kept)
    }

    /// The oldest go when there are too many.
    fn tidy(&mut self) {
        let bytes = |k: &Kept| k.picture.texture.size().iter().map(|n| *n as usize).product::<usize>() * TEXEL;
        let mut all: usize = self.kept.values().map(bytes).sum();
        while all > MOST_BYTES && self.kept.len() > 1 {
            let Some(oldest) = self.kept.iter().min_by_key(|(_, k)| k.used).map(|(key, _)| key.clone()) else { break };
            all -= self.kept.remove(&oldest).as_ref().map_or(0, bytes);
        }
        let kept = &self.kept;
        self.last.retain(|_, key| kept.contains_key(key));
    }
}
