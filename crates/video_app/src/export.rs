//! Makes the film: the same engine as the viewer, on the side, with the files themselves and never their light copies.

use app_audio::FileSounds;
use app_commands::{App, ExportProgress, Notice};
use app_export::{Export, ExportError, ExportPlan, ExportState, PictureAsk, PictureFault, PictureSource};
use app_media::{FilmColor, MediaPool, RgbaImage};
use app_render::{Files, Gpu, MediaPictures, NoMedia, RenderError, Renderer, Shot, Sources};
use app_scenes::{SceneLink, WithScenes};
use app_text::Fonts;
use app_ui_kit::Context;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// How often the window looks at how far it has come.
const LOOK: Duration = Duration::from_millis(200);
/// So many frames before a guess at the time is worth anything.
const ENOUGH: i64 = 5;

/// The one film being made, if any.
#[derive(Default)]
pub struct Films {
    running: Option<Running>,
}

struct Running {
    /// Checking the plan looks at the disk, so that is not done here.
    starting: Receiver<Result<Export, ExportError>>,
    export: Option<Export>,
    began: Instant,
}

/// The engine as the one who writes the film wants it.
struct EnginePictures {
    renderer: Renderer,
    fonts: Arc<Fonts>,
    media: Arc<dyn MediaPictures>,
}

impl PictureSource for EnginePictures {
    fn picture(&mut self, ask: &PictureAsk<'_>) -> Result<RgbaImage, PictureFault> {
        let shot = Shot::new(ask.comp, ask.frame.0 as f64);
        let (fonts, media) = (self.fonts.clone(), self.media.clone());
        let sources = Sources { fonts, expressions: ask.expressions.cloned(), media };
        self.renderer.deliver(ask.project, &shot, &sources, (ask.color, ask.alpha)).map_err(|why| match why {
            RenderError::File { path, error } => PictureFault::File { path, error },
            other => PictureFault::Engine(other.to_string()),
        })
    }
}

impl Films {
    pub fn start(&mut self, app: &mut App, gpu: Option<Gpu>) {
        let (Some(comp), Some(gpu), None) = (app.export.comp, gpu, &self.running) else { return };
        let plan = ExportPlan {
            project: Arc::clone(app.store.project()),
            expressions: app.expressions.clone(),
            comp,
            range: None,
            path: app.export.path.clone(),
            replace: app.export.replace,
            kind: app.export.choice.kind(),
            alpha: app.export.choice.keeps_alpha(),
            color: FilmColor::Rec709,
        };
        let (fonts, pool, link) = (app.fonts.clone(), app.files.pool().cloned(), app.scenes.link().cloned());
        let (answer, starting) = channel();
        std::thread::spawn(move || {
            let pictures = EnginePictures { renderer: Renderer::new(gpu), fonts, media: originals(pool, link) };
            // Nobody listens any more: the app has closed.
            let _ = answer.send(Export::start(plan, Box::new(pictures), Arc::new(FileSounds::strict())));
        });
        self.running = Some(Running { starting, export: None, began: Instant::now() });
        app.export.progress = ExportProgress::Working { done: 0, all: 0, left: None };
    }

    /// Every frame: how far it has come, for the window to show.
    pub fn look(&mut self, app: &mut App, ctx: &Context) {
        let Some(running) = &mut self.running else { return };
        ctx.request_repaint_after(LOOK);
        if running.export.is_none() {
            match running.starting.try_recv() {
                Ok(Ok(export)) => (running.export, running.began) = (Some(export), Instant::now()),
                Ok(Err(why)) => return self.failed(app, &why),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => return self.failed(app, &ExportError::Stopped),
            }
        }
        let Some(export) = &running.export else { return };
        if app.export.progress == ExportProgress::Stopping {
            export.cancel();
            // It may be waiting for a frame of a scene.
            app.scenes.link().into_iter().for_each(|link| link.interrupt());
        }
        match export.state() {
            ExportState::Working { done, all } => {
                if app.export.progress != ExportProgress::Stopping {
                    let each = running.began.elapsed().as_secs_f64() / done.max(1) as f64;
                    let left = (done >= ENOUGH).then_some(each * (all - done) as f64);
                    app.export.progress = ExportProgress::Working { done, all, left };
                }
            }
            ExportState::Done(path) => {
                self.running = None;
                log::info!("the film is at {}", path.display());
                app.notices.push(Notice { label: "message.film_done", about: file_name(&path) });
                app.export.progress = ExportProgress::Done(path);
            }
            ExportState::Failed(why) => self.failed(app, &why),
        }
    }

    fn failed(&mut self, app: &mut App, why: &ExportError) {
        self.running = None;
        app.export.progress = ExportProgress::None;
        if *why != ExportError::Canceled {
            log::error!("no film: {why}");
            app.notices.push(Notice { label: why.code(), about: about(why) });
        }
    }
}

/// The file it is about, when there is one.
fn about(why: &ExportError) -> String {
    let path = match why {
        ExportError::Exists(path) | ExportError::InUse(path) | ExportError::Sound { path, .. } => path,
        ExportError::Picture { fault: PictureFault::File { path, .. }, .. } => path,
        ExportError::FilesMissing(paths) => {
            return paths.iter().map(|p| file_name(&PathBuf::from(p))).collect::<Vec<_>>().join(", ");
        }
        _ => return String::new(),
    };
    file_name(&PathBuf::from(path))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn originals(pool: Option<Arc<MediaPool>>, link: Option<Arc<SceneLink>>) -> Arc<dyn MediaPictures> {
    let files: Arc<dyn MediaPictures> = match pool {
        Some(pool) => Arc::new(Files::to_export(pool)),
        None => Arc::new(NoMedia),
    };
    match link {
        Some(link) => Arc::new(WithScenes::new(files, link)),
        None => files,
    }
}

/// Where films go until he has chosen: his folder for videos. Windows does not mind how it is written.
pub fn films_folder() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)?;
    let videos = home.join("videos");
    Some(if videos.is_dir() { videos } else { home })
}
