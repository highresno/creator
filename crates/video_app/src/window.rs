use crate::export::{Films, films_folder};
use crate::file_dialogs::FileDialogs;
use crate::picture::EnginePicture;
use crate::sound::Sound;
use crate::view_file::ViewFile;
use crate::work_file::WorkFile;
use app_commands::{AppFiles, FilesFor};
use app_expr::Scripts;
use app_panels::Shell;
use app_text::Fonts;
use app_ui_kit::{Context, Desk, Ui};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// Everything there is while the app runs.
pub struct Window {
    pub desk: Desk,
    pub shell: Shell,
    pub(crate) picture: Option<EnginePicture>,
    pub(crate) work: Option<WorkFile>,
    pub(crate) dialogs: FileDialogs<FilesFor>,
    pub(crate) title: String,
    pub(crate) films: Films,
    sound: Sound,
    fonts: Receiver<Fonts>,
    view: Option<ViewFile>,
}

impl Window {
    /// `folder` = where his work is kept. `None` keeps nothing, for tests.
    pub fn new(cc: &eframe::CreationContext<'_>, folder: Option<PathBuf>) -> std::io::Result<Self> {
        app_ui_kit::install(&cc.egui_ctx);
        let mut desk = Desk::default();
        desk.app.expressions = Some(Arc::new(Scripts));
        desk.app.files = files(&cc.egui_ctx, folder.as_deref()).map_err(std::io::Error::other)?;
        let start = |s| EnginePicture::start(s, &cc.egui_ctx, desk.app.files.pool());
        let picture = cc.wgpu_render_state.clone().map(start).transpose()?;
        let mut shell = Shell::default();
        let work = folder.as_ref().map(|folder| {
            let (work, store) = WorkFile::open(folder);
            desk.app.store = store;
            work
        });
        let view = folder.map(|folder| {
            let (view, kept) = ViewFile::open(&folder);
            shell.take_up(&mut desk, kept);
            let films = &mut desk.app.export.choice.folder;
            *films = films.take().filter(|f| f.is_dir()).or_else(films_folder);
            view
        });
        let dialogs = FileDialogs::new(&cc.egui_ctx);
        let sound = Sound::new(Arc::default());
        let (fonts, title) = (installed_fonts(), String::new());
        Ok(Self { desk, shell, picture, work, dialogs, title, films: Films::default(), sound, fonts, view })
    }
}

/// All fonts of the machine. Reading them takes a moment, so it happens on the side.
fn installed_fonts() -> Receiver<Fonts> {
    let (send, fonts) = channel();
    std::thread::spawn(move || _ = send.send(Fonts::new().with_installed()));
    fonts
}

impl Window {
    fn keep_view(&mut self, at_once: bool) {
        let (shell, desk) = (&self.shell, &self.desk);
        if let Some(view) = &mut self.view {
            view.keep(|| shell.kept(desk), at_once);
        }
    }
}

/// The memory for decoded pictures: some seconds of 4K.
const PICTURE_BYTES: usize = 3 << 30;

fn files(ctx: &Context, folder: Option<&Path>) -> Result<AppFiles, app_media::MediaError> {
    let copies = folder.map(|f| f.join("light_copies"));
    let ctx = ctx.clone();
    AppFiles::start(copies.as_deref(), PICTURE_BYTES, Arc::new(move || ctx.request_repaint()))
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.look_after_files(ui.ctx(), frame);
        self.films.look(&mut self.desk.app, ui.ctx());
        if let Ok(fonts) = self.fonts.try_recv() {
            self.desk.app.fonts = Arc::new(fonts);
        }
        if self.sound.run(&mut self.desk.app) {
            ui.ctx().request_repaint();
        }
        let divide = self.shell.picture_divide();
        let picture = self.picture.as_mut().and_then(|p| p.picture(&self.desk.app, divide));
        self.shell.show(ui, &mut self.desk, picture);
        if let Some(picture) = &mut self.picture {
            picture.look(&mut self.desk.probe);
        }
        // What he did in this frame is asked for at once, not in the next one.
        if let Some(picture) = &mut self.picture {
            picture.picture(&self.desk.app, self.shell.picture_divide());
            picture.look_after_thumbnails(ui.ctx(), &mut self.desk);
        }
        if let Some(work) = &mut self.work {
            work.keep(&self.desk.app.store);
        }
        self.keep_view(false);
    }

    fn on_exit(&mut self) {
        if let Some(work) = &mut self.work {
            work.close(&self.desk.app.store);
        }
        self.keep_view(true);
    }
}
