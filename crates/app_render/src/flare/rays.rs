//! Nets of rays through a lens, on their way to the card.

use crate::Gpu;
use crate::passes::{Passes, bytes_of, pipeline};
use crate::pool::{LIGHT, Room};
use crate::recorded::{Step, Texture, hash_rows};
use app_lens::{Flare, Plan, Plans, Reflection, TURN, WAVES};
use std::hash::{Hash, Hasher};
use wgpu::util::DeviceExt;

/// Pieces across and down: for what is large and bright, and for the rest.
const NETS: [u32; 2] = [56, 22];
/// So little a net can be pressed together: without it a fold would be endlessly bright.
const LEAST: f64 = 0.02;

type Row = [f64; 4];

/// The reflections that go on one picture.
#[derive(Debug)]
pub(crate) struct Rays {
    lens: Vec<Row>,
    reflections: Vec<Row>,
    /// How many have the fine net, and how many the coarse.
    many: [u32; 2],
}

impl Hash for Rays {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.many.hash(state);
        [&self.lens, &self.reflections].into_iter().for_each(|rows| hash_rows(rows, state));
    }
}

/// What a wavelength adds to red, green and blue. Together they make white.
fn color_of(wave: f64) -> [f64; 3] {
    let near = |wave: f64, middle: f64, wide: f64| (-0.5 * ((wave - middle) / wide).powi(2)).exp();
    let raw = |wave: f64| {
        let red = near(wave, 0.605, 0.032) + 0.22 * near(wave, 0.44, 0.018);
        [red, near(wave, 0.54, 0.034), near(wave, 0.455, 0.028)]
    };
    let mut out = raw(wave);
    for (n, own) in out.iter_mut().enumerate() {
        *own /= WAVES.iter().filter_map(|w| raw(*w).get(n).copied()).sum::<f64>();
    }
    out
}

impl Rays {
    /// `place` = the film on the picture: where its middle is, and one millimetre right and up, from -1 to 1.
    pub fn new(flare: &Flare, plan: &Plan, dust: f64, place: Row, [fine, coarse]: [&[&Reflection]; 2]) -> Self {
        let (setup, lens) = (&flare.setup, plan.lens);
        let ([dx, dy, dz], [r, g, b]) = (plan.way, flare.lamp.light);
        let front = lens.surfaces.first().map_or(1.0, |s| s.half);
        let rings = (plan.stop / 11.0).min(1.0) * 0.55;
        let mut rows = vec![
            [dx, dy, dz, lens.surfaces.len() as f64],
            [lens.film, plan.iris, setup.coating.amount, setup.coating.wave],
            [lens.squeeze, setup.reflections / plan.opening(), LEAST, rings],
            [f64::from(plan.blades), plan.round, TURN, dust.min(1.0)],
            [r, g, b, front],
            place,
            [fine.len() as f64, f64::from(NETS[0]), f64::from(NETS[1]), 0.0],
        ];
        rows.extend(WAVES.map(|wave| {
            let [r, g, b] = color_of(wave);
            [r, g, b, wave]
        }));
        let flag = |on: bool| f64::from(u8::from(on));
        for s in &lens.surfaces {
            rows.push([s.z, s.curve, s.half, flag(s.is_round)]);
            rows.push([s.index[0], s.index[1], s.tint, flag(s.is_iris)]);
        }
        let reflections = fine.iter().chain(coarse).flat_map(|r| rows_of(r)).collect();
        Self { lens: rows, reflections, many: [fine.len() as u32, coarse.len() as u32] }
    }
}

fn rows_of(r: &Reflection) -> [Row; 5] {
    let ([x, y], [wx, wy], [w, h]) = (r.middle, r.widen, r.seen(1.0));
    let [red, green, blue] = r.change.color.map(|c| 1.0 + (c - 1.0) * r.change.colored).map(|c| c * r.change.strength);
    [
        [f64::from(r.pair.0), f64::from(r.pair.1), r.there(), r.change.colored],
        r.from,
        [x, y, wx, wy],
        [w * 1.5 + 0.1, h * 1.5 + 0.1, 0.0, 0.0],
        [red, green, blue, 0.0],
    ]
}

/// What the rays need on the card, and what was looked for last.
pub(crate) struct RayPasses {
    pub plans: Plans,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    nets: [wgpu::Buffer; 2],
}

impl RayPasses {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let code = include_str!("../shaders/flare/rays.wgsl");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("flare/rays"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let numbers = wgpu::BufferBindingType::Storage { read_only: true };
        let entries = [0, 1].map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: numbers, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        });
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        // Light on light is more light.
        let part = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let blend = Some(wgpu::BlendState { color: part, alpha: part });
        let target = wgpu::ColorTargetState { format: LIGHT, blend, write_mask: wgpu::ColorWrites::ALL };
        let made = ("flare/rays", wgpu::PrimitiveTopology::TriangleList);
        let pipeline = pipeline(gpu, made, &pipeline_layout, (&module, ["corner", "land"]), target);
        let nets = NETS.map(|many| {
            let contents: Vec<u8> = corners(many).flat_map(u32::to_le_bytes).collect();
            let usage = wgpu::BufferUsages::INDEX;
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &contents, usage })
        });
        Self { plans: Plans::default(), layout, pipeline, nets }
    }
}

/// The knots of each half of each piece of a net.
fn corners(many: u32) -> impl Iterator<Item = u32> {
    (0..many * many).flat_map(move |n| {
        let here = n / many * (many + 1) + n % many;
        let below = here + many + 1;
        [here, here + 1, below, here + 1, below + 1, below]
    })
}

impl Passes {
    /// Instead of what was in `target`.
    pub fn draw_rays(&mut self, rays: Rays, target: &Texture) {
        self.record(target, Step::Rays(rays), &[]);
    }

    pub(crate) fn rays_on_card(&mut self, Rays { lens, reflections, many }: &Rays, target: &Room) {
        let mut pass = self.pass(target, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        if reflections.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        let buffers = [lens, reflections].map(|rows| {
            let usage = wgpu::BufferUsages::STORAGE;
            let contents = bytes_of(rows);
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &contents, usage })
        });
        let entries: Vec<_> = (0..)
            .zip(&buffers)
            .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })
            .collect();
        let describe = wgpu::BindGroupDescriptor { label: None, layout: &self.rays.layout, entries: &entries };
        let inputs = device.create_bind_group(&describe);
        pass.set_pipeline(&self.rays.pipeline);
        pass.set_bind_group(0, &inputs, &[]);
        let waves = WAVES.len() as u32;
        let mut first = 0;
        for ((net, pieces), many) in self.rays.nets.iter().zip(NETS).zip(many) {
            if *many > 0 {
                pass.set_index_buffer(net.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..pieces * pieces * 6, 0, first * waves..(first + many) * waves);
            }
            first += many;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_colours_together_are_white() {
        let sum = |n: usize| WAVES.iter().map(|w| color_of(*w)[n]).sum::<f64>();
        assert!((0..3).all(|n| (sum(n) - 1.0).abs() < 1e-9));
    }
}
