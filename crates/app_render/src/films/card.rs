//! From the numbers of a decoder to linear light, all of it on the card. `app_media::to_rgba` and `app_color` say what is
//! right; the tests hold this up against them.

use crate::Gpu;
use crate::passes::{Passes, bytes_of};
use crate::picture::Picture;
use crate::pool::{LIGHT, Room};
use app_color::{Curve, Group, Profile};
use app_media::{Layout, RgbaImage, to_rgba};
use std::sync::Arc;
use wgpu::util::DeviceExt;

const CODE: &str = concat!(
    include_str!("../shaders/light.wgsl"),
    include_str!("../shaders/film_light.wgsl"),
    include_str!("../shaders/film.wgsl")
);
const PLANES: usize = 4;

pub(super) struct FilmPass {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    empty: Room,
    /// The planes of this picture. The card reads them only when all of it is sent, so none is used twice before that.
    held: Vec<Arc<Room>>,
}

/// One plane on its way: its numbers, the bytes from row to row, and how the card holds them.
struct Load<'a> {
    bytes: &'a [u8],
    stride: usize,
    size: [u32; 2],
    format: wgpu::TextureFormat,
}

/// What the numbers of the file become.
#[derive(Clone, Copy)]
pub(super) enum Into<'a> {
    Light {
        profile: &'a Profile,
        is_soft: bool,
        is_distance: bool,
    },
    /// Red, green and blue as the camera wrote them.
    Stored,
    /// Light, from a clean copy that was written smaller by so much, to have room for what is brighter than white.
    LightTimes {
        profile: &'a Profile,
        is_soft: bool,
        times: f64,
    },
}

impl FilmPass {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = layout(&gpu.device);
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("film"),
            source: wgpu::ShaderSource::Wgsl(CODE.into()),
        });
        let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("film"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("whole"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                targets: &[Some(LIGHT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let empty = Room::new(gpu, [1, 1], wgpu::TextureFormat::R8Uint);
        Self { layout, pipeline, empty, held: Vec::new() }
    }

    /// All has been sent to the card.
    pub fn let_go(&mut self) {
        self.held.clear();
    }

    /// `size` = that of the file: a light copy has fewer pixels, and is shown as large.
    pub fn draw(
        &mut self,
        passes: &mut Passes,
        source: &app_media::Picture,
        size: [u32; 2],
        detail: f64,
        into: Into<'_>,
    ) -> Picture {
        let longest = passes.gpu.longest_side();
        if source.size().iter().any(|n| *n > longest) {
            let smaller = to_rgba(source).smaller(longest);
            let bytes: Vec<u8> = smaller.pixels.iter().flatten().flat_map(|n| n.to_le_bytes()).collect();
            return self.convert(
                passes,
                &Numbers::of_image(&smaller),
                &[image_load(&smaller, &bytes)],
                (size, detail, into),
            );
        }
        let format = format_of(source.layout());
        let planes: Vec<_> = (0..source.planes())
            .filter_map(|i| source.plane(i))
            .map(|p| Load { bytes: p.bytes, stride: p.stride, size: p.size, format })
            .collect();
        self.convert(passes, &Numbers::of(source), &planes, (size, detail, into))
    }

    fn convert(
        &mut self,
        passes: &mut Passes,
        numbers: &Numbers,
        planes: &[Load<'_>],
        (size, detail, into): ([u32; 2], f64, Into<'_>),
    ) -> Picture {
        let there = planes.first().map_or(size, |p| p.size);
        let shown = size.map(f64::from);
        let ratio = |side: usize| match (there.get(side), shown.get(side)) {
            (Some(there), Some(shown)) if *shown > 0.0 => f64::from(*there) / shown,
            _ => 1.0,
        };
        // A light copy has no more to give than it has.
        let (texels, detail) = passes.fit(shown, detail.min(ratio(0).max(ratio(1))));
        let step = [ratio(0) / detail, ratio(1) / detail];
        let (profile, is_soft, times) = match into {
            Into::Light { profile, is_soft, .. } => (profile, is_soft, 1.0),
            Into::LightTimes { profile, is_soft, times } => (profile, is_soft, times),
            Into::Stored => (app_color::PLAIN, false, 1.0),
        };
        // The curves for HDR have an end of their own.
        let top = if profile.group == Group::Hdr { 1.0 } else { numbers.top };
        let [a, [d, e, f, _], c] = profile.to_rec709.map(|[r, g, b]| [r, g, b, top]);
        let b = [d, e, f, times];
        let curve = f64::from(match into {
            Into::Stored => STORED,
            Into::Light { is_distance: true, .. } => DISTANCE,
            _ => curve_number(profile.curve),
        });
        let end = there.map(f64::from);
        let rows = [
            numbers.layout,
            numbers.range,
            [numbers.weights[0], numbers.weights[1], curve, f64::from(u8::from(is_soft))],
            a,
            b,
            c,
            [end[0], end[1], step[0], step[1]],
        ];
        let textures: Vec<_> = planes.iter().map(|p| self.plane(passes, p)).collect();
        let target = passes.pool.take(&passes.gpu, texels, LIGHT);
        let uniforms = passes.gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &bytes_of(&rows),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }];
        let pictures = textures.iter().map(|t| &**t).chain(std::iter::repeat(&self.empty)).take(PLANES);
        entries.extend((1..).zip(pictures).map(|(binding, plane)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(&plane.view),
        }));
        let inputs = passes.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = passes.pass(&target, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &inputs, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.held.extend(textures);
        Picture::new(passes.handed_in(target, 0), [0.0; 2], detail)
    }

    fn plane(&self, passes: &mut Passes, load: &Load<'_>) -> Arc<Room> {
        let [width, height] = load.size;
        let texture = passes.pool.take(&passes.gpu, load.size, load.format);
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(load.stride as u32),
            rows_per_image: Some(height),
        };
        let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        passes.gpu.queue.write_texture(texture.texture.as_image_copy(), load.bytes, layout, extent);
        texture
    }
}

/// How the shader reads the numbers.
struct Numbers {
    /// What they are (0 = YUV, 1 = whole RGBA, 2 = RGBA with a point, 3 = the same in 16 bits), how much smaller the colour planes are, has alpha.
    layout: [f64; 4],
    /// Black, from black to white, the whole colour difference, no colour.
    range: [f64; 4],
    /// How much of the brightness is red and blue; the top value is in `layout`'s place for RGBA.
    weights: [f64; 2],
    /// How bright they can say that something is. White is 1.
    top: f64,
}

const TOP: f64 = 65_535.0;

impl Numbers {
    fn of(source: &app_media::Picture) -> Self {
        let weights = source.coding().matrix.weights();
        match source.layout() {
            Layout::Yuv { chroma, bits, alpha } => {
                let step = f64::from(1_u32 << (bits - 8));
                let top = 256.0 * step - 1.0;
                let [black, bright, color] = source.coding().range(bits);
                let [across, down] = chroma.shift().map(f64::from);
                // The top value of alpha follows from the number of bits.
                let has_alpha = if alpha { top } else { 0.0 };
                Self {
                    layout: [0.0, across, down, has_alpha],
                    range: [black, bright, color, 128.0 * step],
                    weights,
                    top: (top - black) / bright,
                }
            }
            Layout::Rgba8 => Self::whole(255.0),
            Layout::Rgba16 => Self::whole(TOP),
            Layout::RgbaF32 => Self::with_point(2.0),
            Layout::RgbaF16 => Self::with_point(3.0),
        }
    }

    fn of_image(_: &RgbaImage) -> Self {
        Self::whole(TOP)
    }

    fn with_point(kind: f64) -> Self {
        Self { layout: [kind, 0.0, 0.0, 1.0], range: [0.0; 4], weights: [0.0; 2], top: 1.0 }
    }

    fn whole(top: f64) -> Self {
        Self { layout: [1.0, 0.0, 0.0, top], range: [0.0; 4], weights: [0.0; 2], top: 1.0 }
    }
}

fn image_load<'a>(image: &RgbaImage, bytes: &'a [u8]) -> Load<'a> {
    let stride = image.size[0] as usize * 8;
    Load { bytes, stride, size: image.size, format: wgpu::TextureFormat::Rgba16Uint }
}

fn format_of(layout: Layout) -> wgpu::TextureFormat {
    match layout {
        Layout::Yuv { bits: 8, .. } => wgpu::TextureFormat::R8Uint,
        Layout::Yuv { .. } => wgpu::TextureFormat::R16Uint,
        Layout::Rgba8 => wgpu::TextureFormat::Rgba8Uint,
        Layout::Rgba16 | Layout::RgbaF16 => wgpu::TextureFormat::Rgba16Uint,
        // Read as they are, and taken for numbers with a point in the shader.
        Layout::RgbaF32 => wgpu::TextureFormat::Rgba32Uint,
    }
}

/// The place in `film_light.wgsl` of what shows distances from near to far. It is no profile a file can have.
const DISTANCE: u8 = 14;
/// No curve at all.
pub(crate) const STORED: u8 = 15;

/// The curve's place in `film_light.wgsl`.
pub(super) fn curve_number(curve: Curve) -> u8 {
    match curve {
        Curve::Srgb => 0,
        Curve::Linear => 1,
        Curve::SLog3 => 2,
        Curve::LogC3 => 3,
        Curve::LogC4 => 4,
        Curve::Log3G10 => 5,
        Curve::BmdFilm5 => 6,
        Curve::CLog3 => 7,
        Curve::VLog => 8,
        Curve::DLog => 9,
        Curve::Pq => 10,
        Curve::Hlg => 11,
        Curve::AdobeRgb => 12,
        Curve::ProPhoto => 13,
    }
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry =
        |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
    let uniform = wgpu::BufferBindingType::Uniform;
    let uniform = wgpu::BindingType::Buffer { ty: uniform, has_dynamic_offset: false, min_binding_size: None };
    let plane = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Uint,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let mut entries = vec![entry(0, uniform)];
    entries.extend((1..).take(PLANES).map(|binding| entry(binding, plane)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
}
