//! Between the engine and the window: asks for the picture that is needed now, and puts the finished one on screen.

use app_commands::App;
use app_panels::ShownPicture;
use app_project::CompId;
use app_render::{Engine, Gpu, Job, NoMedia, Shot, Sources};
use app_ui_kit::{Context, TextureId};
use egui_wgpu::{RenderState, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use std::sync::Arc;

/// The strongest card in the machine, with everything it can do. (A laptop has a weak one as well.)
pub fn graphics_setup() -> WgpuConfiguration {
    let mut create = WgpuSetupCreateNew::without_display_handle();
    create.power_preference = wgpu::PowerPreference::HighPerformance;
    create.instance_descriptor.backends = wgpu::Backends::VULKAN | wgpu::Backends::DX12;
    create.device_descriptor = Arc::new(Gpu::wanted);
    WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(create), ..Default::default() }
}

pub struct EnginePicture {
    engine: Engine,
    state: RenderState,
    media: Arc<NoMedia>,
    asked: Option<(u64, Shot)>,
    shown: Option<(TextureId, CompId)>,
}

impl EnginePicture {
    pub fn start(state: RenderState, ctx: &Context) -> std::io::Result<Self> {
        let info = state.adapter.get_info();
        let name = format!("{} ({:?}, {} {})", info.name, info.backend, info.driver, info.driver_info);
        log::info!("graphics card: {name}");
        // A fault on the card is written down, and the next picture tried: it never takes the app with it.
        state.device.on_uncaptured_error(Arc::new(|e| log::error!("graphics card: {e}")));
        let gpu = Gpu { device: state.device.clone(), queue: state.queue.clone(), name };
        let ctx = ctx.clone();
        let engine = Engine::start(gpu, move || ctx.request_repaint())?;
        Ok(Self { engine, state, media: Arc::new(NoMedia), asked: None, shown: None })
    }

    /// Asks when something has changed, and gives the newest picture there is.
    pub fn picture(&mut self, app: &App, divide: u32) -> Option<ShownPicture> {
        self.take_finished();
        if let Some(comp) = app.session.comp {
            let shot = Shot { divide, ..Shot::new(comp, app.session.frame.0 as f64) };
            let wanted = (app.store.revision(), shot);
            if self.asked.as_ref() != Some(&wanted) {
                let (fonts, expressions) = (app.fonts.clone(), app.expressions.clone());
                let sources = Sources { fonts, expressions, media: self.media.clone() };
                self.engine.ask(Job { project: Arc::clone(app.store.project()), shot: wanted.1.clone(), sources });
                self.asked = Some(wanted);
            }
        }
        self.shown.map(|(texture, comp)| ShownPicture { texture, comp })
    }

    fn take_finished(&mut self) {
        let Some(finished) = self.engine.finished() else { return };
        let picture = match finished.picture {
            Ok(picture) => picture,
            Err(why) => return log::error!("no picture of frame {}: {why}", finished.shot.frame),
        };
        let (device, view, mut painter) = (&self.state.device, picture.view(), self.state.renderer.write());
        // Sharp pixels when he looks closer, even when it is smaller than the screen.
        let sampler = wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        };
        let texture = match self.shown {
            Some((texture, _)) => {
                painter.update_egui_texture_from_wgpu_texture_with_sampler_options(device, view, sampler, texture);
                texture
            }
            None => painter.register_native_texture_with_sampler_options(device, view, sampler),
        };
        self.shown = Some((texture, finished.shot.comp));
    }
}
