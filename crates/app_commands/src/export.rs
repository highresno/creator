//! What he has set for the next film, and how far the one being made has come. The window makes it; the panel shows it.

use crate::file_names::{as_file_name, free};
use crate::{ActsOn, App, Command, FileRequest, Need, Reason, ViewRequest};
use app_media::FilmKind;
use app_project::{CompId, StoreId, Thing};
use app_time::Fps;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Remembered from one film to the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportChoice {
    /// The code name of a `FilmKind`.
    kind: String,
    /// Keep what is see-through, with a kind that can.
    pub alpha: bool,
    pub folder: Option<PathBuf>,
    /// The film is so many times smaller than the comp: one of `DIVIDES`.
    divide: u32,
}

impl Default for ExportChoice {
    fn default() -> Self {
        Self { kind: FilmKind::Prores422Hq.code().to_owned(), alpha: true, folder: None, divide: 1 }
    }
}

impl ExportChoice {
    pub fn kind(&self) -> FilmKind {
        // The small ones are for Render, where he chooses how small.
        FilmKind::from_code(&self.kind).filter(|k| !k.is_small()).unwrap_or(FilmKind::Prores422Hq)
    }

    pub fn set_kind(&mut self, kind: FilmKind) {
        kind.code().clone_into(&mut self.kind);
    }

    /// All of the comp, half and a quarter.
    pub const DIVIDES: [u32; 3] = [1, 2, 4];

    pub fn divide(&self) -> u32 {
        Self::DIVIDES.into_iter().find(|d| *d == self.divide).unwrap_or(1)
    }

    pub fn set_divide(&mut self, divide: u32) {
        self.divide = divide;
    }

    pub fn keeps_alpha(&self) -> bool {
        self.alpha && self.kind().can_have_alpha()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum ExportProgress {
    #[default]
    None,
    /// For the films before it.
    Waiting,
    /// Frames, and about how many seconds are left when that can be said.
    Working {
        done: i64,
        all: i64,
        left: Option<f64>,
    },
    /// It is written, and is played through to see that every picture in it is as it was made.
    Checking {
        done: i64,
        all: i64,
    },
    /// He has asked for it to stop.
    Stopping,
    Done(PathBuf),
    /// Why, as the code of its words, and what it is about: a file, for example.
    Failed(&'static str, String),
}

impl ExportProgress {
    pub fn is_working(&self) -> bool {
        matches!(self, Self::Waiting | Self::Working { .. } | Self::Checking { .. } | Self::Stopping)
    }
}

/// What the film is of. Kept while it is made, for the comp may be deleted and the project closed.
#[derive(Debug, Clone, PartialEq)]
pub struct FilmFacts {
    pub name: String,
    pub size: [u32; 2],
    pub fps: Fps,
    pub frames: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportDesk {
    pub choice: ExportChoice,
    /// The comp the window was opened for: he may go to another meanwhile.
    pub comp: Option<CompId>,
    pub path: PathBuf,
    /// He has said that the film at `path` may go.
    pub replace: bool,
    pub progress: ExportProgress,
    /// For this film alone, when it was not he who chose. His own choice stays as it is.
    asked: Option<ExportChoice>,
    /// The project that `comp` is in, and what the film was of when it was begun.
    project: Option<StoreId>,
    begun: Option<FilmFacts>,
}

impl ExportDesk {
    pub fn is_working(&self) -> bool {
        self.progress.is_working()
    }

    /// How the film at hand is made.
    pub fn chosen(&self) -> &ExportChoice {
        self.asked.as_ref().unwrap_or(&self.choice)
    }

    /// He has chosen a place in the system's window, which has asked about a film that is there already.
    pub fn put_in(&mut self, path: PathBuf) {
        self.path = path.with_extension(FILM);
        // With another ending it is another file than the one he was asked about.
        self.replace = self.path == path;
        self.choice.folder = path.parent().map(Path::to_path_buf);
    }

    /// Never over a film that is there, unless he has said so.
    pub fn find_free_place(&mut self) {
        if !self.replace {
            self.path = free(&self.path);
        }
    }
}

pub(crate) const FILM: &str = "mov";

/// He can always see and stop the film that is being made.
fn can_export(app: &App) -> Result<(), Reason> {
    if app.export.is_working() { Ok(()) } else { Need::Comp.check(app) }
}

pub fn commands() -> Vec<Command> {
    vec![Command::new("file.export", Need::Check(can_export), ActsOn::NotLayers, |app| {
        app.requests.push(ViewRequest::OpenExport);
        app.ready_for_export();
        Ok(())
    })]
}

impl App {
    /// A film that is being made is shown as it is. Else the open comp is the next one.
    pub fn ready_for_export(&mut self) {
        if self.export.is_working() {
            return;
        }
        let Some(comp) = self.comp() else { return };
        self.next_film(comp.id, None, None);
    }

    /// What the window for export is about. `None` = that comp is gone, and no film is made of it now.
    pub fn film_facts(&self) -> Option<FilmFacts> {
        let begun = self.export.begun.clone().filter(|_| self.export.progress != ExportProgress::None);
        begun.or_else(|| self.next_facts())
    }

    fn next_facts(&self) -> Option<FilmFacts> {
        let id = self.export.comp.filter(|_| self.export.project == Some(self.store.id()))?;
        let comp = self.store.project().comp(id)?;
        let frames = comp.range.end.0 - comp.range.start.0;
        let size = comp.size.map(|n| n.div_ceil(self.export.chosen().divide()));
        Some(FilmFacts { name: app_labels::name(&comp.name, None), size, fps: comp.fps, frames })
    }

    fn next_film(&mut self, comp: CompId, name: Option<&str>, asked: Option<ExportChoice>) {
        let name = name.map_or_else(|| app_labels::thing(self.store.project(), Thing::Comp(comp)), str::to_owned);
        self.export.asked = asked;
        let folder = self.export.chosen().folder.clone().unwrap_or_default();
        self.export.comp = Some(comp);
        self.export.project = Some(self.store.id());
        self.export.path = free(&folder.join(format!("{}.{FILM}", as_file_name(&name))));
        self.export.replace = false;
        self.export.progress = ExportProgress::None;
    }

    /// A film of this comp, asked for by another than him. Its name is always one that is free.
    pub fn start_film_of(&mut self, comp: CompId, name: Option<&str>, how: ExportChoice) {
        if !self.export.is_working() {
            self.next_film(comp, name, Some(how));
            self.begin_film();
        }
    }

    /// All that are being made or wait.
    pub fn stop_films(&mut self) {
        if self.export.is_working() {
            self.export.progress = ExportProgress::Stopping;
        }
        self.films.stop_all();
    }

    /// Any film at all, from the window or from Render.
    pub fn is_making_films(&self) -> bool {
        self.export.is_working() || self.films.is_working()
    }

    /// He has pressed the button: it is his own choice that counts.
    pub fn start_export(&mut self) {
        if !self.export.is_working() {
            self.export.asked = None;
            self.begin_film();
        }
    }

    fn begin_film(&mut self) {
        if self.export.is_working() {
            return;
        }
        self.export.begun = self.next_facts();
        // The comp may have gone while the window was open.
        if self.export.begun.is_some() {
            self.export.find_free_place();
            self.file_requests.push(FileRequest::StartExport);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    #[test]
    fn a_film_gets_the_name_of_its_comp_and_never_takes_the_place_of_another() {
        let folder = std::env::temp_dir().join(format!("export_names_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (mut app, commands) = (App::default(), Registry::default());
        app.export.choice.folder = Some(folder.clone());
        commands.run("comp.new", &mut app).unwrap();
        commands.run("file.export", &mut app).unwrap();
        let first = app.export.path.clone();
        assert!(first.starts_with(&folder) && first.extension().is_some_and(|e| e == FILM));
        std::fs::write(&first, "a film").unwrap();
        app.start_export();
        assert_ne!(app.export.path, first);
        // Chosen by him in the system's window: then it is that one.
        app.export.put_in(first.clone());
        app.start_export();
        assert_eq!(app.export.path, first);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_a_kind_with_room_for_it_keeps_what_is_see_through() {
        let mut choice = ExportChoice::default();
        assert!(!choice.keeps_alpha());
        choice.set_kind(FilmKind::Prores4444);
        assert!(choice.keeps_alpha() && choice.kind() == FilmKind::Prores4444);
    }
}
