//! What is wanted, what there is of it, and what is made next.

use app_project::{CompId, MediaItem, Project};
use app_render::Cleaning;
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// So many frames lie in one file. Each can be made on its own, and is soon done.
pub(crate) const PIECE: i64 = 48;

/// One film, cleaned in one way.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Way {
    pub path: String,
    values: [u64; 4],
}

impl Way {
    pub fn new(item: &MediaItem, cleaning: Cleaning) -> Self {
        let Cleaning { strength, color, detail, frames } = cleaning;
        Self { path: item.path.clone(), values: [strength, color, detail, frames as f64].map(f64::to_bits) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Want {
    pub way: Way,
    pub item: Arc<MediaItem>,
    pub cleaning: Cleaning,
    /// First and last, both with.
    pub frames: [i64; 2],
    /// The frame he looks at, when it is in the comp he works in.
    pub near: Option<i64>,
}

/// Those in the comp he works in first.
pub(crate) fn wants(project: &Project, at: Option<(CompId, Frame)>) -> Vec<Want> {
    let mut out = Vec::new();
    for comp in project.comps() {
        for layer in comp.layers() {
            let Some(cleaning) = Cleaning::of_layer(project, comp.id, layer) else { continue };
            let Some(used) = project.film_use(comp, layer, at) else { continue };
            let (item, frames, near) = (used.item.clone(), used.frames, used.near);
            out.push(Want { way: Way::new(&item, cleaning), item, cleaning, frames, near });
        }
    }
    out.sort_by_key(|want| want.near.is_none());
    out
}

/// What the disk has of a way.
#[derive(Default)]
pub(crate) struct Known {
    /// The name of its shelf. `None` = nothing can be made of it.
    pub key: Option<String>,
    /// The files there are, each by its first frame.
    pub made: BTreeMap<i64, PathBuf>,
    /// These could not be made. They are tried again when the file has changed.
    pub broken: BTreeSet<i64>,
}

pub(crate) struct State {
    pub wants: Vec<Want>,
    pub known: HashMap<Way, Known>,
    /// The card is needed for something else.
    pub hold: bool,
    pub media_round: u64,
    /// When what is wanted changed last.
    pub since: Instant,
    /// The disk has given all it may to what is wanted now. No more is made until there is room.
    pub is_full: bool,
    pub is_closing: bool,
}

impl State {
    /// What the disk was not asked about yet.
    pub fn unknown(&self) -> Option<Want> {
        self.wants.iter().find(|want| !self.known.contains_key(&want.way)).cloned()
    }

    /// The film to make now, by its first frame: the nearest to where he is, and rather after than before.
    pub fn next(&self) -> Option<(Want, i64)> {
        self.wants.iter().find_map(|want| {
            let known = self.known.get(&want.way).filter(|known| known.key.is_some())?;
            let [first, last] = want.frames.map(|frame| frame.div_euclid(PIECE));
            let near = want.near.map_or(first, |frame| frame.div_euclid(PIECE));
            let missing = |n: &i64| !known.made.contains_key(&(n * PIECE)) && !known.broken.contains(&(n * PIECE));
            let nearest = (first..=last).filter(missing).min_by_key(|n| ((n - near).abs(), *n < near))?;
            Some((want.clone(), nearest * PIECE))
        })
    }

    pub fn is_wanted(&self, way: &Way, start: i64) -> bool {
        let is_in = |want: &Want| want.frames[0] < start + PIECE && start <= want.frames[1];
        self.wants.iter().any(|want| want.way == *way && is_in(want))
    }

    /// The file a clean frame is in, and which one of it.
    pub fn place(&self, way: &Way, frame: i64) -> Option<(PathBuf, Frame)> {
        let start = frame.div_euclid(PIECE) * PIECE;
        Some((self.known.get(way)?.made.get(&start)?.clone(), Frame(frame - start)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::{MediaFacts, MediaKind, Place, Store};
    use app_time::Fps;

    fn want(strength: f64, frames: [i64; 2], near: Option<i64>) -> Want {
        let mut store = Store::default();
        let facts = MediaFacts {
            kind: MediaKind::Video,
            size: [64, 36],
            fps: Some(Fps::FPS_25),
            seconds: 40.0,
            has_sound: false,
        };
        let place = Place::default();
        let id = store.edit("add", place, |e| Ok(e.add_media("a.mov", "a.mov", facts))).unwrap();
        let item = store.project().media_item(id).unwrap().clone();
        let cleaning = Cleaning { strength, color: 1.0, detail: 0.5, frames: 2 };
        Want { way: Way::new(&item, cleaning), item, cleaning, frames, near }
    }

    fn state(wants: Vec<Want>) -> State {
        let known = || Known { key: Some("a".into()), ..Known::default() };
        let known = wants.iter().map(|want| (want.way.clone(), known())).collect();
        State { wants, known, hold: false, media_round: 0, since: Instant::now(), is_full: false, is_closing: false }
    }

    #[test]
    fn what_he_will_play_next_is_made_first() {
        let mut state = state(vec![want(1.0, [10, 250], Some(100)), want(0.5, [0, 40], None)]);
        let mut order = Vec::new();
        while let Some((want, start)) = state.next() {
            order.push((want.cleaning.strength, start));
            state.known.get_mut(&want.way).unwrap().made.insert(start, PathBuf::from(start.to_string()));
        }
        let first = [96, 144, 48, 192, 0, 240].map(|start| (1.0, start));
        assert_eq!(order, [&first[..], &[(0.5, 0)]].concat());
        let place = state.place(&state.wants[0].way, 100);
        assert_eq!(place, Some((PathBuf::from("96"), Frame(4))));
    }

    #[test]
    fn what_can_not_be_made_holds_nothing_up() {
        let mut state = state(vec![want(1.0, [0, 60], Some(0)), want(0.5, [0, 40], None)]);
        let way = state.wants[0].way.clone();
        state.known.get_mut(&way).unwrap().broken.extend([0, 48]);
        assert_eq!(state.next().map(|(want, start)| (want.cleaning.strength, start)), Some((0.5, 0)));
        assert!(state.is_wanted(&way, 48) && !state.is_wanted(&way, 96));
    }
}
