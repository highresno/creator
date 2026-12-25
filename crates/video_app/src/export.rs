//! Makes the film: the same engine as the viewer, on the side, with the files themselves and never their light copies.

use app_audio::FileSounds;
use app_commands::file_names::file_name;
use app_commands::{App, ExportProgress, Notice};
use app_export::{Export, ExportError, ExportPlan, ExportState, PictureAsk, PictureFault, PictureSource};
use app_media::{FilmColor, MediaPool, RgbaImage};
use app_render::{Delivery, Files, Gpu, MediaPictures, NoMedia, RenderError, Renderer, Shot, Sources};
use app_scenes::{SceneLink, WithScenes};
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

/// Makes the films of the export window and of Render, one at a time: two would only take the card from each other.
#[derive(Default)]
pub struct Films {
    running: Option<Running>,
    /// The export window's film, while one of Render is being made. It goes before the others that wait.
    waiting: Option<ExportPlan>,
}

struct Running {
    asked: Asked,
    /// Checking the plan looks at the disk, so that is not done here.
    starting: Receiver<Result<Export, ExportError>>,
    export: Option<Export>,
    began: Instant,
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
        let shot = Shot { output: ask.output, ..Shot::new(ask.comp, ask.frame) };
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
    /// The film of the export window. It waits when another one is being made.
    pub fn start(&mut self, app: &mut App) {
        let (Some(comp), None) = (app.export.comp, &self.waiting) else { return };
        self.waiting = Some(ExportPlan {
            project: app.store.without_held(),
            expressions: app.expressions.clone(),
            comp,
            output: None,
            range: None,
            sound: true,
            path: app.export.path.clone(),
            replace: app.export.replace,
            kind: app.export.chosen().kind(),
            alpha: app.export.chosen().keeps_alpha(),
            color: FilmColor::Rec709,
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
                Some(gpu) => self.running = Some(begin(app, gpu, asked, plan)),
                None => asked.tell(app, ExportProgress::Failed("message.no_picture")),
            }
        }
        if self.running.is_some() {
            ctx.request_repaint_after(LOOK);
            self.go_on(app);
        }
    }

    fn take_next(&mut self, app: &mut App) -> Option<(Asked, ExportPlan)> {
        if let Some(plan) = self.waiting.take() {
            app.export.progress = ExportProgress::Working { done: 0, all: 0, left: None };
            return Some((Asked::Window, plan));
        }
        let place = app.films.next()?;
        app.films.begin(place);
        let film = app.films.get(place)?;
        let Some(packing) = film.packing() else {
            Asked::Render.tell(app, ExportProgress::Failed(ExportError::NoComp.code()));
            return None;
        };
        let plan = ExportPlan {
            project: Arc::clone(&film.project),
            expressions: app.expressions.clone(),
            comp: packing.comp,
            output: Some(film.output),
            range: None,
            sound: packing.sound,
            path: film.path.clone(),
            replace: film.replace,
            kind: packing.kind,
            alpha: packing.alpha,
            color: packing.color,
        };
        Some((Asked::Render, plan))
    }

    fn go_on(&mut self, app: &mut App) {
        let Some(running) = &mut self.running else { return };
        let asked = running.asked;
        if running.export.is_none() {
            match running.starting.try_recv() {
                Ok(Ok(export)) => (running.export, running.began) = (Some(export), Instant::now()),
                Ok(Err(why)) => return self.failed(app, asked, &why),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => return self.failed(app, asked, &ExportError::Stopped),
            }
        }
        let Some(export) = &running.export else { return };
        let is_stopping = asked.is_stopping(app);
        if is_stopping {
            export.cancel();
            // It may be waiting for a frame of a scene.
            app.scenes.link().into_iter().for_each(|link| link.interrupt());
        }
        match export.state() {
            ExportState::Working { done, all } => {
                if !is_stopping {
                    let each = running.began.elapsed().as_secs_f64() / done.max(1) as f64;
                    let left = (done >= ENOUGH).then_some(each * (all - done) as f64);
                    asked.tell(app, ExportProgress::Working { done, all, left });
                }
            }
            ExportState::Done(path) => {
                self.running = None;
                log::info!("the film is at {}", path.display());
                app.notices.push(Notice::new("message.film_done", file_name(&path)));
                asked.tell(app, ExportProgress::Done(path));
            }
            ExportState::Failed(why) => self.failed(app, asked, &why),
        }
    }

    fn failed(&mut self, app: &mut App, asked: Asked, why: &ExportError) {
        self.running = None;
        if *why == ExportError::Canceled {
            return asked.tell(app, ExportProgress::None);
        }
        asked.tell(app, ExportProgress::Failed(why.code()));
        log::error!("no film: {why}");
        app.notices.push(Notice::new(why.code(), about(why)));
    }
}

fn begin(app: &App, gpu: Gpu, asked: Asked, plan: ExportPlan) -> Running {
    let (fonts, pool, link) = (app.fonts.clone(), app.files.pool().cloned(), app.scenes.link().cloned());
    let (answer, starting) = channel();
    std::thread::spawn(move || {
        let (renderer, media) = (Renderer::new(gpu), originals(pool, link));
        let pictures = EnginePictures { renderer, fonts, media, begun: VecDeque::new() };
        // Nobody listens any more: the app has closed.
        let _ = answer.send(Export::start(plan, Box::new(pictures), Arc::new(FileSounds::strict())));
    });
    Running { asked, starting, export: None, began: Instant::now() }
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

/// The files themselves and finished scenes, never light copies or drafts.
pub(crate) fn originals(pool: Option<Arc<MediaPool>>, link: Option<Arc<SceneLink>>) -> Arc<dyn MediaPictures> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::Registry;
    use app_project::{Address, Value};
    use app_time::Frame;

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
}
