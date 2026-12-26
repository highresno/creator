//! His own project file: how the app writes to it without taking anything from anyone, and whether it is still as the app
//! left it.

use crate::along::Along;
use crate::kept_files::keep_earlier;
use app_commands::file_names::free;
use app_format::{FileError, Opened};
use app_project::{Project, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// A project that is about to be opened, and the file it belongs to.
#[derive(Default)]
pub struct Taken {
    pub store: Store,
    pub file: Option<PathBuf>,
    pub sign: Option<String>,
    /// What is in the file. Nothing = not known, so it is written when he leaves the project.
    pub written: Arc<Project>,
}

/// Whether his file has what he did.
#[derive(Debug, PartialEq)]
pub enum InFile {
    /// With the sign of what was last written or read there.
    Yes(Option<String>),
    /// Someone else has changed it since it was read here. It was left alone.
    ChangedElsewhere,
}

/// What he did, on its way into his file. It can be sent to another thread: his disk may be slow, or far away.
pub struct ToFile {
    pub file: PathBuf,
    /// Of what was in the file when it was last read or written here.
    pub sign: Option<String>,
    /// What is in the file. The same = nothing to write.
    pub written: Arc<Project>,
    pub project: Arc<Project>,
    /// Where the file as it was is kept.
    pub earlier: PathBuf,
    pub along: Along,
}

impl ToFile {
    pub fn write(&self) -> Result<InFile, FileError> {
        let there = sign_of(&self.file);
        let is_changed = there.is_some() && self.sign.is_some() && there != self.sign;
        let is_same = there.is_some() && self.project.same_content(&self.written);
        if is_same && (is_changed || self.along.is_all_in(&self.project, &self.file)) {
            return Ok(InFile::Yes(self.sign.clone()));
        }
        if is_changed {
            log::warn!("{} was changed by someone else, so it is left alone", self.file.display());
            return Ok(InFile::ChangedElsewhere);
        }
        // More of what goes along is no other work. But the same project may be written in other words now, when something
        // in it was not known here.
        if there != Some(self.coming_sign()?) {
            keep_earlier(&self.earlier, &self.file);
        }
        self.along.save(&self.project, Some(&self.file), &self.file)?;
        Ok(InFile::Yes(sign_of(&self.file)))
    }

    /// The sign the file will have when it is written.
    pub fn coming_sign(&self) -> Result<String, FileError> {
        Ok(sign(app_format::write(&self.project)?.as_bytes()))
    }
}

pub fn changed(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// Of the project in it, not of what goes along with it. `None` = there is no such file now.
pub fn sign_of(file: &Path) -> Option<String> {
    app_format::bytes_of(file).ok().map(|bytes| sign(&bytes))
}

fn sign(bytes: &[u8]) -> String {
    format!("{}-{:08x}", bytes.len(), crc32fast::hash(bytes))
}

/// Is the project file still as it was when the app left it? `when` the work was written, for work without a sign.
pub fn belongs_to(work: Opened, when: Option<SystemTime>, along: &Along, news: &mut Vec<&'static str>) -> Taken {
    let Opened { store, about, .. } = work;
    let Some(file) = about.work_on else { return Taken { store, ..Taken::default() } };
    let there = sign_of(&file);
    let is_as_it_was = match (&there, &about.file_sign) {
        // Its disk is gone: he goes on, and it is written when the disk is there again.
        (None, _) => return Taken { store, file: Some(file), sign: about.file_sign, written: Arc::default() },
        (Some(now), Some(was)) => now == was || about.coming_sign.as_ref() == Some(now),
        (Some(_), None) => changed(&file) <= when,
    };
    if is_as_it_was {
        let is_in_file = !about.not_in_file && about.file_sign.is_some();
        let written = if is_in_file { Arc::clone(store.project()) } else { Arc::default() };
        return Taken { store, file: Some(file), sign: there, written };
    }
    // It was changed on another computer, or put back from a copy.
    match app_format::open(&file) {
        Ok(other) if !about.not_in_file || other.store.project().same_content(store.project()) => {
            let written = Arc::clone(other.store.project());
            Taken { store: other.store, file: Some(file), sign: there, written }
        }
        Ok(_) => {
            news.push("message.file_changed_elsewhere");
            let own = free(&file);
            log::warn!("{} has other work in it: this goes on as {}", file.display(), own.display());
            match along.save(store.project(), Some(&file), &own) {
                Ok(()) => {
                    let (sign, written) = (sign_of(&own), Arc::clone(store.project()));
                    Taken { store, file: Some(own), sign, written }
                }
                Err(why) => {
                    log::error!("{} could not be written: {why}", own.display());
                    Taken { store, ..Taken::default() }
                }
            }
        }
        Err(why) => {
            log::error!("{} can not be opened: {why}", file.display());
            news.push("message.file_unreadable");
            Taken { store, ..Taken::default() }
        }
    }
}
