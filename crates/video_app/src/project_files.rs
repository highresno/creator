//! What commands ask for about files, done by the window: the project file, and files dropped from outside.

use crate::Window;
use crate::choosing::show_in_folder;
use crate::moving::Move;
use app_commands::browse::ChooseFor;
use app_commands::file_names::file_name;
use app_commands::keys::Panel;
use app_commands::{ExportProgress, FileRequest, FilesFor, LayoutRequest, Notice, ViewRequest};
use app_format::{EXTENSION, FileError};
use app_ui_kit::Context;
use eframe::egui::ViewportCommand;
use std::path::{Path, PathBuf};

impl Window {
    /// Every frame.
    pub(crate) fn look_after_files(&mut self, ctx: &Context) {
        self.look_after_move();
        if self.is_moving() {
            return;
        }
        for request in std::mem::take(&mut self.desk.app.file_requests) {
            self.file_request(request, ctx);
        }
        self.look_after_browse(ctx);
        self.look_after_going();
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        self.dropped(dropped.iter().map(|f| f.path().to_path_buf()).collect());
        self.desk.app.look_after_files();
        self.name_the_window(ctx);
    }

    /// The file he has open stands on the window, so he can find it among others.
    fn name_the_window(&mut self, ctx: &Context) {
        let file = self.work.as_ref().and_then(|w| w.file()).and_then(Path::file_stem);
        let app = crate::name_of_this_build();
        let title = file.map_or_else(|| app.clone(), |f| format!("{} \u{2013} {app}", f.to_string_lossy()));
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn file_request(&mut self, request: FileRequest, ctx: &Context) {
        match request {
            FileRequest::Choose(what) => self.choose(ChooseFor::Files(what)),
            FileRequest::OpenProject => self.choose(ChooseFor::OpenProject),
            FileRequest::SaveProjectAs => self.choose(ChooseFor::SaveProjectAs),
            FileRequest::NewProject if self.is_moving_files() => {}
            FileRequest::NewProject => self.leave_for(Move::New),
            FileRequest::Unsaved(answer) => self.answer_unsaved(answer),
            FileRequest::ShowInFolder(media) => {
                if let Some(media) = self.desk.app.store.project().media_item(media) {
                    app_media::files_of(Path::new(&media.path)).first().iter().for_each(|file| show_in_folder(file));
                }
            }
            FileRequest::ChooseExportPlace => self.choose(ChooseFor::ExportPlace),
            FileRequest::StartExport => self.films.start(&mut self.desk.app),
            FileRequest::ChooseFolder => self.choose(ChooseFor::Folder),
            FileRequest::ChooseLibrary => self.choose(ChooseFor::Library),
            FileRequest::ShowFilm(film) => {
                if let Some(ExportProgress::Done(path)) = self.desk.app.films.of(&film).map(|f| &f.progress) {
                    show_in_folder(path);
                }
            }
            FileRequest::ShowExport => {
                if let ExportProgress::Done(path) = &self.desk.app.export.progress {
                    show_in_folder(path);
                }
            }
            FileRequest::ChooseFont => self.choose(ChooseFor::Font),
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

    /// What is being moved belongs to the project that is open, so he stays in it until that is done. Tells him.
    pub(crate) fn is_moving_files(&mut self) -> bool {
        let is_moving = self.desk.app.browse.is_moving_files();
        if is_moving {
            self.desk.app.notices.push(Notice::new("message.moving_files", ""));
        }
        is_moving
    }

    pub fn open_project(&mut self, file: &Path) {
        if self.is_moving_files() {
            let media = std::mem::take(&mut self.come_along);
            return self.import(media);
        }
        self.leave_for(Move::Open(file.to_path_buf()));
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
