//! Files on the way into the project, and what has happened to those that are in it.

use crate::{App, Notice};
use app_media::{Details, Files, Found, is_in_sequence, is_sequence};
use app_project::graph::FilmId;
use app_project::{BinId, Edit, EditError, FileAbout, MediaId, MediaItem, NewMedia, Runner, SoundAbout, Thing};
use app_time::Frame;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// What files are looked into for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesFor {
    /// Into this bin, or beside all of them.
    Import(Option<BinId>),
    /// Takes the place of this one. `same` = it is the same film, found somewhere else.
    Change { media: MediaId, same: bool },
    /// The others that are missing may lie where he found the first in [`App::relinking`].
    OthersMissing,
    /// The film that numbered pictures make together. Those that no layer shows go: the film stands for them.
    Sequence,
    /// Read again: it may be longer or larger than it was.
    Again(MediaId),
}

/// Something about files that only the window can do: a dialog, another program, the file the project is in.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The folder for the values in `App::folder_for`, then to `App::put_folder`.
    ChooseFolder,
    /// Another folder for the library.
    ChooseLibrary,
    /// A film that was made, in its folder.
    ShowFilm(FilmId),
    /// Then to `App::take_font`.
    ChooseFont,
    /// So that this program can reach the app.
    ConnectAi(AiProgram),
    /// He was asked whether to save a project without a file before he leaves it.
    Unsaved(Unsaved),
    /// He was asked: the app closes now. `anyway` = also when it loses something.
    Close {
        anyway: bool,
    },
}

/// What to do with a project that has no file, before another takes its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsaved {
    Save,
    /// It still goes among the unsaved ones, should he regret it.
    LetGo,
    Stay,
}

/// A program where he asks an AI to do something in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProgram {
    ClaudeApp,
    ClaudeCode,
}

impl AiProgram {
    pub const ALL: [Self; 2] = [Self::ClaudeApp, Self::ClaudeCode];

    /// What it is called on screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::ClaudeApp => "ai_program.claude_app",
            Self::ClaudeCode => "ai_program.claude_code",
        }
    }
}

pub type AppFiles = Files<FilesFor>;

impl App {
    /// Once for each frame: takes in the files that have been looked into, and keeps an eye on those of the project.
    pub fn look_after_files(&mut self) {
        self.look_after_search();
        self.store.run_expressions(Runner(self.expressions.clone()));
        // While he drags or a colour picker stands open nothing else can be changed: they wait until he is done.
        while !self.store.is_dragging()
            && let Some(looked) = self.files.take_looked()
        {
            self.take_in(looked.ask, looked.files);
        }
        self.look_after_scenes();
        self.look_after_cutouts();
        self.look_after_traces();
        self.look_after_surveys();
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
        if ask == FilesFor::OthersMissing {
            return self.relink_others(&files);
        }
        let mut good = Vec::new();
        for file in files {
            let path = file.path.display().to_string();
            let name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
            match &file.details {
                Ok(details) => {
                    if details.picture.as_ref().is_some_and(|p| p.lost_alpha) && !matches!(ask, FilesFor::Again(_)) {
                        self.notices.push(Notice::new("message.film_lost_alpha", name.to_owned()));
                    }
                    if !file.holes.is_empty() && !matches!(ask, FilesFor::Again(_)) {
                        self.notices.push(Notice::new("message.pictures_missing", format!("{name}: {}", file.holes)));
                    }
                    good.push((self.new_media(ask, &file, details), file.folders.clone()));
                }
                Err(why) => {
                    log::warn!("{path} was not taken in: {why}");
                    self.notices.push(Notice::new(why.code(), name.to_owned()));
                }
            }
        }
        if good.is_empty() {
            return;
        }
        let place = self.place();
        let done = match ask {
            FilesFor::Import(bin) => self.import_files(bin, good),
            FilesFor::Sequence => {
                let files = good.into_iter().map(|(file, _)| file).collect();
                let made = self.store.edit("media.make_sequence", place, |e| in_place_of_pictures(e, files));
                made.map(|made| self.session.media.pick(made.into_iter().map(Thing::Media)))
            }
            FilesFor::Change { media, same } => {
                let Some((file, _)) = good.into_iter().next() else { return };
                if same {
                    return self.relink(media, file);
                }
                self.store.edit("media.replace", place, |e| e.change_file(media, file, false))
            }
            FilesFor::OthersMissing => Ok(()),
            FilesFor::Again(media) => {
                let (Some((file, _)), Some(item)) = (good.into_iter().next(), self.store.project().media_item(media))
                else {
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

impl App {
    pub(crate) fn new_media(&self, ask: FilesFor, file: &Found, details: &Details) -> NewMedia {
        let project = self.store.project();
        let known = match ask {
            FilesFor::Change { media, .. } | FilesFor::Again(media) => project.media_item(media),
            _ => None,
        };
        // Numbered pictures do not say how fast they go: as before, else one for each frame of the open comp.
        let rate = known.and_then(|m| m.facts.fps).or(self.comp().map(|c| c.fps));
        let details = match rate.filter(|_| is_sequence(&file.path)) {
            Some(rate) => &details.clone().at_rate(rate),
            None => details,
        };
        new_media(file.path.display().to_string(), file.bytes, details)
    }
}

fn in_place_of_pictures(edit: &mut Edit<'_>, films: Vec<NewMedia>) -> Result<Vec<MediaId>, EditError> {
    let project = edit.project();
    let shown: BTreeSet<MediaId> = project.comps().flat_map(|c| c.layers()).filter_map(|l| l.kind.media()).collect();
    let mut plan = Vec::new();
    for film in films {
        let is_one = |m: &&Arc<MediaItem>| is_in_sequence(Path::new(&m.path), Path::new(&film.path));
        let pictures: Vec<_> = project.media().filter(is_one).collect();
        let bin = pictures.first().and_then(|m| m.filing.bin);
        let gone: Vec<Thing> = pictures.iter().filter(|m| !shown.contains(&m.id)).map(|m| Thing::Media(m.id)).collect();
        plan.push((film, bin, gone));
    }
    let mut made = Vec::new();
    for (film, bin, gone) in plan {
        made.extend(edit.add_files(vec![film], bin, now()));
        edit.remove(&gone, Frame(0))?;
    }
    Ok(made)
}

pub(crate) fn new_media(path: String, bytes: u64, details: &Details) -> NewMedia {
    let (picture, sound) = (details.picture.as_ref(), details.sound.as_ref());
    let format = picture.map(|p| &p.format).or(sound.map(|s| &s.format)).cloned().unwrap_or_default();
    let sound = sound.map(|s| SoundAbout { rate: s.rate, channels: u16::try_from(s.channels.len()).unwrap_or(0) });
    let about = FileAbout { format, alpha: picture.is_some_and(|p| p.alpha), bytes, sound };
    NewMedia { path, facts: details.facts.clone(), about, color_profile: details.color_profile.map(Into::into) }
}

/// In seconds since 1970, as `Filing::added`.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}
