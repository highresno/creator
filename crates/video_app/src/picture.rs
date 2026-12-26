//! Between the engine and the window: asks for the picture that is needed now, and puts the finished one on screen.

use crate::export::originals;
use crate::thumbnails::Thumbnails;
use app_commands::App;
use app_cutout::{CutoutLink, MatteMaker, WithCutouts};
use app_denoise::{CleanLink, CleanSetup, WithClean};
use app_media::MediaPool;
use app_panels::{ShownPicture, ShownPictures, WantedPicture};
use app_project::graph::Spot;
use app_project::{CompId, Project};
use app_render::{
    Engine, Files, Finished, FreeLook, Gpu, Job, Look, MediaPictures, NoMedia, Reading, SeenNode, Shot, Sources,
    Tapped, Texture, Watched, WatchedNode,
};
use app_scenes::{SceneLink, WithScenes};
use app_text::Fonts;
use app_time::Frame;
use app_ui_kit::picker::{Probe, SEEN};
use app_ui_kit::tokens;
use app_ui_kit::{After, Asked as AskedOf, Before, Context, Desk, NodePicture, TextureId};
use egui_wgpu::{RenderState, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The strongest card in the machine, with everything it can do. (A laptop has a weak one as well.)
pub fn graphics_setup() -> WgpuConfiguration {
    let mut create = WgpuSetupCreateNew::without_display_handle();
    create.power_preference = wgpu::PowerPreference::HighPerformance;
    create.instance_descriptor.backends = wgpu::Backends::VULKAN | wgpu::Backends::DX12;
    create.device_descriptor = Arc::new(Gpu::wanted);
    WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(create), ..Default::default() }
}

/// So long what is missing in the picture may take before it is said.
const LATE: Duration = Duration::from_millis(300);

/// He stands still when he has been at the same frame of the same project for so long. The film itself is then read, which
/// would only be in the way while he looks for a place.
const STILL: Duration = Duration::from_millis(150);
/// Nothing is made in the background before he has stood still for so long.
const RESTS: Duration = Duration::from_millis(700);

pub struct EnginePicture {
    engine: Engine,
    state: RenderState,
    ctx: Context,
    media: Arc<dyn MediaPictures>,
    /// How many pictures of files have come.
    arrived: Arc<AtomicU64>,
    main: Place,
    /// The film in the corner, while he looks at space from outside.
    film: Place,
    /// He is so near that each pixel has its edges.
    has_edges: bool,
    reading: Option<Reading>,
    thumbnails: Thumbnails,
    /// Makes clean copies of films. `None` = they are cleaned when they are seen.
    clean: Option<Arc<CleanLink>>,
    /// Finds edges with a model before they are seen.
    mattes: Option<MatteMaker>,
    /// What those were made after last.
    told: Option<Told>,
    /// Where he is, and since when.
    at: Option<(Arc<Project>, CompId, Frame, Instant)>,
    /// Since when something in the picture on screen is missing or older than it should be.
    late_since: Option<Instant>,
    /// The card could not make a picture, and he has not been told yet.
    has_failed: bool,
}

/// One picture on screen.
#[derive(Default)]
struct Place {
    asked: Option<Asked>,
    shown: Option<ShownPicture>,
    /// The same picture, to read colours from. While it is held here nothing else is drawn in its place.
    newest: Option<Arc<Texture>>,
}

/// What those who make things beforehand were told last.
struct Told {
    project: Arc<Project>,
    at: Option<(CompId, Frame)>,
    hold: bool,
    round: u64,
}

/// What the newest picture was asked with. When it is no longer the same, another one is needed.
struct Asked {
    project: Arc<Project>,
    /// Of the files.
    round: u64,
    shot: Shot,
    fonts: Arc<Fonts>,
    /// How many pictures of files had come by then.
    arrived: u64,
    /// Some of them were missing in it.
    is_waiting: bool,
}

impl EnginePicture {
    pub fn start(state: RenderState, ctx: &Context, pool: Option<&Arc<MediaPool>>) -> std::io::Result<Self> {
        let gpu = gpu(&state);
        log::info!("graphics card: {}", gpu.name);
        // A fault on the card is written down, and the next picture tried: it never takes the app with it.
        state.device.on_uncaptured_error(Arc::new(|e| log::error!("graphics card: {e}")));
        let ready = ctx.clone();
        let engine = Engine::start(gpu, move || ready.request_repaint())?;
        let arrived = Arc::new(AtomicU64::default());
        let media: Arc<dyn MediaPictures> = match pool {
            Some(pool) => {
                let (count, wake) = (arrived.clone(), ctx.clone());
                pool.on_arrival(move || {
                    count.fetch_add(1, Ordering::Relaxed);
                    wake.request_repaint();
                });
                Arc::new(Files::to_watch(pool.clone()))
            }
            None => Arc::new(NoMedia),
        };
        let thumbnails = Thumbnails::default();
        Ok(Self {
            engine,
            state,
            ctx: ctx.clone(),
            media,
            arrived,
            main: Place::default(),
            film: Place::default(),
            has_edges: false,
            reading: None,
            thumbnails,
            clean: None,
            mattes: None,
            told: None,
            at: None,
            late_since: None,
            has_failed: false,
        })
    }

    /// From now on also scenes have pictures. The link says itself when one has come.
    pub fn link_scenes(&mut self, link: &Arc<SceneLink>) {
        let (count, wake) = (self.arrived.clone(), self.ctx.clone());
        link.on_arrival(move || {
            count.fetch_add(1, Ordering::Relaxed);
            wake.request_repaint();
        });
        self.media = Arc::new(WithScenes::new(self.media.clone(), link.clone()));
    }

    /// From now on also what is cut out of films is there. The link says itself when a frame of it has come.
    pub fn link_cutouts(&mut self, link: &Arc<CutoutLink>) {
        let (count, wake) = (self.arrived.clone(), self.ctx.clone());
        link.on_arrival(move || {
            count.fetch_add(1, Ordering::Relaxed);
            wake.request_repaint();
        });
        self.media = Arc::new(WithCutouts::new(self.media.clone(), link.clone()));
        match MatteMaker::start(link.clone(), self.gpu()) {
            Ok(maker) => self.mattes = Some(maker),
            Err(why) => log::error!("no edges are made beforehand: {why}"),
        }
    }

    /// From now on films that are cleaned have copies on the disk that are clean already, so that they can be played.
    pub fn link_clean(&mut self, setup: CleanSetup, pool: &Arc<MediaPool>) {
        match CleanLink::start(setup, self.gpu(), pool.clone()) {
            Ok(link) => {
                let link = Arc::new(link);
                self.media = Arc::new(WithClean::new(self.media.clone(), link.clone()));
                self.clean = Some(link);
            }
            Err(why) => log::error!("no clean copies: {why}"),
        }
    }

    /// Once in each frame. `is_busy` = a film is being made, which needs the card more. So does what plays.
    pub fn look_ahead(&mut self, app: &App, is_busy: bool) {
        if self.clean.is_none() && self.mattes.is_none() {
            return;
        }
        // While he drags the project is not what it will be.
        if app.store.is_dragging() {
            self.told = None;
            self.clean.iter().for_each(|link| link.hold());
            self.mattes.iter().for_each(MatteMaker::hold);
            return;
        }
        let (project, round) = (app.store.project(), app.files.round());
        let at = app.session.comp.map(|comp| (comp, app.session.frame));
        // For a moment after he has moved the card is his.
        let moved = self.at.as_ref().and_then(|(.., since)| RESTS.checked_sub(since.elapsed()));
        if let Some(left) = moved.filter(|_| !app.session.playing) {
            self.ctx.request_repaint_after(left);
        }
        let hold = app.session.playing || is_busy || moved.is_some();
        // Where he is only counts when he stands still.
        let is_known = |told: &Told| {
            Arc::ptr_eq(&told.project, project) && (told.hold, told.round) == (hold, round) && (hold || told.at == at)
        };
        if !self.told.as_ref().is_some_and(is_known) {
            if let Some(link) = &self.clean {
                link.follow(project, at, hold, round);
            }
            if let Some(maker) = &self.mattes {
                let (fonts, expressions) = (app.fonts.clone(), app.expressions.clone());
                maker.follow((project, round), Sources { fonts, expressions, media: originals(app) }, at, hold);
            }
            self.told = Some(Told { project: project.clone(), at, hold, round });
        }
    }

    /// Nothing plays, and nothing he sees has changed for a moment.
    fn stands_still(&mut self, app: &App, comp: CompId) -> bool {
        let (project, frame) = (app.seen_project(), app.session.frame);
        let is_same = |(p, c, f, _): &&(Arc<Project>, CompId, Frame, Instant)| {
            Arc::ptr_eq(p, project) && (*c, *f) == (comp, frame) && !app.session.playing
        };
        let since = self.at.as_ref().filter(is_same).map(|(.., since)| *since);
        let since = since.unwrap_or_else(|| {
            let now = Instant::now();
            self.at = Some((project.clone(), comp, frame, now));
            now
        });
        let left = STILL.checked_sub(since.elapsed()).filter(|left| !left.is_zero());
        if let (Some(left), false) = (left, app.session.playing) {
            self.ctx.request_repaint_after(left);
        }
        left.is_none() && !app.session.playing
    }

    /// The card, for another engine beside this one.
    pub fn gpu(&self) -> Gpu {
        gpu(&self.state)
    }

    /// Asks when something has changed, and gives the newest pictures there are.
    pub fn picture(&mut self, desk: &mut Desk, wanted: WantedPicture) -> ShownPictures {
        let turned = std::mem::replace(&mut self.has_edges, wanted.has_edges) != wanted.has_edges;
        self.take_finished(desk);
        if let (true, Some(picture), Some(shown)) = (turned, self.main.newest.clone(), self.main.shown)
            && let Some(texture) = self.on_screen(&picture, &self.main, wanted.has_edges)
        {
            self.main.shown = Some(ShownPicture { texture, ..shown });
        }
        // The viewer shows layers, also while he works in Render.
        let at_hand = desk.app.session.nodes.turn_to(None);
        let watched = watched(desk);
        let tapped = desk.grading.asked().into_iter().map(tapped).collect();
        let app = &desk.app;
        if let Some(comp) = app.session.comp {
            let still = self.stands_still(app, comp);
            let solo = app.session.nodes.solo.union(&app.solo_parts()).copied().collect();
            let look = Look { solo, shown: app.looked_at(), watched, tapped };
            let free = wanted.free.map(|(view, area)| FreeLook { view, area });
            let shot = Shot {
                divide: wanted.divide,
                free,
                look,
                solo: app.solo_in_viewer().cloned(),
                at_work: app.session.at_work,
                onion: app.onion(),
                painting: app.painted_mask().filter(|_| !app.session.view.clean).map(|mask| (mask, tint())),
                behind: Some(tokens::behind_picture()),
                still,
                ..Shot::new(comp, app.session.frame.0 as f64)
            };
            // What the viewer would show if he looked through the camera, without what helps him draw.
            let film = wanted.film.map(|divide| Shot {
                divide,
                free: None,
                look: Look { watched: None, tapped: Vec::new(), ..shot.look.clone() },
                onion: None,
                painting: None,
                still: false,
                is_beside: true,
                ..shot.clone()
            });
            self.ask(app, shot);
            match film {
                Some(film) => self.ask(app, film),
                None if self.film.asked.take().is_some() => self.engine.drop_beside(),
                None => {}
            }
        }
        desk.app.session.nodes.turn_to(Some(at_hand));
        let waited = self.late_since.map(|since| since.elapsed());
        if let Some(left) = waited.and_then(|w| LATE.checked_sub(w)) {
            self.ctx.request_repaint_after(left);
        }
        let main = self.main.shown.map(|s| ShownPicture { is_late: waited.is_some_and(|w| w >= LATE), ..s });
        ShownPictures { main, film: self.film.shown.filter(|_| wanted.film.is_some()) }
    }

    /// Unless it is just what was asked for last.
    fn ask(&mut self, app: &App, shot: Shot) {
        let (round, arrived) = (app.media_round(), self.arrived.load(Ordering::Relaxed));
        let is_same = |a: &Asked| {
            (a.round, &a.shot) == (round, &shot)
                && Arc::ptr_eq(&a.project, app.seen_project())
                && Arc::ptr_eq(&a.fonts, &app.fonts)
                && !(a.is_waiting && a.arrived != arrived)
        };
        if self.place_of(&shot).asked.as_ref().is_some_and(is_same) {
            return;
        }
        let (fonts, sources) = (app.fonts.clone(), self.sources(app));
        self.engine.ask(Job { project: Arc::clone(app.seen_project()), shot: shot.clone(), sources });
        let project = Arc::clone(app.seen_project());
        let place = self.place_of(&shot);
        place.asked = Some(Asked { project, round, shot, fonts, arrived, is_waiting: false });
    }

    fn place_of(&mut self, shot: &Shot) -> &mut Place {
        if shot.is_beside { &mut self.film } else { &mut self.main }
    }

    /// Fetches the pixels he looks at. It takes a moment: they come with one of the next pictures of the window.
    pub fn look(&mut self, probe: &mut Probe) {
        if let Some(reading) = &self.reading {
            let _ = self.state.device.poll(wgpu::PollType::Poll);
            match reading.done() {
                None => return,
                Some(pixels) => probe.seen = pixels.map(|p| (reading.at, p.rgba.as_chunks::<4>().0.to_vec())),
            }
            self.reading = None;
        }
        let newest = if probe.is_beside { &self.film.newest } else { &self.main.newest };
        if let (Some(at), Some(picture)) = (probe.wanted.take(), newest) {
            let gpu = Gpu { device: self.state.device.clone(), queue: self.state.queue.clone(), name: String::new() };
            self.reading = Some(Reading::start(&gpu, picture, at, SEEN));
        }
    }

    /// The newest picture is not on screen yet.
    pub fn is_coming(&self) -> bool {
        !self.engine.is_idle()
    }

    /// Once in each frame, after the panels have been drawn.
    pub fn look_after_thumbnails(&mut self, ctx: &Context, desk: &mut Desk) {
        if std::mem::take(&mut self.has_failed) {
            desk.say("message.no_picture");
        }
        let (sources, arrived) = (self.sources(&desk.app), self.arrived.load(Ordering::Relaxed));
        self.thumbnails.look_after(ctx, desk, &self.engine, &sources, arrived);
    }

    fn sources(&self, app: &App) -> Sources {
        Sources { fonts: app.fonts.clone(), expressions: app.expressions.clone(), media: self.media.clone() }
    }

    fn show_nodes(&self, desk: &mut Desk, nodes: Vec<SeenNode>) {
        let made = nodes.into_iter().map(|node| {
            let picture = node.picture.map(|(size, rgba)| (size.map(|n| n as usize), rgba));
            let milliseconds = node.took.map(|t| t.as_secs_f64() * 1000.0);
            (node.spot, NodePicture::new(&self.ctx, picture, milliseconds))
        });
        desk.thumbs.put_nodes(made.collect());
    }

    fn take_finished(&mut self, desk: &mut Desk) {
        while let Some(finished) = self.engine.finished() {
            self.take(desk, finished);
        }
    }

    fn take(&mut self, desk: &mut Desk, finished: Finished) {
        let is_main = !finished.shot.is_beside;
        if let Some(asked) = self.place_of(&finished.shot).asked.as_mut().filter(|a| a.shot == finished.shot) {
            asked.is_waiting = finished.is_waiting;
        }
        if is_main {
            self.late_since = finished.is_waiting.then(|| self.late_since.unwrap_or_else(Instant::now));
            self.show_nodes(desk, finished.nodes);
            for seen in finished.effects {
                let before = seen.before.map(|b| Before { edges: b.edges, size: b.light.size, rgba: b.light.rgba });
                let after = After { edges: seen.after.edges, size: seen.after.size, rgba: seen.after.rgba };
                desk.grading.put(seen.effect, after, before);
            }
        }
        let picture = match finished.picture {
            Ok(picture) => picture,
            Err(why) => {
                self.has_failed |= is_main;
                return log::error!("no picture of frame {}: {why}", finished.shot.frame);
            }
        };
        // At a cut the last picture stands until the next film is here. It is asked for again when it comes.
        let before = self.place_of(&finished.shot).shown;
        if finished.has_hole && before.is_some_and(|s| s.comp == finished.shot.comp) {
            return;
        }
        let (place, has_edges) = if is_main { (&self.main, self.has_edges) } else { (&self.film, false) };
        let Some(texture) = self.on_screen(&picture, place, has_edges) else { return };
        let area = finished.shot.free.map(|f| f.area);
        let shown = ShownPicture { texture, comp: finished.shot.comp, area, is_late: false };
        let place = self.place_of(&finished.shot);
        (place.shown, place.newest) = (Some(shown), Some(picture));
    }

    /// Gives the picture to the window, in the place of the one before.
    fn on_screen(&self, picture: &Texture, place: &Place, has_edges: bool) -> Option<TextureId> {
        let view = &picture.view()?;
        let (device, mut painter) = (&self.state.device, self.state.renderer.write());
        let mag_filter = if has_edges { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear };
        let sampler =
            wgpu::SamplerDescriptor { mag_filter, min_filter: wgpu::FilterMode::Linear, ..Default::default() };
        Some(match place.shown {
            Some(ShownPicture { texture, .. }) => {
                painter.update_egui_texture_from_wgpu_texture_with_sampler_options(device, view, sampler, texture);
                texture
            }
            None => painter.register_native_texture_with_sampler_options(device, view, sampler),
        })
    }
}

fn tapped(asked: AskedOf) -> Tapped {
    Tapped { effect: asked.effect, before: asked.before, clipped: asked.clipped }
}

/// What is cut out has the main colour of the app while he paints on it.
fn tint() -> [f64; 3] {
    let [r, g, b, _] = tokens::accent().to_array();
    [r, g, b].map(|n| f64::from(n) / 255.0)
}

/// The nodes on screen that show their picture or their time.
fn watched(desk: &Desk) -> Option<Watched> {
    let mut effect = None;
    let node = |spot: Spot| {
        let (of, out, look) = desk.app.output_of(&spot)?;
        effect = Some(of);
        Some(WatchedNode { spot, out, picture: look.picture && !look.folded, time: look.time })
    };
    let nodes: Vec<_> = desk.thumbs.wanted_nodes().into_iter().filter_map(node).collect();
    Some(Watched { effect: effect?, nodes })
}

fn gpu(state: &RenderState) -> Gpu {
    let info = state.adapter.get_info();
    let name = format!("{} ({:?}, {} {})", info.name, info.backend, info.driver, info.driver_info);
    Gpu { device: state.device.clone(), queue: state.queue.clone(), name }
}
