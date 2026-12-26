//! Drawing one picture from others. Every shader is run the same way, so an effect is only its own formula.

use crate::flare::RayPasses;
use crate::make::Still;
use crate::marks::MarkPasses;
use crate::pool::{LIGHT, Pool, Room};
use crate::read::to_half;
use crate::recorded::{Step, Texture};
use crate::{Gpu, RenderError, blend};
use app_color::{Curve, to_linear};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::channel;
use wgpu::util::DeviceExt;

pub(crate) const ROWS: usize = 32;
const PICTURES: usize = 4;
/// The curves of sRGB and what brightness is, for every shader.
const LIGHT_CODE: &str = include_str!("shaders/light.wgsl");

/// A shader: its name and the code of its `main`. `common.wgsl` and the blend modes are put in front of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shader {
    pub name: &'static str,
    pub code: &'static str,
}

macro_rules! shader {
    ($name:literal) => {
        crate::passes::Shader {
            name: $name,
            code: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shaders/", $name, ".wgsl")),
        }
    };
}
pub(crate) use shader;

/// What happens to what is in the target already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Onto {
    /// It is replaced.
    Nothing,
    /// The new is laid over it, inside this area only: left, top, width, height.
    Over([u32; 4]),
    /// The new replaces it inside this area only.
    Inside([u32; 4]),
}

pub(crate) struct Passes {
    pub gpu: Gpu,
    pub(crate) pool: Pool,
    pub(crate) still: Still,
    /// How many textures have been handed in from outside.
    handed_in: u64,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<(&'static str, wgpu::TextureFormat, bool), wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    pub(crate) empty: Room,
    pub(crate) marks: MarkPasses,
    pub(crate) rays: RayPasses,
    front: String,
    encoder: Option<wgpu::CommandEncoder>,
}

impl Passes {
    pub fn new(gpu: Gpu) -> Self {
        let layout = bind_layout(&gpu.device);
        let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let empty = Room::new(&gpu, [1, 1], LIGHT);
        let front = [
            include_str!("shaders/common.wgsl"),
            LIGHT_CODE,
            &blend::shader(),
            include_str!("shaders/effect_parts.wgsl"),
        ];
        let front =
            [&front[..], &[include_str!("shaders/plane_parts.wgsl"), include_str!("shaders/node_parts.wgsl")]].concat();
        let (pool, pipelines, marks) = (Pool::default(), HashMap::new(), MarkPasses::new(&gpu));
        let (front, rays) = (front.join("\n"), RayPasses::new(&gpu));
        let (still, handed_in, encoder) = Default::default();
        Self {
            gpu,
            pool,
            still,
            handed_in,
            layout,
            pipeline_layout,
            pipelines,
            sampler,
            empty,
            marks,
            rays,
            front,
            encoder,
        }
    }

    /// How many texels something of this size gets, and the detail that is then left: the card may not hold it whole.
    pub fn fit(&self, size: [f64; 2], detail: f64) -> ([u32; 2], f64) {
        let longest = size.iter().copied().fold(1.0, f64::max);
        let detail = detail.min(f64::from(self.gpu.longest_side()) / longest);
        (size.map(|n| (n * detail).ceil().max(1.0) as u32), detail)
    }

    /// The longest side a picture can have on this card.
    pub fn largest(&self) -> f64 {
        f64::from(self.gpu.longest_side())
    }

    /// Room for a picture. Never larger than the card can hold, never smaller than one texel.
    pub fn room(&mut self, size: [u32; 2]) -> Arc<Texture> {
        let longest = self.gpu.longest_side();
        self.room_for(size.map(|n| n.clamp(1, longest)), LIGHT)
    }

    pub fn room_for(&mut self, size: [u32; 2], format: wgpu::TextureFormat) -> Arc<Texture> {
        Arc::new(Texture::blank(size, format))
    }

    /// Something that was drawn on the card by somebody else. `name`: see [`Texture::name`].
    pub fn handed_in(&mut self, room: Arc<Room>, name: u64) -> Arc<Texture> {
        self.handed_in += 1;
        Arc::new(Texture::outside(room, self.handed_in, name))
    }

    pub fn clear(&mut self, target: &Texture) {
        self.fill(target, [0.0; 4]);
    }

    /// One colour all over: light, premultiplied.
    pub fn fill(&mut self, target: &Texture, color: [f64; 4]) {
        self.record(target, Step::Fill(color), &[]);
    }

    pub fn copy_area(&mut self, from: &Texture, to: &Texture, area: [u32; 4]) {
        self.record(to, Step::Copy(area), &[from]);
    }

    /// A picture of one row, made here and not on the card: the colours of a gradient, the heights of a curve.
    pub fn row_of(&mut self, texels: &[[f64; 4]]) -> Arc<Texture> {
        let target = self.room([texels.len().max(1) as u32, 1]);
        let bytes = texels.iter().flatten().flat_map(|n| to_half(*n as f32).to_le_bytes()).collect();
        self.record(&target, Step::Texels(bytes), &[]);
        target
    }

    /// Draws `shader` with these numbers and pictures.
    pub fn draw(&mut self, shader: Shader, rows: &[[f64; 4]], pictures: &[&Texture], onto: Onto, target: &Texture) {
        self.record(target, Step::Draw { shader, rows: rows.to_vec(), onto }, pictures);
    }

    pub(crate) fn fill_on_card(&mut self, target: &Room, [r, g, b, a]: [f64; 4]) {
        let _ = self.pass(target, wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }));
    }

    pub(crate) fn copy_on_card(&mut self, from: &Room, to: &Room, [x, y, width, height]: [u32; 4]) {
        let (from, to) = (area(from, x, y), area(to, x, y));
        self.encoder().copy_texture_to_texture(from, to, wgpu::Extent3d { width, height, depth_or_array_layers: 1 });
    }

    pub(crate) fn texels_on_card(&mut self, bytes: &[u8], target: &Room) {
        let width = target.size()[0];
        let contents =
            &wgpu::util::BufferInitDescriptor { label: None, contents: bytes, usage: wgpu::BufferUsages::COPY_SRC };
        let buffer = self.gpu.device.create_buffer_init(contents);
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 8), rows_per_image: None };
        let extent = wgpu::Extent3d { width, height: 1, depth_or_array_layers: 1 };
        self.encoder().copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            area(target, 0, 0),
            extent,
        );
    }

    pub(crate) fn draw_on_card(
        &mut self,
        shader: Shader,
        rows: &[[f64; 4]],
        pictures: &[Arc<Room>],
        onto: Onto,
        target: &Room,
    ) {
        let format = target.texture.format();
        let over = matches!(onto, Onto::Over(_));
        self.make_pipeline(shader, format, over);
        let inputs = self.bind(rows, pictures);
        let load = match onto {
            Onto::Nothing => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            Onto::Over(_) | Onto::Inside(_) => wgpu::LoadOp::Load,
        };
        let Some(pipeline) = self.pipelines.get(&(shader.name, format, over)).cloned() else { return };
        let mut pass = self.pass(target, load);
        if let Onto::Over([x, y, w, h]) | Onto::Inside([x, y, w, h]) = onto {
            pass.set_scissor_rect(x, y, w, h);
        }
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &inputs, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Everything asked for is handed to the card, and the picture is done.
    pub fn send(&mut self) {
        self.submit();
        self.pool.next_round();
    }

    /// Everything asked for until now is handed to the card, so it can be read back.
    pub fn submit(&mut self) {
        if let Some(encoder) = self.encoder.take() {
            self.gpu.queue.submit([encoder.finish()]);
        }
    }

    /// Waits until the card has drawn what it was handed.
    pub fn wait_for_card(&self) {
        let (done, answer) = channel();
        self.gpu.queue.on_submitted_work_done(move || _ = done.send(()));
        self.gpu.answer(&answer);
    }

    /// Lets go of all textures. After the card has run out of memory, some of them are not there.
    pub fn forget(&mut self) {
        (self.pool, self.still) = Default::default();
    }

    pub fn encoder(&mut self) -> &mut wgpu::CommandEncoder {
        let device = &self.gpu.device;
        self.encoder.get_or_insert_with(|| device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default()))
    }

    /// Runs `work`, and gives what the card had to say about it as an error.
    pub fn watched<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T, RenderError>) -> Result<T, RenderError> {
        let memory = self.gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let faults = self.gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let done = work(self);
        self.send();
        let faults = pollster::block_on(faults.pop());
        let memory = pollster::block_on(memory.pop());
        match memory.or(faults) {
            Some(e) => Err(RenderError::Card(e.to_string())),
            None => done,
        }
    }

    pub(crate) fn pass(&mut self, target: &Room, load: wgpu::LoadOp<wgpu::Color>) -> wgpu::RenderPass<'static> {
        let attachment = wgpu::RenderPassColorAttachment {
            view: &target.view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        };
        let describe = wgpu::RenderPassDescriptor { color_attachments: &[Some(attachment)], ..Default::default() };
        self.encoder().begin_render_pass(&describe).forget_lifetime()
    }

    fn bind(&self, rows: &[[f64; 4]], pictures: &[Arc<Room>]) -> wgpu::BindGroup {
        let mut bytes = bytes_of(rows);
        bytes.resize(ROWS * 16, 0);
        let uniforms = self.gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        ];
        let pictures = pictures.iter().map(|p| &**p).chain(std::iter::repeat(&self.empty)).take(PICTURES);
        entries.extend((2..).zip(pictures).map(|(binding, picture)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(&picture.view),
        }));
        self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        })
    }

    fn make_pipeline(&mut self, shader: Shader, format: wgpu::TextureFormat, over: bool) {
        if self.pipelines.contains_key(&(shader.name, format, over)) {
            return;
        }
        let module = self.gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(shader.name),
            source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", self.front, shader.code).into()),
        });
        let blend = over.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let target = wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL };
        let entries = ["whole", "main"];
        let made = (shader.name, wgpu::PrimitiveTopology::TriangleList);
        let pipeline = pipeline(&self.gpu, made, &self.pipeline_layout, (&module, entries), target);
        self.pipelines.insert((shader.name, format, over), pipeline);
    }
}

/// A way to draw: its name and what its corners make, and the two functions in `module` that place them and colour them.
pub(crate) fn pipeline(
    gpu: &Gpu,
    (label, topology): (&str, wgpu::PrimitiveTopology),
    layout: &wgpu::PipelineLayout,
    (module, [corners, colour]): (&wgpu::ShaderModule, [&str; 2]),
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(corners),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(colour),
            compilation_options: Default::default(),
            targets: &[Some(target)],
        }),
        primitive: wgpu::PrimitiveState { topology, ..Default::default() },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Numbers as the card reads them.
pub(crate) fn bytes_of(rows: &[[f64; 4]]) -> Vec<u8> {
    rows.iter().flatten().flat_map(|n| (*n as f32).to_le_bytes()).collect()
}

/// A display value as light, with no end upwards: the same as `open_light` in the shaders.
pub(crate) fn to_open_light(d: f64) -> f64 {
    if d > 1.0 { 1.0 + (d - 1.0) * 2.275 } else { to_linear(Curve::Srgb, d) }
}

/// Display values he picked, in linear light and premultiplied.
pub(crate) fn to_light([r, g, b, a]: [f64; 4]) -> [f64; 4] {
    let light = |v: f64| to_linear(Curve::Srgb, v.max(0.0)) * a;
    [light(r), light(g), light(b), a]
}

fn area(texture: &Room, x: u32, y: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z: 0 }, ..texture.texture.as_image_copy() }
}

fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry =
        |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let picture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let mut entries =
        vec![entry(0, uniform), entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))];
    entries.extend((2..).take(PICTURES).map(|binding| entry(binding, picture)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
}
