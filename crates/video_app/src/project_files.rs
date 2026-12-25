//! What commands ask for about files, done by the window: dialogs, the project file, files dropped from outside.

use crate::Window;
use crate::file_dialogs::{Dialog, show_in_folder};
use crate::moving::Move;
use app_commands::file_names::file_name;
use app_commands::keys::Panel;
use app_commands::{ExportProgress, FileRequest, FilesFor, LayoutRequest, Notice, ViewRequest};
use app_format::{EXTENSION, FileError};
use app_ui_kit::Context;
use eframe::egui::ViewportCommand;
use std::path::{Path, PathBuf};

impl Window {
    /// Every frame.
    pub(crate) fn look_after_files(&mut self, ctx: &Context, frame: &eframe::Frame) {
        self.look_after_move();
        if self.is_moving() {
            return;
        }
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
            FileRequest::NewProject => self.move_project(Move::New),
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
            files.into_iter().partition(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)));
        if let Some(project) = projects.first() {
            for other in projects.iter().skip(1) {
                self.desk.app.notices.push(Notice::new("message.one_project", file_name(other)));
            }
            self.wait_for_move();
            self.come_along = media;
            self.open_project(project);
        } else {
            self.import(media);
        }
    }

    /// What he lets go over the window comes into Media, so he is to see it there.
    pub(crate) fn import(&mut self, media: Vec<PathBuf>) {
        if !media.is_empty() {
            if self.desk.app.layout.is_away(Panel::Media) {
                self.desk.app.requests.push(ViewRequest::Layout(LayoutRequest::Show(Panel::Media)));
            }
            let bin = self.desk.app.bin_for_new();
            self.desk.app.look_into(FilesFor::Import(bin), media);
        }
    }

    pub fn open_project(&mut self, file: &Path) {
        self.move_project(Move::Open(file.to_path_buf()));
    }

    pub fn save_project_as(&mut self, file: &Path) {
        self.move_project(Move::SaveAs(file.to_path_buf()));
    }

    pub(crate) fn say_what_went_wrong<T>(&mut self, done: Result<T, FileError>, about: &str) -> Option<T> {
        done.inspect_err(|why| {
            log::error!("a project file: {why}");
            let label = match why {
                FileError::Disk(_) => "message.file_disk",
                FileError::Unreadable(_) | FileError::Broken(_) => "message.file_unreadable",
                FileError::TooNew { .. } => "message.file_too_new",
            };
            self.desk.app.notices.push(Notice::new(label, about));
        })
        .ok()
    }
}
