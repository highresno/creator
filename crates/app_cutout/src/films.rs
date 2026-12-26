//! What a film was called when its cutouts were made. A project file that comes from another computer has frames made of
//! a film that has another date here, and they lie on shelves named after the date it had there.

use crate::fault::CutoutFault;
use crate::order::Order;
use app_frames::{FileMark, look_of};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const FILE: &str = "films.json";

/// A film as it was when something was made of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Film {
    pub path: PathBuf,
    pub mark: FileMark,
    /// Of what is in it: tells the same film with another date from another film.
    pub look: String,
}

/// Which film the names on the shelves are made of, when it is not as it lies here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Marked(Option<[FileMark; 2]>);

impl Marked {
    pub fn new(here: FileMark, there: FileMark) -> Self {
        Self((here != there).then_some([here, there]))
    }

    /// `here` = how it lies here now. When it was changed since, it is another film.
    pub fn of(&self, here: FileMark) -> FileMark {
        match &self.0 {
            Some([was, there]) if *was == here => there.clone(),
            _ => here,
        }
    }
}

/// The marks a film may have, the likeliest last.
pub(crate) struct Marks {
    /// `None` = the film can not be found.
    pub here: Option<FileMark>,
    pub all: Vec<FileMark>,
}

pub(crate) struct Films {
    file: PathBuf,
    known: Vec<Film>,
}

impl Films {
    pub fn in_folder(folder: &Path) -> Self {
        let file = folder.join(FILE);
        let known = match fs::read(&file) {
            Ok(bytes) => from_bytes(&bytes),
            Err(why) => {
                if why.kind() != io::ErrorKind::NotFound {
                    log::warn!("{}: {why}", file.display());
                }
                Vec::new()
            }
        };
        Self { file, known }
    }

    /// The film must be there.
    pub fn marks(&self, order: &Order) -> Result<Marks, CutoutFault> {
        let here = order.mark()?;
        let like: Vec<_> = self.known.iter().filter(|film| film.mark != here && film.mark.may_be(&here)).collect();
        let mut all = Vec::new();
        if !like.is_empty() {
            let look = look_of(&app_media::files_of(&order.film)).map_err(|e| CutoutFault::Film(e.to_string()))?;
            all.extend(like.into_iter().filter(|film| film.look == look).map(|film| film.mark.clone()));
        }
        all.push(here.clone());
        Ok(Marks { here: Some(here), all })
    }

    /// Also when its disk is gone: what was made of it is still its own.
    pub fn marks_anyway(&self, order: &Order) -> Marks {
        self.marks(order).unwrap_or_else(|_| {
            let same = self.known.iter().filter(|film| film.path == order.film);
            Marks { here: None, all: same.map(|film| film.mark.clone()).collect() }
        })
    }

    /// The film as it lies here, by this mark.
    pub fn film(&self, order: &Order, mark: &FileMark) -> Option<Film> {
        let known = self.known.iter().find(|film| film.mark == *mark);
        let look = || look_of(&app_media::files_of(&order.film)).ok();
        let look = known.map(|film| film.look.clone()).or_else(look)?;
        Some(Film { path: order.film.clone(), mark: mark.clone(), look })
    }

    /// They are the last ones known after it.
    pub fn add(&mut self, films: &[Film]) -> io::Result<()> {
        // A project may be taken in while another is written.
        let _alone = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        *self = Self::in_folder(self.file.parent().unwrap_or(Path::new("")));
        let mut known = self.known.clone();
        known.retain(|old| films.iter().all(|film| film.mark != old.mark || film.path != old.path));
        known.extend(films.iter().cloned());
        if known == self.known {
            return Ok(());
        }
        let part = self.file.with_extension("part");
        fs::create_dir_all(self.file.parent().unwrap_or(Path::new("")))?;
        fs::write(&part, to_bytes(&known))?;
        fs::rename(part, &self.file)?;
        self.known = known;
        Ok(())
    }
}

static WRITING: Mutex<()> = Mutex::new(());

pub(crate) fn to_bytes(films: &[Film]) -> Vec<u8> {
    serde_json::to_vec_pretty(films).unwrap_or_default()
}

/// Nothing when it is broken: then the film is only known as it lies here.
pub(crate) fn from_bytes(bytes: &[u8]) -> Vec<Film> {
    serde_json::from_slice(bytes).inspect_err(|why| log::warn!("the films of the cutouts: {why}")).unwrap_or_default()
}
