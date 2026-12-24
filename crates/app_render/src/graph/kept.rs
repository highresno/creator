//! What graphs have drawn, kept from one picture to the next. Everything has a key made from all it depends on, so when he
//! changes a value only what comes after it is drawn again, and nothing has to be told that something has changed.

use super::Made;
use super::measure::MeasurePass;
use super::watch::Watching;
use crate::picture::Picture;
use crate::pool::Texture;
use app_project::{ParamKey, graph::Ran};
use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// The memory on the card for this. He has 16 GB, and films take a share too.
const MOST_BYTES: usize = 768 << 20;
/// Eight bytes for each texel.
const TEXEL: usize = 8;
/// Numbers are small. When there are this many, all are worked out again.
const MOST_NUMBERS: usize = 20_000;

/// What all visible texels of a picture say together, and its lowest and highest number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Measured {
    pub average: [f64; 3],
    pub range: [f64; 2],
}

/// What came out of a repeat: a picture or nothing for each of its lines, and the numbers.
#[derive(Clone, Default)]
pub(crate) struct Rounds {
    pub lines: Lines,
    pub ran: Ran,
    /// What the last round began with.
    pub last: Lines,
}

pub(crate) type Lines = HashMap<ParamKey, Option<Made>>;

struct Entry {
    /// `None` = it gives nothing.
    picture: Option<Picture>,
    used: u64,
}

#[derive(Default)]
pub(crate) struct Kept {
    pictures: HashMap<u64, Entry>,
    measured: HashMap<u64, Measured>,
    repeats: HashMap<u64, (Rounds, u64)>,
    /// Textures that come from outside, held so that the same one always means the same picture.
    known: HashMap<usize, (Arc<Texture>, u64, u64)>,
    pub measure: Option<MeasurePass>,
    pub watching: Vec<Watching>,
    /// A node is drawn again only to see how long it takes: what is kept does not count.
    pub is_timing: bool,
    clock: u64,
    last_id: u64,
}

impl Kept {
    /// A new picture begins.
    pub fn begin(&mut self) {
        self.clock += 1;
        self.watching.clear();
        let now = self.clock;
        self.known.retain(|_, (.., used)| *used + 1 >= now);
        self.repeats.retain(|_, (_, used)| *used + 1 >= now);
        if self.measured.len() > MOST_NUMBERS {
            self.measured.clear();
        }
        self.tidy();
    }

    /// The oldest go when there are too many.
    fn tidy(&mut self) {
        let mut all: usize = self.pictures.values().map(bytes).sum();
        if all <= MOST_BYTES {
            return;
        }
        let mut by_age: Vec<_> = self.pictures.iter().map(|(key, e)| (e.used, *key)).collect();
        by_age.sort_unstable();
        for (_, key) in by_age {
            if all <= MOST_BYTES {
                break;
            }
            all -= self.pictures.remove(&key).as_ref().map_or(0, bytes);
        }
    }

    pub fn picture(&mut self, key: u64) -> Option<Option<Picture>> {
        let entry = self.pictures.get_mut(&key)?;
        entry.used = self.clock;
        Some(entry.picture.clone())
    }

    pub fn keep(&mut self, key: u64, picture: Option<Picture>) {
        self.pictures.insert(key, Entry { picture, used: self.clock });
    }

    pub fn measured(&self, key: u64) -> Option<Measured> {
        self.measured.get(&key).copied()
    }

    pub fn keep_measured(&mut self, key: u64, measured: Measured) {
        self.measured.insert(key, measured);
    }

    pub fn rounds(&mut self, key: u64) -> Option<Rounds> {
        let (rounds, used) = self.repeats.get_mut(&key)?;
        *used = self.clock;
        Some(rounds.clone())
    }

    pub fn keep_rounds(&mut self, key: u64, rounds: Rounds) {
        self.repeats.insert(key, (rounds, self.clock));
    }

    /// A number for a picture that was drawn by something else.
    pub fn id_of(&mut self, picture: &Picture) -> u64 {
        let place = Arc::as_ptr(&picture.texture) as usize;
        let id = if let Some((_, id, used)) = self.known.get_mut(&place) {
            *used = self.clock;
            *id
        } else {
            let id = self.new_id();
            self.known.insert(place, (picture.texture.clone(), id, self.clock));
            id
        };
        key_of(&("outside", id, Exact(&[picture.origin[0], picture.origin[1], picture.detail]), picture.loose))
    }

    /// For what is never the same again.
    pub fn new_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }
}

fn bytes(entry: &Entry) -> usize {
    entry.picture.as_ref().map_or(0, |p| p.texture.size().iter().map(|n| *n as usize).product::<usize>() * TEXEL)
}

pub(crate) fn key_of(what: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    what.hash(&mut hasher);
    hasher.finish()
}

/// Numbers, bit by bit.
pub(crate) struct Exact<'a>(pub &'a [f64]);

impl Hash for Exact<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.iter().for_each(|n| n.to_bits().hash(state));
    }
}

/// Anything, as it is written out.
pub(crate) struct Written<'a, T>(pub &'a T);

impl<T: std::fmt::Debug> Hash for Written<'_, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        struct Into<'h, H>(&'h mut H);
        impl<H: Hasher> Write for Into<'_, H> {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                self.0.write(s.as_bytes());
                Ok(())
            }
        }
        let _ = write!(Into(state), "{:?}", self.0);
    }
}
