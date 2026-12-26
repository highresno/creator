use crate::ai::{AI_FOLDER, AiLine};
use crate::choosing::wake;
use crate::export::{Films, films_folder};
use crate::film_queue::FilmQueue;
use crate::first_start::files_that_matter;
use crate::going::Going;
use crate::library_files::{LibraryFiles, MovedTo, usual_folder};
use crate::moving::Moving;
use crate::one_window::Leaving;
use crate::picture::EnginePicture;
use crate::sign::Sign;
use crate::sound::Sound;
use crate::view_file::ViewFile;
use crate::work_file::WorkFile;
use crate::{clock, own_build, quick_build};
use app_commands::browse::Browse;
use app_commands::render::Taken;
use app_commands::{AppFiles, Notice, WhyStay};
use app_cutout::{CutoutLink, CutoutSetup};
use app_denoise::CleanSetup;
use app_expr::Scripts;
use app_panels::Shell;
use app_scenes::{SceneLink, SceneSetup};
use app_survey::SurveyLink;
use app_text::Fonts;
use app_trace::TraceLink;
use app_ui_kit::{Context, Desk, Ui};
use app_update::{Step, Updates};
use eframe::egui::{RawInput, ViewportCommand};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Everything there is while the app runs.
pub struct Window {
    pub(crate) ctx: Context,
    pub desk: Desk,
    pub shell: Shell,
    pub(crate) picture: Option<EnginePicture>,
    pub(crate) work: Option<WorkFile>,
    pub(crate) library: Option<LibraryFiles>,
    pub(crate) title: String,
    pub(crate) films: Films,
    film_queue: FilmQueue,
    pub(crate) ai: Option<AiLine>,
    sound: Sound,
    sign: Sign,
    fonts: Receiver<Fonts>,
    view: Option<ViewFile>,
    began: Instant,
    is_up: bool,
    /// The panels have been drawn, with his last project in them.
    has_drawn: bool,
    is_closing: bool,
    /// Another project is on its way, or this one to another place.
    pub(crate) moving: Option<Moving>,
    /// Files that were let go together with a project. They are taken in when it is open.
    pub(crate) come_along: Vec<PathBuf>,
    /// The light copies stand still.
    copies_wait: bool,
    /// Roto brushes begin when what came along in his file is taken out of it.
    cutouts_wait: Option<CutoutSetup>,
    /// He has said that it may lose what it can not keep.
    pub(crate) may_close: bool,
    pub(crate) going: Option<Going>,
    pub leaving: Leaving,
}

impl Window {
    /// `folder` = where his work is kept. `None` keeps nothing, for tests.
    pub fn new(cc: &eframe::CreationContext<'_>, folder: Option<PathBuf>) -> std::io::Result<Self> {
        app_ui_kit::install(&cc.egui_ctx);
        let mut desk = Desk::default();
        desk.app.run_expressions(Arc::new(Scripts));
        desk.app.files = files(&cc.egui_ctx, folder.as_deref()).map_err(std::io::Error::other)?;
        desk.app.browse = Browse::new(wake(&cc.egui_ctx));
        let start = |s| EnginePicture::start(s, &cc.egui_ctx, desk.app.files.pool());
        let picture = cc.wgpu_render_state.clone().map(start).transpose()?;
        let ctx = cc.egui_ctx.clone();
        desk.app.updates = Updates::start(own_build(), move || ctx.request_repaint());
        let mut shell = Shell::default();
        let work = folder.as_ref().map(|folder| {
            let (mut work, store) = WorkFile::open(folder);
            work.only_copies = quick_build().is_some();
            desk.app.browse.put_aside = work.place_for_unsaved();
            desk.app.store = store;
            work
        });
        let ai = folder.as_ref().map(|folder| folder.join(AI_FOLDER));
        let films = Films::in_folder(folder.clone());
        let (film_queue, left, told) = FilmQueue::open(folder.as_deref());
        desk.app.films.go_on_with(left);
        desk.app.notices.extend(told);
        desk.app.taken = Taken::new(wake(&cc.egui_ctx));
        let scenes = folder.as_ref().map(|folder| scenes_in(folder.join(SCENES_FOLDER)));
        let cutouts = folder.as_ref().map(|folder| cutouts_in(folder.join(CUTOUTS_FOLDER)));
        let clean = folder.as_ref().map(|folder| folder.join(CLEAN_FOLDER));
        let surveys = folder.as_ref().map(|folder| folder.join(SURVEYS_FOLDER));
        let app_folder = folder.clone();
        let view = folder.map(|folder| {
            let (view, kept) = ViewFile::open(&folder);
            shell.take_up(&mut desk, kept);
            if view.was_damaged {
                desk.app.notices.push(Notice::new("message.settings_damaged", ""));
            }
            let films = &mut desk.app.export.choice.folder;
            *films = films.take().filter(|f| f.is_dir()).or_else(films_folder);
            view
        });
        // Where it is stands among what was just taken up.
        let library = app_folder.map(|app_folder| {
            let folder = desk.app.preferences.library.clone().unwrap_or_else(|| usual_folder(&app_folder));
            let (files, library, unread) = LibraryFiles::open(&app_folder, &folder);
            (desk.app.library, desk.app.library_folder) = (library, Some(folder));
            desk.app.notices.extend(unread.map(|names| Notice::new("message.library_unread", names)));
            files
        });
        let sound = Sound::new(desk.waves.files.clone());
        let (began, is_up, is_closing) = (Instant::now(), false, false);
        let (fonts, title) = (installed_fonts(desk.app.shelf.font_files.clone()), String::new());
        let mut window = Self {
            ctx: cc.egui_ctx.clone(),
            desk,
            shell,
            picture,
            work,
            library,
            title,
            films,
            film_queue,
            come_along: Vec::new(),
            ai: None,
            sound,
            sign: Sign::default(),
            fonts,
            view,
            began,
            is_up,
            has_drawn: false,
            is_closing,
            moving: None,
            copies_wait: false,
            cutouts_wait: None,
            may_close: false,
            going: None,
            leaving: Leaving::default(),
        };
        if let Some(setup) = scenes {
            window.link_scenes(&cc.egui_ctx, setup);
        }
        if let Some(folder) = surveys {
            window.link_surveys(folder);
        }
        window.cutouts_wait = cutouts;
        window.look_after_cutouts();
        window.link_traces();
        if let Some(folder) = clean {
            window.link_clean(CleanSetup { folder, most_bytes: CLEAN_BYTES });
        }
        if let Some(folder) = ai {
            window.ai = Some(AiLine::new(folder));
        }
        Ok(window)
    }

    /// Something from before the window was there. A label in `app_labels`.
    pub fn say(&mut self, label: &'static str) {
        self.desk.say(label);
    }

    /// An AI reaches the app through this folder. For tests, which keep nothing.
    pub fn let_ai_in(&mut self, folder: PathBuf) {
        self.desk.app.preferences.ai_may_work = true;
        self.ai = Some(AiLine::new(folder));
    }
}

/// Beside his work, and never copied from one version of the app to another: all of it can be made again.
pub const SCENES_FOLDER: &str = "scenes";
/// The memory for pictures of 3D scenes: about 30 whole ones of 4K.
const SCENE_BYTES: usize = 2 << 30;

/// The same for what is cut out of films, and for the models that do it.
pub const CUTOUTS_FOLDER: &str = "cutouts";
/// What can be made again may take so much of the disk.
const CUTOUT_BYTES: u64 = 100 << 30;

/// The same for films with their noise taken out. In HD this is about an hour.
pub const CLEAN_FOLDER: &str = "clean_copies";
const CLEAN_BYTES: u64 = 100 << 30;

/// The same for the points that were followed through films to find out how they were filmed.
pub const SURVEYS_FOLDER: &str = "camera_tracks";

fn cutouts_in(folder: PathBuf) -> CutoutSetup {
    let program = std::env::current_exe().inspect_err(|e| log::error!("no roto brush: {e}")).ok();
    CutoutSetup::new(folder, CUTOUT_BYTES, program)
}

fn scenes_in(folder: PathBuf) -> SceneSetup {
    SceneSetup { folder, signs: app_scenes::signs_folder(), program: None, most_bytes: SCENE_BYTES }
}

impl Window {
    /// The way to the 3D program. Without it scenes show nothing, and all else is as it was.
    pub fn link_scenes(&mut self, ctx: &Context, setup: SceneSetup) {
        let link = match SceneLink::start(setup) {
            Ok(link) => Arc::new(link),
            Err(why) => return log::error!("no 3D scenes: {why}"),
        };
        if let Some(picture) = &mut self.picture {
            picture.link_scenes(&link);
        }
        let ctx = ctx.clone();
        self.desk.app.scenes.start(link, Arc::new(move || ctx.request_repaint()));
    }

    /// The way to the helper that cuts out of films. Without it such a part of a mask covers nothing.
    pub fn link_cutouts(&mut self, setup: CutoutSetup) {
        let link = match CutoutLink::start(setup) {
            Ok(link) => Arc::new(link),
            Err(why) => return log::error!("no cutouts: {why}"),
        };
        if let Some(picture) = &mut self.picture {
            picture.link_cutouts(&link);
        }
        self.desk.app.cutouts.start(link);
    }

    /// The way to the tracker. Without it a track stays as he drew it.
    fn link_traces(&mut self) {
        let ctx = self.ctx.clone();
        match TraceLink::start(move || ctx.request_repaint()) {
            Ok(link) => self.desk.app.traces.start(Arc::new(link)),
            Err(why) => log::error!("no tracks: {why}"),
        }
    }

    /// Not before what came along in his file is there: else it would be made again.
    fn look_after_cutouts(&mut self) {
        if self.work.as_ref().is_none_or(WorkFile::is_taken_in)
            && let Some(setup) = self.cutouts_wait.take()
        {
            self.link_cutouts(setup);
        }
    }

    /// The way to what finds out how a film was filmed. `folder` keeps the points it has followed.
    pub fn link_surveys(&mut self, folder: PathBuf) {
        let ctx = self.ctx.clone();
        self.desk.app.surveys.start(Arc::new(SurveyLink::new(folder, move || ctx.request_repaint())));
    }

    /// The way to clean copies of films. Without it noise is taken out when it is seen.
    pub fn link_clean(&mut self, setup: CleanSetup) {
        if let (Some(picture), Some(pool)) = (&mut self.picture, self.desk.app.files.pool()) {
            picture.link_clean(setup, pool);
        }
    }
}

/// All fonts of the machine, and those in the files he has opened. Reading them takes a moment, so it happens on the side.
fn installed_fonts(files: Vec<PathBuf>) -> Receiver<Fonts> {
    let (send, fonts) = channel();
    std::thread::spawn(move || {
        let mut fonts = Fonts::new().with_installed();
        for file in files {
            match std::fs::read(&file) {
                Ok(bytes) => drop(fonts.add_file(bytes)),
                Err(why) => log::warn!("{} could not be read: {why}", file.display()),
            }
        }
        // Nobody listens any more: the app has closed.
        _ = send.send(fonts);
    });
    fonts
}

impl Window {
    /// Now and then, also while the window is hidden.
    fn keep_work(&mut self, ctx: &Context) {
        self.film_queue.keep(&self.desk.app.films);
        if let Some(work) = &mut self.work {
            work.made = self.desk.app.cutouts.link().map_or(0, |link| link.count());
            if let Some(wait) = work.keep(&self.desk.app.store) {
                ctx.request_repaint_after(wait);
            }
            self.desk.app.warning = work.is_failing.then_some("message.work_not_saved");
            work.news.drain(..).for_each(|label| self.desk.say(label));
        }
        if let Some(library) = &mut self.library
            && !library.keep(&self.desk.app.library)
        {
            self.desk.say("message.library_not_saved");
        }
        match self.library.as_mut().and_then(|l| l.has_moved(&mut self.desk.app.library)) {
            Some(MovedTo::Folder(folder, unread)) => {
                self.desk.app.preferences.library = Some(folder.clone());
                self.desk.app.notices.push(Notice::done("message.library_moved", folder.display().to_string()));
                self.desk.app.notices.extend(unread.map(|names| Notice::new("message.library_unread", names)));
                self.desk.app.library_folder = Some(folder);
            }
            Some(MovedTo::Failed) => self.desk.say("message.library_not_moved"),
            None => {}
        }
    }

    /// He closes the app. It stays open when that would lose something, and asks.
    fn look_after_closing(&mut self, ctx: &Context) {
        if self.is_closing || self.may_close || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        self.wait_for_move();
        // It is saved with the new places in it, when they are there.
        if self.desk.app.browse.is_moving_files() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.desk.app.stays = Some(WhyStay::MovingFiles);
            return;
        }
        let saved = self.work.as_mut().map_or(Ok(()), |w| w.save(&self.desk.app.store));
        let why = match saved {
            Err(why) => {
                log::error!("the app stays open, the work could not be saved: {why}");
                Some(WhyStay::NotSaved)
            }
            Ok(()) => self.desk.app.is_making_films().then_some(WhyStay::MakingFilm),
        };
        if why.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.desk.app.stays = why;
        }
    }

    /// Files he has opened with the app from outside, once nothing else is going on.
    fn look_after_asked(&mut self) {
        let browse = &self.desk.app.browse;
        let is_free = browse.open.is_none() && !browse.is_moving_files() && self.going.is_none();
        if is_free && !self.is_moving() && !self.desk.app.store.is_dragging() {
            let files = self.leaving.take_files();
            self.dropped(files);
        }
    }

    /// Something that must not be cut short.
    fn is_in_the_middle(&self, ctx: &Context) -> bool {
        let app = &self.desk.app;
        let ai_works = app.ai_works_on.is_some();
        ai_works
            || app.is_making_films()
            || app.store.is_dragging()
            || app.browse.open.is_some()
            || self.going.is_some()
            || app.browse.is_moving_files()
            || self.is_moving()
            || ctx.egui_wants_keyboard_input()
    }

    /// Says when this version has shown that it works, and makes room for the next one when it is ready.
    fn look_after_updates(&mut self, ctx: &Context) {
        if !self.is_up {
            let is_shown = self.has_drawn && !self.is_picture_coming();
            self.is_up = has_proved_itself(self.began.elapsed(), is_shown);
            if self.is_up {
                app_update::is_up();
            } else {
                ctx.request_repaint_after(LOOK_AGAIN);
            }
        }
        if self.is_closing || self.desk.app.updates.look().step != Step::Restarting {
            return;
        }
        if self.is_in_the_middle(ctx) {
            ctx.request_repaint_after(LOOK_AGAIN);
            return;
        }
        // The work is only let go of when the app has really closed: the change may still fail.
        let saved = self.work.as_mut().map_or(Ok(()), |w| w.save(&self.desk.app.store));
        self.keep_view(true);
        if let Err(why) = saved {
            log::error!("no update, the work could not be saved: {why}");
            self.desk.app.updates.stay();
            return;
        }
        self.is_closing = self.desk.app.updates.hand_over(&self.his_work());
        if self.is_closing {
            self.leaving.now();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// The files, and folders with files, that a new version may write to in another way than this one.
    fn his_work(&self) -> Vec<PathBuf> {
        let Some(work) = &self.work else { return Vec::new() };
        let folder = work.own_folder();
        let inside = ["autosave", "library"].map(|name| folder.join(name));
        let inside = inside.into_iter().chain(self.library.as_ref().map(|l| l.folder().to_path_buf()));
        work.file().map(Path::to_path_buf).into_iter().chain(files_that_matter(folder)).chain(inside).collect()
    }

    /// Light copies wait while he plays or a film is made: those need the machine for themselves.
    fn pause_copies(&mut self) {
        let app = &self.desk.app;
        let paused = app.session.playing || app.is_making_films();
        if paused != self.copies_wait
            && let Some(copies) = app.files.copies()
        {
            copies.pause(paused);
            self.copies_wait = paused;
        }
    }

    fn keep_view(&mut self, at_once: bool) {
        let (shell, desk) = (&self.shell, &self.desk);
        if let Some(view) = &mut self.view {
            view.keep(|| shell.kept(desk), at_once);
        }
    }
}

/// A new version stays when it has lived for so long and has drawn his last project.
const WORKS_AFTER: Duration = Duration::from_secs(4);
/// A picture that takes longer than this is slow, and the window may be hidden. Well before `app_update` gives up on it.
const WORKS_ANYWAY: Duration = Duration::from_secs(25);

/// `is_shown` = the picture of his project is on the screen.
fn has_proved_itself(alive: Duration, is_shown: bool) -> bool {
    alive >= WORKS_ANYWAY || (is_shown && alive >= WORKS_AFTER)
}

/// While something waits to be done and nobody touches the app.
const LOOK_AGAIN: Duration = Duration::from_secs(1);
/// What came along in his file is being taken out of it.
const TAKEN_IN_SOON: Duration = Duration::from_millis(50);

/// The memory for decoded pictures: some seconds of 4K.
const PICTURE_BYTES: usize = 3 << 30;

fn files(ctx: &Context, folder: Option<&Path>) -> Result<AppFiles, app_media::MediaError> {
    let copies = folder.map(|f| f.join("light_copies"));
    let ctx = ctx.clone();
    AppFiles::start(copies.as_deref(), PICTURE_BYTES, Arc::new(move || ctx.request_repaint()))
}

impl Window {
    /// The engine still works on what he did.
    pub fn is_picture_coming(&self) -> bool {
        self.picture.as_ref().is_some_and(EnginePicture::is_coming)
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.look_after_files(ui.ctx());
        if let Ok(fonts) = self.fonts.try_recv() {
            self.desk.app.use_fonts(Arc::new(fonts));
        }
        if let Some(next) = self.sound.run(&mut self.desk.app) {
            ui.ctx().request_repaint_after(next);
        }
        if let Some(soon) = self.desk.app.traces.wakes_in() {
            ui.ctx().request_repaint_after(soon);
        }
        self.pause_copies();
        let wanted = self.shell.wanted_picture(&self.desk.app);
        let pictures = self.picture.as_mut().map(|p| p.picture(&mut self.desk, wanted)).unwrap_or_default();
        self.desk.thumbs.begin();
        self.desk.grading.begin();
        self.shell.show(ui, &mut self.desk, pictures);
        if let Some(picture) = &mut self.picture {
            picture.look(&mut self.desk.probe);
        }
        // What he did in this frame is asked for at once, not in the next one.
        if let Some(picture) = &mut self.picture {
            let wanted = self.shell.wanted_picture(&self.desk.app);
            picture.picture(&mut self.desk, wanted);
            picture.look_after_thumbnails(ui.ctx(), &mut self.desk);
        }
        self.sign.show(self.desk.app.mode(), frame.winit_window().map(|w| &**w));
        self.keep_view(false);
        self.has_drawn = true;
    }

    /// Also when the window is hidden, unlike `ui`.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(ai) = &mut self.ai
            && self.moving.is_none()
        {
            let picture = &self.picture;
            ai.look(&mut self.desk.app, ctx, &|| picture.as_ref().map(EnginePicture::gpu));
        }
        self.desk.app.clock = clock::now();
        self.look_after_cutouts();
        if self.cutouts_wait.is_some() {
            ctx.request_repaint_after(TAKEN_IN_SOON);
        } else {
            // A film made now would be without them.
            let picture = &self.picture;
            self.films.look(&mut self.desk.app, ctx, || picture.as_ref().map(EnginePicture::gpu));
        }
        if let Some(picture) = &mut self.picture {
            picture.look_ahead(&self.desk.app, self.films.is_busy());
        }
        self.keep_work(ctx);
        self.look_after_updates(ctx);
        self.look_after_asked();
        self.look_after_closing(ctx);
    }

    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        self.hold_back(input);
    }

    fn on_exit(&mut self) {
        self.leaving.now();
        self.desk.app.updates.close();
        // Whoever still waits for the 3D program lets go of it, so that it ends with the app.
        self.desk.app.scenes.link().into_iter().for_each(|link| link.interrupt());
        self.desk.app.cutouts.link().into_iter().for_each(|link| link.interrupt());
        self.wait_for_move();
        self.finish_moving_files();
        self.film_queue.close(&self.desk.app.films);
        if let Some(work) = &mut self.work {
            work.close(&self.desk.app.store);
        }
        if let Some(library) = &mut self.library {
            library.close(&self.desk.app.library);
        }
        self.keep_view(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_version_stays_first_when_his_project_is_drawn() {
        let after = |seconds, is_shown| has_proved_itself(Duration::from_secs(seconds), is_shown);
        assert!(!after(1, true) && after(5, true));
        assert!(!after(20, false), "it may still break while it draws");
        assert!(after(30, false), "only slow");
    }
}
