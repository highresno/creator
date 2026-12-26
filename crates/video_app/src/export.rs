//! Makes the film: the same engine as the viewer, on the side, with the files themselves and never their light copies.

use crate::half_films::HalfFilms;
use app_audio::FileSounds;
use app_commands::file_names::file_name;
use app_commands::render::packing;
use app_commands::{App, ExportProgress, Notice};
use app_cutout::WithCutouts;
use app_export::{Export, ExportError, ExportPlan, ExportState, PictureAsk, PictureFault, PictureSource};
use app_media::{FilmColor, MediaPool, RgbaImage, Squeeze};
use app_render::{Delivery, Files, Gpu, MediaPictures, NoMedia, RenderError, Renderer, Shot, Sources};
use app_scenes::WithScenes;
use app_text::Fonts;
use app_ui_kit::Context;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// How often the window looks at how far it has come.
const LOOK: Duration = Duration::from_millis(200);
/// So many frames before a guess at the time is worth anything.
const ENOUGH: i64 = 5;
/// The guess stands on so many of the last ones. Those before may have been ready, or from an easier part of the film.
const LATELY: i64 = 10;

/// Makes the films of the export window and of Render, one at a time: two would only take the card from each other.
#[derive(Default)]
pub struct Films {
    running: Option<Running>,
    /// The export window's film, while one of Render is being made. It goes before the others that wait.
    waiting: Option<ExportPlan>,
    half: Arc<HalfFilms>,
}

struct Running {
    asked: Asked,
    /// Checking the plan looks at the disk, so that is not done here.
    starting: Receiver<Result<Export, ExportError>>,
    export: Option<Export>,
    pace: Pace,
}

/// When how many frames were done, the latest last.
#[derive(Default)]
struct Pace(VecDeque<(i64, Instant)>);

impl Pace {
    /// How many seconds are left, by how fast it has gone lately.
    fn left(&mut self, done: i64, all: i64, now: Instant) -> Option<f64> {
        if self.0.back().is_none_or(|(last, _)| *last != done) {
            self.0.push_back((done, now));
        }
        while self.0.get(1).is_some_and(|(second, _)| done - second >= LATELY) {
            self.0.pop_front();
        }
        let (from, since) = *self.0.front()?;
        let each = now.duration_since(since).as_secs_f64() / (done - from).max(1) as f64;
        (done >= ENOUGH && done > from).then_some(each * (all - done) as f64)
    }
}

/// Who asked for it, and is told how it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asked {
    Window,
    Render,
}

impl Asked {
    fn progress(self, app: &mut App) -> Option<&mut ExportProgress> {
        match self {
            Self::Window => Some(&mut app.export.progress),
            Self::Render => app.films.making().map(|f| &mut f.progress),
        }
    }

    fn tell(self, app: &mut App, now: ExportProgress) {
        if let Some(progress) = self.progress(app) {
            *progress = now;
        }
    }

    fn is_stopping(self, app: &mut App) -> bool {
        self.progress(app).is_some_and(|p| *p == ExportProgress::Stopping)
    }
}

/// The engine as the one who writes the film wants it.
struct EnginePictures {
    renderer: Renderer,
    fonts: Arc<Fonts>,
    media: Arc<dyn MediaPictures>,
    begun: VecDeque<Delivery>,
}

fn fault(why: RenderError) -> PictureFault {
    match why {
        RenderError::File { path, error } => PictureFault::File { path, error },
        other => PictureFault::Engine(other.to_string()),
    }
}

impl PictureSource for EnginePictures {
    fn begin(&mut self, ask: &PictureAsk<'_>) -> Result<(), PictureFault> {
        let shot = Shot { output: ask.output.cloned(), divide: ask.divide, ..Shot::new(ask.comp, ask.frame) };
        let (fonts, media) = (self.fonts.clone(), self.media.clone());
        let sources = Sources { fonts, expressions: ask.expressions.cloned(), media };
        let picture = self.renderer.deliver_later(ask.project, &shot, &sources, (ask.color, ask.alpha));
        self.begun.push_back(picture.map_err(fault)?);
        Ok(())
    }

    fn take(&mut self) -> Result<RgbaImage, PictureFault> {
        let first = self.begun.pop_front().ok_or(PictureFault::Engine(app_labels::text("error.broke").to_owned()))?;
        self.renderer.delivered(first).map_err(fault)
    }
}

impl Films {
    /// `folder` = of the app. What it left half done there when it stopped the last time is taken away.
    pub fn in_folder(folder: Option<PathBuf>) -> Self {
        let half = Arc::new(HalfFilms::open(folder));
        let sweep = Arc::clone(&half);
        std::thread::spawn(move || sweep.take_away());
        Self { half, ..Self::default() }
    }

    /// The film of the export window. It waits when another one is being made.
    pub fn start(&mut self, app: &mut App) {
        let (Some(comp), None) = (app.export.comp, &self.waiting) else { return };
        self.waiting = Some(ExportPlan {
            project: app.store.without_held(),
            expressions: app.expressions.clone(),
            comp,
            output: None,
            divide: app.export.chosen().divide(),
            range: None,
            sound: true,
            path: app.export.path.clone(),
            replace: app.export.replace,
            kind: app.export.chosen().kind(),
            alpha: app.export.chosen().keeps_alpha(),
            color: FilmColor::Rec709,
            squeeze: Squeeze::default(),
            deep: true,
        });
        app.export.progress = ExportProgress::Waiting;
    }

    /// Every frame: begins the next one, and says how far it has come. `gpu` = the card, `None` without one.
    pub fn look(&mut self, app: &mut App, ctx: &Context, gpu: impl FnOnce() -> Option<Gpu>) {
        if self.waiting.is_some() && Asked::Window.is_stopping(app) {
            self.waiting = None;
            app.export.progress = ExportProgress::None;
        }
        if self.running.is_none()
            && let Some((asked, plan)) = self.take_next(app)
        {
            match gpu() {
                Some(gpu) => self.running = Some(begin(app, gpu, asked, plan, &self.half)),
                None => asked.tell(app, ExportProgress::Failed("message.no_picture", String::new())),
            }
        }
        if self.running.is_some() {
            ctx.request_repaint_after(LOOK);
            self.go_on(app);
        }
    }

    /// A film is being made.
    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    fn take_next(&mut self, app: &mut App) -> Option<(Asked, ExportPlan)> {
        if let Some(plan) = self.waiting.take() {
            app.export.progress = ExportProgress::Working { done: 0, all: 0, left: None };
            return Some((Asked::Window, plan));
        }
        let place = app.films.next()?;
        app.films.begin(place);
        let film = app.films.get(place)?;
        let project = film.to_make();
        let made_of = packing(&project, &film.id).and_then(|(facts, packing)| Some((facts.lead.comp()?, packing)));
        let Some((comp, packing)) = made_of else {
            Asked::Render.tell(app, ExportProgress::Failed(ExportError::NoComp.code(), String::new()));
            return None;
        };
        let plan = ExportPlan {
            project,
            expressions: app.expressions.clone(),
            comp,
            output: Some(film.id.clone()),
            divide: 1,
            range: None,
            sound: packing.sound,
            path: film.path.clone(),
            replace: film.replace,
            kind: packing.kind,
            alpha: packing.alpha,
            color: packing.color,
            squeeze: packing.squeeze,
            deep: packing.deep,
        };
        Some((Asked::Render, plan))
    }

    fn go_on(&mut self, app: &mut App) {
        let Some(running) = &mut self.running else { return };
        let asked = running.asked;
        if running.export.is_none() {
            match running.starting.try_recv() {
                Ok(Ok(export)) => {
                    let told = export.holes().iter().map(|holes| {
                        let name = file_name(&PathBuf::from(&holes.path));
                        Notice::new("message.pictures_missing", format!("{name}: {}", holes.numbers))
                    });
                    app.notices.extend(told);
                    running.export = Some(export);
                }
                Ok(Err(why)) => return self.failed(app, asked, &why),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => return self.failed(app, asked, &ExportError::Stopped),
            }
        }
        let Some(export) = &running.export else { return };
        let is_stopping = asked.is_stopping(app);
        if is_stopping {
            export.cancel();
            // It may be waiting for a frame of a scene or a cutout.
            app.scenes.link().into_iter().for_each(|link| link.interrupt());
            app.cutouts.link().into_iter().for_each(|link| link.interrupt());
        }
        match export.state() {
            ExportState::Working { done, all } => {
                if !is_stopping {
                    let left = running.pace.left(done, all, Instant::now());
                    asked.tell(app, ExportProgress::Working { done, all, left });
                }
            }
            ExportState::Checking { done, all } => {
                if !is_stopping {
                    asked.tell(app, ExportProgress::Checking { done, all });
                }
            }
            ExportState::Done(path) => {
                self.running = None;
                self.half.is_over();
                log::info!("the film is at {}", path.display());
                app.notices.push(Notice::new("message.film_done", file_name(&path)));
                asked.tell(app, ExportProgress::Done(path));
            }
            ExportState::Failed(why) => self.failed(app, asked, &why),
        }
    }

    fn failed(&mut self, app: &mut App, asked: Asked, why: &ExportError) {
        self.running = None;
        self.half.is_over();
        if *why == ExportError::Canceled {
            return asked.tell(app, ExportProgress::None);
        }
        asked.tell(app, ExportProgress::Failed(why.code(), about(why)));
        log::error!("no film: {why}");
        app.notices.push(Notice::new(why.code(), about(why)));
    }
}

fn begin(app: &App, gpu: Gpu, asked: Asked, plan: ExportPlan, half: &Arc<HalfFilms>) -> Running {
    let half = Arc::clone(half);
    let (fonts, media) = (app.fonts.clone(), originals(app));
    // What went wrong before may be right now.
    app.cutouts.link().into_iter().for_each(|link| link.retry());
    let (answer, starting) = channel();
    std::thread::spawn(move || {
        let renderer = Renderer::new(gpu);
        let pictures = EnginePictures { renderer, fonts, media, begun: VecDeque::new() };
        half.begins(&plan.path);
        // Nobody listens any more: the app has closed.
        let _ = answer.send(Export::start(plan, Box::new(pictures), Arc::new(FileSounds::strict())));
    });
    Running { asked, starting, export: None, pace: Pace::default() }
}

/// The file it is about, when there is one.
fn about(why: &ExportError) -> String {
    let path = match why {
        ExportError::Exists(path) | ExportError::InUse(path) | ExportError::Sound { path, .. } => path,
        // Only the edge that Clean Matte asks for belongs to no file.
        ExportError::Picture { fault: PictureFault::File { path, .. }, .. } if path.is_empty() => {
            return app_labels::text("effect.clean_matte").to_owned();
        }
        ExportError::Picture { fault: PictureFault::File { path, .. }, .. } => path,
        ExportError::FilesMissing(paths) => {
            return paths.iter().map(|p| file_name(&PathBuf::from(p))).collect::<Vec<_>>().join(", ");
        }
        _ => return String::new(),
    };
    file_name(&PathBuf::from(path))
}

/// The files themselves, and finished scenes and cutouts, never light copies or drafts.
pub(crate) fn originals(app: &App) -> Arc<dyn MediaPictures> {
    let mut files = from_files(app.files.pool());
    if let Some(link) = app.scenes.link() {
        files = Arc::new(WithScenes::new(files, link.clone()));
    }
    if let Some(link) = app.cutouts.link() {
        files = Arc::new(WithCutouts::new(files, link.clone()));
    }
    files
}

fn from_files(pool: Option<&Arc<MediaPool>>) -> Arc<dyn MediaPictures> {
    match pool {
        Some(pool) => Arc::new(Files::to_export(pool.clone())),
        None => Arc::new(NoMedia),
    }
}

/// Where films go until he has chosen: his folder for videos. Windows does not mind how it is written.
pub fn films_folder() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)?;
    let videos = home.join("videos");
    Some(if videos.is_dir() { videos } else { home })
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::Registry;
    use app_media::LightCopies;
    use app_project::{Address, Value};
    use app_time::Frame;

    #[test]
    fn the_time_left_is_that_of_the_last_frames() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        // A hundred were made already and fly by, and then each takes six seconds.
        let mut left = None;
        for done in 0..=115 {
            let slow = (done - 100).max(0) as u64;
            left = pace.left(done, 125, start + Duration::from_millis(done as u64 + slow * 6000));
        }
        assert!((left.unwrap() - 60.0).abs() < 1.0, "{left:?}");
        assert_eq!(Pace::default().left(3, 125, start), None);
    }

    #[test]
    fn a_value_he_only_tried_is_not_in_the_film() {
        let (mut app, commands) = (App::default(), Registry::default());
        for command in ["layer.new_solid", "key.opacity", "file.export"] {
            commands.run(command, &mut app).unwrap();
        }
        app.go_to(Frame(10));
        let (at, place) = (Address::layer(app.session.active.unwrap(), "opacity"), app.place());
        app.store.edit("x", place, |e| e.change_value(&at, Frame(10), &Value::Number(20.0), false)).unwrap();
        assert_eq!(app.value_now(&at), Some(Value::Number(20.0)));
        let mut films = Films::default();
        films.start(&mut app);
        let plan = films.waiting.unwrap();
        assert_eq!(plan.project.value(&at, Frame(10)), Some(Value::Number(100.0)));
    }

    #[test]
    fn a_film_is_made_from_his_files_and_not_from_the_light_copies() {
        let path =
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files/h264_groups.mov"));
        let folder = tempfile::tempdir().unwrap();
        let copies = Arc::new(LightCopies::new(folder.path(), u64::MAX).unwrap());
        copies.want_always(path);
        let began = Instant::now();
        while copies.ready(path).is_none() {
            assert!(began.elapsed() < Duration::from_secs(60), "the copy never came");
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut store = app_project::Store::default();
        let facts = app_media::look_into(path).unwrap().facts;
        let add = |e: &mut app_project::Edit<'_>| Ok(e.add_media("a", &path.to_string_lossy(), facts));
        let media = store.edit("x", app_project::Place::default(), add).unwrap();
        let media = store.project().media().find(|m| m.id == media).unwrap().clone();
        let seen = |copies| {
            let pool = Arc::new(MediaPool::new(1 << 28, copies).unwrap());
            let picture = from_files(Some(&pool)).picture(&media, Frame(7)).unwrap().unwrap();
            app_media::to_rgba(&picture)
        };
        assert!(seen(Some(copies)) == seen(None));
    }
}
