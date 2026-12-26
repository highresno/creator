//! What the files on the screen are: how long a film is, how it looks. Found out on other threads, for what he sees now
//! and nothing else.

use crate::files::new_media;
use crate::media::Entry;
use app_browse::{Item, Wake};
use app_media::{Details, kind_of_ending, look_into};
use app_project::{AnyId, ColorChoice, EntryKind, Filing, MediaId, MediaItem, MediaKind, Name, Thing};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// What is known of a file.
#[derive(Debug, Clone)]
pub enum Face {
    /// It is looked into now.
    Coming,
    /// It has nothing to show.
    None,
    Known(Arc<Entry>),
}

/// So many are remembered.
const MOST: usize = 4000;
const LOOKERS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    /// A file that was changed is another one.
    changed: u64,
    bytes: u64,
}

type Answer = (Key, Option<Details>);

#[derive(Default)]
struct Shared {
    wanted: Mutex<Vec<Key>>,
    is_new: Condvar,
}

pub struct Faces {
    known: HashMap<Key, Face>,
    /// Asked for in this picture.
    asked: Vec<Key>,
    shared: Arc<Shared>,
    /// The threads begin with the first file.
    lookers: Option<Receiver<Answer>>,
    wake: Wake,
    next: u64,
}

impl Faces {
    pub(super) fn new(wake: Wake) -> Self {
        let (known, asked) = (HashMap::new(), Vec::new());
        Self { known, asked, shared: Arc::default(), lookers: None, wake, next: 1 }
    }

    /// Ask for all that is on the screen, in each picture.
    pub fn of(&mut self, item: &Item) -> Face {
        if item.is_folder || kind_of_ending(item.ending()).is_none() {
            return Face::None;
        }
        let key = Key { path: item.path.clone(), changed: item.changed, bytes: item.bytes };
        if let Some(face) = self.known.get(&key) {
            return face.clone();
        }
        self.asked.push(key);
        Face::Coming
    }

    /// Each frame: what has scrolled out of sight before it was looked into is not looked into.
    pub(super) fn take(&mut self) {
        let answers: Vec<Answer> = self.lookers.iter().flat_map(Receiver::try_iter).collect();
        if self.known.len() > MOST {
            self.known.clear();
        }
        for (key, details) in answers {
            let face = details.map_or(Face::None, |details| self.known_as(&key, &details));
            self.known.insert(key, face);
        }
        let mut asked = std::mem::take(&mut self.asked);
        if asked.is_empty() {
            return;
        }
        // The last is taken first.
        asked.reverse();
        *self.shared.wanted.lock().unwrap_or_else(PoisonError::into_inner) = asked;
        if self.lookers.is_none() {
            let (send, answers) = channel();
            for _ in 0..LOOKERS {
                let (shared, send, wake) = (self.shared.clone(), send.clone(), self.wake.clone());
                std::thread::spawn(move || look(&shared, &send, &wake));
            }
            self.lookers = Some(answers);
        }
        self.shared.is_new.notify_all();
    }

    pub(super) fn leave(&mut self) {
        self.asked.clear();
        self.shared.wanted.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    fn known_as(&mut self, key: &Key, details: &Details) -> Face {
        // Not one of the project: only so that it is drawn as those are.
        let id = MediaId::from_number(u64::MAX - self.next);
        self.next += 1;
        let new = new_media(key.path.display().to_string(), key.bytes, details);
        let color = ColorChoice { from_file: new.color_profile, ..ColorChoice::default() };
        let (facts, filing) = (new.facts, Filing::default());
        let item =
            MediaItem { id, name: Name::Source, path: new.path, facts, about: new.about, color, filing, scene: None };
        Face::Known(Arc::new(Entry {
            thing: Thing::Media(id),
            kind: match item.facts.kind {
                MediaKind::Video => EntryKind::Video,
                MediaKind::Image => EntryKind::Image,
                MediaKind::Audio => EntryKind::Audio,
            },
            name: item.file_name().to_owned(),
            size: item.facts.size,
            fps: item.facts.fps,
            seconds: item.facts.seconds,
            filing: item.filing.clone(),
            used_in: Vec::new(),
            missing: false,
            text: String::new(),
            item: Some(Arc::new(item)),
        }))
    }
}

fn look(shared: &Shared, send: &Sender<Answer>, wake: &Wake) {
    loop {
        let key = {
            let mut wanted = shared.wanted.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                match wanted.pop() {
                    Some(key) => break key,
                    None => wanted = shared.is_new.wait(wanted).unwrap_or_else(PoisonError::into_inner),
                }
            }
        };
        let details = look_into(&key.path).map_err(|why| log::info!("{}: {why}", key.path.display())).ok();
        if send.send((key, details)).is_err() {
            return;
        }
        wake();
    }
}
