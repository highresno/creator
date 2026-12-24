//! Files on the way into the project, and what has happened to those that are in it.

use crate::{App, Notice};
use app_media::{Details, Files, Found};
use app_project::{BinId, FileAbout, ItemId, MediaId, NewMedia, SoundAbout, Thing};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// What files are looked into for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesFor {
    /// Into this bin, or beside all of them.
    Import(Option<BinId>),
    /// Takes the place of this one. `same` = it is the same film, found somewhere else.
    Change { media: MediaId, same: bool },
    /// Read again: it may be longer or larger than it was.
    Again(MediaId),
}

/// Something about files that only the window can do: a dialog, another program, the file the project is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRequest {
    /// Choose files for this.
    Choose(FilesFor),
    ShowInFolder(MediaId),
    /// Read the picked files again.
    Reload,
    /// An empty project. What was open is kept.
    NewProject,
    OpenProject,
    SaveProjectAs,
    /// Where the next film goes.
    ChooseExportPlace,
    /// With what is in `App::export`.
    StartExport,
    /// The film that was made, in its folder.
    ShowExport,
    /// Where the films of this Output go, then to `App::put_film_in`.
    ChooseFilmPlace(ItemId),
    /// What this Output made, in its folder.
    ShowFilm(ItemId),
    /// Then to `App::take_font`.
    ChooseFont,
}

pub type AppFiles = Files<FilesFor>;

impl App {
    /// Once for each frame: takes in the files that have been looked into, and keeps an eye on those of the project.
    pub fn look_after_files(&mut self) {
        self.look_after_search();
        while let Some(looked) = self.files.take_looked() {
            self.take_in(looked.ask, looked.files);
        }
        self.look_after_scenes();
        let project = self.store.project();
        if self.watched.as_ref().is_some_and(|w| Arc::ptr_eq(w, project)) {
            self.files.changed();
        } else {
            self.files.watch(project.media().map(|m| PathBuf::from(&m.path)));
            self.watched = Some(project.clone());
            self.follow_scenes();
        }
    }

    fn take_in(&mut self, ask: FilesFor, files: Vec<Found>) {
        let mut good = Vec::new();
        for file in files {
            let path = file.path.display().to_string();
            match &file.details {
                Ok(details) => good.push(new_media(path, file.bytes, details)),
                Err(why) => {
                    log::warn!("{path} was not taken in: {why}");
                    let name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
                    self.notices.push(Notice { label: why.code(), about: name.to_owned() });
                }
            }
        }
        if good.is_empty() {
            return;
        }
        let place = self.place();
        let done = match ask {
            FilesFor::Import(bin) => {
                let bin = bin.filter(|b| self.store.project().bin(*b).is_some());
                let made = self.store.edit("step.import_media", place, |e| Ok(e.add_files(good, bin, now())));
                made.map(|made| self.session.media.pick(made.into_iter().map(Thing::Media)))
            }
            FilesFor::Change { media, same } => {
                let Some(file) = good.into_iter().next() else { return };
                let name = if same { "media.relink" } else { "media.replace" };
                self.store.edit(name, place, |e| e.change_file(media, file, same))
            }
            FilesFor::Again(media) => {
                let (Some(file), Some(item)) = (good.into_iter().next(), self.store.project().media_item(media)) else {
                    return;
                };
                let known = (&item.facts, &item.about, &item.color.from_file);
                if known == (&file.facts, &file.about, &file.color_profile) {
                    return;
                }
                self.store.edit("media.reload", place, |e| e.change_file(media, file, true))
            }
        };
        if let Err(why) = done {
            log::error!("files could not go into the project: {why}");
        }
    }
}

fn new_media(path: String, bytes: u64, details: &Details) -> NewMedia {
    let (picture, sound) = (details.picture.as_ref(), details.sound.as_ref());
    let format = picture.map(|p| &p.format).or(sound.map(|s| &s.format)).cloned().unwrap_or_default();
    let sound = sound.map(|s| SoundAbout { rate: s.rate, channels: u16::try_from(s.channels.len()).unwrap_or(0) });
    let about = FileAbout { format, alpha: picture.is_some_and(|p| p.alpha), bytes, sound };
    NewMedia { path, facts: details.facts.clone(), about, color_profile: details.color_profile.map(Into::into) }
}

/// In seconds since 1970, as `Filing::added`.
pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}
