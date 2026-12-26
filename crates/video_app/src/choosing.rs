//! Where the window for choosing files opens, what becomes of what he chose, and the system's own file explorer.

use crate::Window;
use crate::export::films_folder;
use app_commands::FilesFor;
use app_commands::browse::ChooseFor;
use app_ui_kit::Context;
use eframe::egui::Event;
use std::path::{Path, PathBuf};
use std::process::Command as Program;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A large folder that has got to its new place takes a while to go from the old one.
const LAST_WAIT: Duration = Duration::from_secs(30);

impl Window {
    pub(crate) fn choose(&mut self, what: ChooseFor) {
        let (mut folders, name) = match what {
            ChooseFor::Files(FilesFor::Change { media, .. }) => (self.folder_of(media), String::new()),
            ChooseFor::Files(_) | ChooseFor::Font => (self.desk.app.browse.kept.last.clone(), String::new()),
            ChooseFor::OpenProject => (self.project_folders(), String::new()),
            ChooseFor::SaveProjectAs => (self.project_folders(), self.project_name()),
            ChooseFor::ExportPlace => place_of(&self.desk.app.export.path),
            ChooseFor::Library => (self.desk.app.library_folder.iter().cloned().collect(), String::new()),
            ChooseFor::Folder => (self.desk.app.folder_now().into_iter().collect(), String::new()),
        };
        folders.extend(self.project_folders());
        folders.extend(self.desk.app.browse.kept.last.first().cloned());
        folders.extend(self.work.as_ref().map(|w| w.projects_folder()));
        folders.extend(films_folder());
        folders.retain(|f| f.is_absolute());
        self.desk.app.browse.choose(what, folders, name);
    }

    /// What was chosen, and what has happened on the disk. Every frame.
    pub(crate) fn look_after_browse(&mut self, ctx: &Context) {
        self.follow_files();
        self.desk.app.browse.project_file = self.work.as_ref().and_then(|w| w.file()).map(Path::to_path_buf);
        self.desk.waves.files.hold(self.desk.app.browse.work.held());
        while let Some((what, files)) = self.desk.app.browse.take_chosen() {
            self.chosen(what, files);
        }
        // He may have done something there in another program.
        if ctx.input(|i| i.events.contains(&Event::WindowFocused(true))) {
            self.desk.app.browse.look_again();
        }
    }

    fn follow_files(&mut self) {
        let moves = self.desk.app.look_after_browse();
        if let Some(work) = &mut self.work {
            work.follow(&moves, self.desk.app.store.project());
        }
    }

    /// The app closes. What is on its way to another drive stays where it was, and what is there already is known by the
    /// project before it is saved.
    pub(crate) fn finish_moving_files(&mut self) {
        let began = Instant::now();
        while self.desk.app.browse.is_moving_files() && began.elapsed() < LAST_WAIT {
            self.desk.app.browse.work.stop();
            self.desk.waves.files.hold(self.desk.app.browse.work.held());
            std::thread::sleep(Duration::from_millis(10));
            self.follow_files();
        }
        if self.desk.app.browse.is_moving_files() {
            log::error!("the app closed while files were being moved");
        }
    }

    fn chosen(&mut self, what: ChooseFor, files: Vec<PathBuf>) {
        match (what, files.first()) {
            (ChooseFor::Files(what), Some(_)) => self.desk.app.look_into(what, files),
            (ChooseFor::OpenProject, Some(file)) => self.open_project(file),
            (ChooseFor::SaveProjectAs, Some(file)) => self.save_project_as(file),
            (ChooseFor::ExportPlace, Some(file)) => self.desk.app.export.put_in(file.clone()),
            (ChooseFor::Folder, Some(folder)) => {
                let done = self.desk.app.put_folder(folder);
                self.desk.check(done);
            }
            (ChooseFor::Library, Some(folder)) => {
                if let Some(library) = &mut self.library {
                    library.move_to(folder, &self.desk.app.library);
                }
            }
            (ChooseFor::Font, Some(file)) => self.open_font(file),
            (_, None) => {}
        }
    }

    fn folder_of(&self, media: app_project::MediaId) -> Vec<PathBuf> {
        let item = self.desk.app.store.project().media_item(media);
        item.and_then(|m| Path::new(&m.path).parent()).map(Path::to_path_buf).into_iter().collect()
    }

    /// Where the project is, or belongs.
    fn project_folders(&self) -> Vec<PathBuf> {
        let file = self.work.as_ref().and_then(|w| w.file()).and_then(Path::parent).map(Path::to_path_buf);
        file.into_iter().chain(self.desk.app.home_of_project()).collect()
    }

    /// That of its file, else that of the folder it belongs in.
    fn project_name(&self) -> String {
        let file = self.work.as_ref().and_then(|w| w.file()).and_then(Path::file_stem);
        let name = file.map(|n| n.to_string_lossy().into_owned()).or_else(|| {
            let home = self.desk.app.home_of_project()?;
            home.file_name().map(|n| n.to_string_lossy().into_owned())
        });
        name.unwrap_or_else(|| app_labels::text("file.project_name").to_owned())
    }
}

/// The folder and the name of a film that may not be there yet.
fn place_of(film: &Path) -> (Vec<PathBuf>, String) {
    let name = film.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    (film.parent().map(Path::to_path_buf).into_iter().collect(), name)
}

/// Draws the window again from another thread.
pub fn wake(ctx: &Context) -> app_browse::Wake {
    let ctx = ctx.clone();
    Arc::new(move || ctx.request_repaint())
}

/// Opens the folder a file is in, with the file marked where the system can do that.
pub fn show_in_folder(file: &Path) {
    let run = if cfg!(windows) {
        // The comma belongs there, and the path comes after it by itself so that one with spaces works.
        Program::new("explorer").arg("/select,").arg(file).spawn()
    } else {
        Program::new("xdg-open").arg(file.parent().unwrap_or(file)).spawn()
    };
    if let Err(why) = run {
        log::error!("the folder of {} could not be shown: {why}", file.display());
    }
}
