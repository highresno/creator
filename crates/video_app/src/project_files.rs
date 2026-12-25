//! What commands ask for about files, done by the window: dialogs, the project file, files dropped from outside.

use crate::Window;
use crate::file_dialogs::{Dialog, show_in_folder};
use app_commands::{ExportProgress, FileRequest, FilesFor, Notice};
use app_format::{EXTENSION, FileError};
use app_project::Store;
use app_ui_kit::Context;
use eframe::egui::ViewportCommand;
use std::path::{Path, PathBuf};

impl Window {
    /// Every frame.
    pub(crate) fn look_after_files(&mut self, ctx: &Context, frame: &eframe::Frame) {
        for request in std::mem::take(&mut self.desk.app.file_requests) {
            self.file_request(request, ctx, frame);
        }
        while let Some((what, files)) = self.dialogs.take() {
            self.chosen(what, files);
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        self.dropped(dropped.iter().map(|f| f.path().to_path_buf()).collect());
        self.desk.app.look_after_files();
        self.name_the_window(ctx);
    }

    /// The file he has open stands on the window, so he can find it among others.
    fn name_the_window(&mut self, ctx: &Context) {
        let file = self.work.as_ref().and_then(|w| w.file()).and_then(Path::file_stem);
        let app = app_labels::text("app.name");
        let title = file.map_or_else(|| app.to_owned(), |f| format!("{} \u{2013} {app}", f.to_string_lossy()));
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn file_request(&mut self, request: FileRequest, ctx: &Context, frame: &eframe::Frame) {
        let folder = self.work.as_ref().map(|w| w.projects_folder());
        match request {
            FileRequest::Choose(what) => {
                let several = matches!(what, FilesFor::Import(_));
                self.dialogs.open(Dialog::Files(what), several, None, frame);
            }
            FileRequest::OpenProject => self.dialogs.open(Dialog::OpenProject, false, folder, frame),
            FileRequest::SaveProjectAs => self.dialogs.open(Dialog::SaveProjectAs, false, folder, frame),
            FileRequest::NewProject => self.new_project(),
            FileRequest::ShowInFolder(media) => {
                if let Some(media) = self.desk.app.store.project().media_item(media) {
                    app_media::files_of(Path::new(&media.path)).first().iter().for_each(|file| show_in_folder(file));
                }
            }
            FileRequest::ChooseExportPlace => {
                let path = &self.desk.app.export.path;
                self.dialogs.save_film(Dialog::ExportPlace, path, frame);
            }
            FileRequest::StartExport => self.films.start(&mut self.desk.app),
            FileRequest::ChooseFilmPlace(output) => {
                if let Some((path, _)) = self.desk.app.film_place(output) {
                    self.dialogs.save_film(Dialog::FilmPlace(output), &path, frame);
                }
            }
            FileRequest::ShowFilm(output) => {
                if let Some(ExportProgress::Done(path)) = self.desk.app.films.of(output).map(|f| &f.progress) {
                    show_in_folder(path);
                }
            }
            FileRequest::ShowExport => {
                if let ExportProgress::Done(path) = &self.desk.app.export.progress {
                    show_in_folder(path);
                }
            }
            FileRequest::ChooseFont => self.dialogs.open(Dialog::Font, false, None, frame),
            FileRequest::ConnectAi(program) => {
                if let Some(ai) = &self.ai {
                    ai.connect(program, ctx);
                }
            }
            FileRequest::Close { anyway } => {
                self.may_close = anyway;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            FileRequest::Reload => self.desk.app.reload_media(),
        }
    }

    fn chosen(&mut self, what: Dialog<FilesFor>, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        match (what, files.first()) {
            (Dialog::Files(what), _) => self.desk.app.look_into(what, files),
            (Dialog::OpenProject, Some(file)) => self.open_project(file),
            (Dialog::SaveProjectAs, Some(file)) => self.save_project_as(file),
            (Dialog::ExportPlace, Some(file)) => self.desk.app.export.put_in(file.clone()),
            (Dialog::FilmPlace(output), Some(file)) => {
                let done = self.desk.app.put_film_in(output, file);
                self.desk.check(done);
            }
            (Dialog::Font, Some(file)) => self.open_font(file),
            (_, None) => {}
        }
    }

    pub fn open_font(&mut self, file: &Path) {
        let about = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match std::fs::read(file) {
            Ok(bytes) => match self.desk.app.take_font(file, bytes) {
                Ok(true) => {}
                Ok(false) => self.desk.app.notices.push(Notice::new("message.no_font", about)),
                Err(why) => self.desk.check(Err(why)),
            },
            Err(why) => {
                log::warn!("{} could not be read: {why}", file.display());
                self.desk.app.notices.push(Notice::new("message.file_disk", about));
            }
        }
    }

    /// Files let go over the window: a project is opened, everything else goes into the media.
    pub fn dropped(&mut self, files: Vec<PathBuf>) {
        let (projects, media): (Vec<_>, Vec<_>) =
            files.into_iter().partition(|f| f.extension().is_some_and(|e| e == EXTENSION));
        if let Some(project) = projects.first() {
            self.open_project(project);
        } else if !media.is_empty() {
            let bin = self.desk.app.bin_for_new();
            self.desk.app.look_into(FilesFor::Import(bin), media);
        }
    }

    fn new_project(&mut self) {
        let new = match &mut self.work {
            Some(work) => work.start_new(&self.desk.app.store),
            None => Ok(Store::default()),
        };
        self.take_project(new);
    }

    pub fn open_project(&mut self, file: &Path) {
        let opened = match &mut self.work {
            Some(work) => work.go_to(&self.desk.app.store, file),
            None => app_format::open(file).map(|o| o.store),
        };
        self.take_project(opened);
    }

    pub fn save_project_as(&mut self, file: &Path) {
        let saved = match &mut self.work {
            Some(work) => work.save_as(&self.desk.app.store, file),
            None => app_format::save(self.desk.app.store.project(), file),
        };
        self.say_what_went_wrong(saved);
    }

    fn take_project(&mut self, store: Result<Store, FileError>) {
        if let Some(store) = self.say_what_went_wrong(store) {
            self.desk.app.take_project(store);
        }
    }

    fn say_what_went_wrong<T>(&mut self, done: Result<T, FileError>) -> Option<T> {
        done.inspect_err(|why| {
            log::error!("a project file: {why}");
            self.desk.say(match why {
                FileError::Disk(_) => "message.file_disk",
                FileError::Unreadable(_) | FileError::Broken(_) => "message.file_unreadable",
                FileError::TooNew { .. } => "message.file_too_new",
            });
        })
        .ok()
    }
}
