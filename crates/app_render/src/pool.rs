//! Textures are used again and again: making them is slow, and a picture needs many for a moment each.

use crate::Gpu;
use std::sync::Arc;

pub(crate) const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// What the window shows: display values, premultiplied, 8 bit.
pub(crate) const SHOWN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// How many pictures a texture may lie unused before it is let go.
const KEEP_FOR: u64 = 30;

#[derive(Debug)]
pub struct Texture {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
}

impl Texture {
    pub(crate) fn new(gpu: &Gpu, [width, height]: [u32; 2], format: wgpu::TextureFormat) -> Self {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }

    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }

    /// For the window, which shows it as it is.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }
}

#[derive(Default)]
pub(crate) struct Pool {
    all: Vec<(Arc<Texture>, u64)>,
    round: u64,
}

impl Pool {
    /// One that nobody holds any more, or a new one. What is in it is left over from before: draw over all of it.
    pub fn take(&mut self, gpu: &Gpu, size: [u32; 2], format: wgpu::TextureFormat) -> Arc<Texture> {
        let round = self.round;
        let free = self
            .all
            .iter_mut()
            .find(|(t, _)| Arc::strong_count(t) == 1 && t.size() == size && t.texture.format() == format);
        if let Some((texture, used)) = free {
            *used = round;
            return texture.clone();
        }
        let texture = Arc::new(Texture::new(gpu, size, format));
        self.all.push((texture.clone(), round));
        texture
    }

    /// Called when a picture is finished.
    pub fn next_round(&mut self) {
        self.round += 1;
        let oldest = self.round.saturating_sub(KEEP_FOR);
        self.all.retain(|(texture, used)| Arc::strong_count(texture) > 1 || *used >= oldest);
    }
}
