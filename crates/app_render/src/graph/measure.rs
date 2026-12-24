//! What a whole picture says as a number: its average, and its lowest and highest number. The card adds up squares of the
//! picture, and the few numbers left are read back. That takes a moment, so an answer is kept as long as the picture is.

use super::kept::Measured;
use super::{Made, Walk};
use crate::passes::{Passes, bytes_of};
use crate::pool::Texture;
use wgpu::util::DeviceExt;

/// The side of a square, in texels. The same number is in the shader.
const SQUARE: u32 = 64;
const CODE: &str = concat!(include_str!("../shaders/light.wgsl"), include_str!("../shaders/node_measure.wgsl"));
/// Eight numbers of four bytes for each square.
const ANSWER: usize = 32;

pub(crate) struct MeasurePass {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl MeasurePass {
    fn new(device: &wgpu::Device) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform)),
                entry(1, picture),
                entry(2, buffer(wgpu::BufferBindingType::Storage { read_only: false })),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("node_measure"),
            source: wgpu::ShaderSource::Wgsl(CODE.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("node_measure"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { layout, pipeline }
    }

    /// `area` = what counts, in texels: left, top, right, bottom.
    fn run(&self, passes: &mut Passes, texture: &Texture, area: [f64; 4]) -> Option<Measured> {
        let [across, down] = texture.size().map(|n| n.div_ceil(SQUARE));
        let bytes = u64::from(across) * u64::from(down) * ANSWER as u64;
        let device = passes.gpu.device.clone();
        let make = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes, usage, mapped_at_creation: false })
        };
        let answers = make(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let back = make(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &bytes_of(&[area]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let inputs = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&texture.view) },
                wgpu::BindGroupEntry { binding: 2, resource: answers.as_entire_binding() },
            ],
        });
        let encoder = passes.encoder();
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &inputs, &[]);
            pass.dispatch_workgroups(across, down, 1);
        }
        encoder.copy_buffer_to_buffer(&answers, 0, &back, 0, bytes);
        passes.submit();
        let (done, wait) = std::sync::mpsc::channel();
        back.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            let _ = done.send(result);
        });
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).ok()?;
        wait.recv().ok()?.ok()?;
        let read = back.slice(..).get_mapped_range().ok()?;
        let squares = read.as_chunks::<ANSWER>().0.iter().map(|square| {
            let (numbers, _) = square.as_chunks::<4>();
            std::array::from_fn(|i| numbers.get(i).map_or(0.0, |b| f64::from(f32::from_le_bytes(*b))))
        });
        Some(together(squares))
    }
}

/// Squares: red, green, blue, alpha added up; lowest, highest, and how many texels.
fn together(squares: impl Iterator<Item = [f64; 8]>) -> Measured {
    let (mut sum, mut range) = ([0.0; 4], [f64::MAX, f64::MIN]);
    for [r, g, b, a, low, high, count, _] in squares.filter(|s| s.get(6).is_some_and(|n| *n > 0.0)) {
        let _ = count;
        sum = [sum[0] + r, sum[1] + g, sum[2] + b, sum[3] + a];
        range = [range[0].min(low), range[1].max(high)];
    }
    let [r, g, b, a] = sum;
    let average = if a > 1e-6 { [r / a, g / a, b / a] } else { [0.0; 3] };
    Measured { average, range: if range[0] <= range[1] { range } else { [0.0; 2] } }
}

impl Walk<'_, '_> {
    /// Only what is seen counts, inside the layer's rectangle.
    pub(super) fn measured(&self, made: &Made) -> Option<Measured> {
        let mut stage = self.stage.borrow_mut();
        let stage = &mut **stage;
        if let Some(known) = stage.graphs.measured(made.key) {
            return Some(known);
        }
        let picture = &made.picture;
        let [left, top, right, bottom] = if picture.loose { picture.edges() } else { self.site.around.area };
        let ([x, y], detail) = (picture.origin, picture.detail);
        let area = [(left - x) * detail, (top - y) * detail, (right - x) * detail, (bottom - y) * detail];
        let pass = stage.graphs.measure.take().unwrap_or_else(|| MeasurePass::new(&stage.passes.gpu.device));
        let measured = pass.run(stage.passes, &picture.texture, area);
        stage.graphs.measure = Some(pass);
        stage.graphs.keep_measured(made.key, measured?);
        measured
    }
}
