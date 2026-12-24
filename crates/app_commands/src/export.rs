//! What he has set for the next film, and how far the one being made has come. The window makes it; the panel shows it.

use crate::{ActsOn, App, Command, FileRequest, Need, ViewRequest};
use app_media::FilmKind;
use app_project::CompId;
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
}

impl Default for ExportChoice {
    fn default() -> Self {
        Self { kind: FilmKind::Prores422Hq.code().to_owned(), alpha: true, folder: None }
    }
}

impl ExportChoice {
    pub fn kind(&self) -> FilmKind {
        FilmKind::from_code(&self.kind).unwrap_or(FilmKind::Prores422Hq)
    }

    pub fn set_kind(&mut self, kind: FilmKind) {
        kind.code().clone_into(&mut self.kind);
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
    /// He has asked for it to stop.
    Stopping,
    Done(PathBuf),
    /// Why, as the code of its words.
    Failed(&'static str),
}

impl ExportProgress {
    pub fn is_working(&self) -> bool {
        matches!(self, Self::Waiting | Self::Working { .. } | Self::Stopping)
    }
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
}

impl ExportDesk {
    pub fn is_working(&self) -> bool {
        self.progress.is_working()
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

pub fn commands() -> Vec<Command> {
    vec![Command::new("file.export", Need::Comp, ActsOn::NotLayers, |app| {
        app.requests.push(ViewRequest::OpenExport);
        app.ready_for_export();
        Ok(())
    })]
}

impl App {
    /// A film that is being made is shown as it is. Else the open comp is the next one.
    fn ready_for_export(&mut self) {
        if self.export.is_working() {
            return;
        }
        let Some(comp) = self.comp() else { return };
        let name = app_labels::name(&comp.name, None);
        let id = comp.id;
        let folder = self.export.choice.folder.clone().unwrap_or_default();
        self.export.comp = Some(id);
        self.export.path = free(&folder.join(format!("{}.{FILM}", as_file_name(&name))));
        self.export.replace = false;
        self.export.progress = ExportProgress::None;
    }

    /// Any film at all, from the window or from Render.
    pub fn is_making_films(&self) -> bool {
        self.export.is_working() || self.films.is_working()
    }

    pub fn start_export(&mut self) {
        if !self.export.is_working() {
            self.export.find_free_place();
            self.file_requests.push(FileRequest::StartExport);
        }
    }
}

/// Windows does not allow all letters in the name of a file, and no dot or space at its end.
pub(crate) fn as_file_name(name: &str) -> String {
    let allowed = |c: char| !c.is_control() && !r#"<>:"/\|?*"#.contains(c);
    let kept: String = name.chars().map(|c| if allowed(c) { c } else { '_' }).collect();
    let kept = kept.trim_end_matches(['.', ' ']).trim_start();
    if kept.is_empty() { "_".to_owned() } else { kept.to_owned() }
}

/// This name, or with the lowest number that is free.
fn free(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let numbered = (2..).map(|n| path.with_file_name(format!("{stem} {n}.{FILM}")));
    std::iter::once(path.to_path_buf()).chain(numbered).find(|p| !p.exists()).unwrap_or_default()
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
    fn a_name_can_always_be_a_file() {
        assert_eq!(as_file_name(" Intro: 1/2? "), "Intro_ 1_2_");
        assert_eq!(as_file_name("..."), "_");
    }

    #[test]
    fn only_a_kind_with_room_for_it_keeps_what_is_see_through() {
        let mut choice = ExportChoice::default();
        assert!(!choice.keeps_alpha());
        choice.set_kind(FilmKind::Prores4444);
        assert!(choice.keeps_alpha() && choice.kind() == FilmKind::Prores4444);
    }
}
