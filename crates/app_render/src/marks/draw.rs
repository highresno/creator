//! Marks on their way to the card.

use super::list::{Cover, Lay, Mark, Marks};
use super::sheet::{Sheet, room, sheets};
use crate::Gpu;
use crate::passes::{Passes, bytes_of, to_light};
use crate::pool::{LIGHT, Room};
use crate::recorded::{Step as Recorded, Texture, hash_rows};
use app_geom::draw::{Ink, InkStop};
use kurbo::{Affine, Rect};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use wgpu::util::DeviceExt;

const CODE: &str = concat!(include_str!("../shaders/light.wgsl"), include_str!("../shaders/marks.wgsl"));
const ENTRIES: usize = 5;

type Row = [f64; 4];

/// Each step has a pipeline: which corners it draws, how it colours them, and how that is laid on what is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    Lines,
    Dabs,
    Soft,
    BlurAcross,
    BlurDown,
    Ink(Lay),
}

/// What the steps need on the card. Pipelines are made the first time.
pub(crate) struct MarkPasses {
    module: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<Step, wgpu::RenderPipeline>,
    sheet_format: wgpu::TextureFormat,
}

impl Step {
    fn entries(self) -> (&'static str, &'static str) {
        match self {
            Self::Lines => ("line_corner", "line_cover"),
            Self::Dabs => ("dab_corner", "dab_cover"),
            Self::Soft => ("soft_corner", "soft_cover"),
            Self::BlurAcross => ("part_corner", "blur_across"),
            Self::BlurDown => ("part_corner", "blur_down"),
            Self::Ink(_) => ("ink_corner", "ink"),
        }
    }

    fn blend(self) -> Option<wgpu::BlendState> {
        use wgpu::{BlendComponent, BlendFactor as Factor, BlendOperation as Operation, BlendState};
        let both = |src_factor, dst_factor, operation| {
            let part = BlendComponent { src_factor, dst_factor, operation };
            Some(BlendState { color: part, alpha: part })
        };
        match self {
            Self::Lines => both(Factor::One, Factor::One, Operation::Add),
            // A sheet has one number for each texel, so the colour is the coverage.
            Self::Dabs => both(Factor::One, Factor::OneMinusSrc, Operation::Add),
            Self::Soft => both(Factor::One, Factor::One, Operation::Max),
            Self::BlurAcross | Self::BlurDown => None,
            Self::Ink(Lay::Over) => Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            Self::Ink(Lay::Erase) => both(Factor::Zero, Factor::OneMinusSrcAlpha, Operation::Add),
        }
    }

    /// Triangles one after the other, or four corners for each piece.
    fn topology(self) -> wgpu::PrimitiveTopology {
        match self {
            Self::Soft => wgpu::PrimitiveTopology::TriangleList,
            _ => wgpu::PrimitiveTopology::TriangleStrip,
        }
    }
}

impl MarkPasses {
    pub fn new(gpu: &Gpu) -> Self {
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("marks"),
            source: wgpu::ShaderSource::Wgsl(CODE.into()),
        });
        let layout = layout(&gpu.device);
        let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        // Sums of many small areas need all the digits there are. Every card for a PC has this; others get a hint of
        // noise at worst.
        let exact = gpu.device.features().contains(wgpu::Features::FLOAT32_BLENDABLE);
        let sheet_format = if exact { wgpu::TextureFormat::R32Float } else { wgpu::TextureFormat::R16Float };
        Self { module, layout, pipeline_layout, pipelines: HashMap::new(), sheet_format }
    }

    fn pipeline(&mut self, gpu: &Gpu, step: Step) -> wgpu::RenderPipeline {
        let made = self.pipelines.entry(step).or_insert_with(|| {
            let (corners, colour) = step.entries();
            let format = if matches!(step, Step::Ink(_)) { LIGHT } else { self.sheet_format };
            let target = wgpu::ColorTargetState { format, blend: step.blend(), write_mask: wgpu::ColorWrites::ALL };
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(colour),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.module,
                    entry_point: Some(corners),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.module,
                    entry_point: Some(colour),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                primitive: wgpu::PrimitiveState { topology: step.topology(), ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        made.clone()
    }
}

/// Marks that share a sheet, ready for the card.
#[derive(Debug)]
pub(crate) struct MarkSheet {
    size: [u32; 2],
    load: Load,
    /// Those that are laid on in the same way go together: how, and how many.
    lays: Vec<(Lay, u32)>,
}

impl MarkSheet {
    fn new(marks: &[Mark], sheet: &Sheet) -> Self {
        let same = marks.chunk_by(|a, b| a.lay == b.lay);
        let lays = same.filter_map(|same| Some((same.first()?.lay, same.len() as u32))).collect();
        Self { size: sheet.size, load: Load::new(marks, sheet), lays }
    }
}

impl Hash for MarkSheet {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Load { lines, dabs, soft, marks, stops, blurs } = &self.load;
        (self.size, &self.lays, blurs).hash(state);
        [lines, dabs, soft, marks, stops].into_iter().for_each(|rows| hash_rows(rows, state));
    }
}

/// The numbers of one sheet and what is on it.
#[derive(Debug, Default)]
struct Load {
    lines: Vec<Row>,
    dabs: Vec<Row>,
    soft: Vec<Row>,
    marks: Vec<Row>,
    stops: Vec<Row>,
    blurs: Vec<u32>,
}

impl Passes {
    /// Lays the marks onto `target`, which is as large as they were made for.
    pub fn lay_marks(&mut self, marks: &Marks, target: &Texture) {
        let rooms: Vec<_> = marks.all.iter().map(room).collect();
        for sheet in sheets(&rooms, self.gpu.longest_side()) {
            let on_it = marks.all.get(sheet.marks.clone()).unwrap_or_default();
            self.record(target, Recorded::Marks(MarkSheet::new(on_it, &sheet)), &[]);
        }
    }

    pub(crate) fn marks_on_card(&mut self, MarkSheet { size, load, lays }: &MarkSheet, target: &Room) {
        let format = self.marks.sheet_format;
        let covered = self.pool.take(&self.gpu, *size, format);
        let (lines, dabs) = ((load.lines.len() / 2) as u32, (load.dabs.len() / 3) as u32);
        let soft = (load.soft.len() / 2) as u32;
        let numbers = Numbers::new(&self.gpu, load);
        let steps = [
            (Step::Lines, &numbers.lines, 0..4, 0..lines),
            (Step::Dabs, &numbers.dabs, 0..4, 0..dabs),
            (Step::Soft, &numbers.soft, 0..soft, 0..u32::from(soft > 0)),
        ];
        self.fill_on_card(&covered, [0.0; 4]);
        for (step, pieces, corners, times) in steps {
            if !times.is_empty() {
                self.mark_step(step, (pieces, &numbers), None, &covered, &[(corners, times)]);
            }
        }
        if !load.blurs.is_empty() {
            let across = self.pool.take(&self.gpu, *size, format);
            let parts: Vec<_> = load.blurs.iter().map(|i| (0..4, *i..i + 1)).collect();
            self.mark_step(Step::BlurAcross, (&numbers.lines, &numbers), Some(&covered), &across, &parts);
            self.mark_step(Step::BlurDown, (&numbers.lines, &numbers), Some(&across), &covered, &parts);
        }
        let mut at = 0;
        for (lay, many) in lays {
            let parts = [(0..4, at..at + many)];
            self.mark_step(Step::Ink(*lay), (&numbers.lines, &numbers), Some(&covered), target, &parts);
            at += many;
        }
    }

    fn mark_step(
        &mut self,
        step: Step,
        (pieces, numbers): (&wgpu::Buffer, &Numbers),
        from: Option<&Room>,
        target: &Room,
        draws: &[(std::ops::Range<u32>, std::ops::Range<u32>)],
    ) {
        let pipeline = self.marks.pipeline(&self.gpu, step);
        let size = target.size().map(f64::from);
        let size = buffer(&self.gpu, &[[size[0], size[1], 0.0, 0.0]], wgpu::BufferUsages::UNIFORM);
        let buffers = [&size, pieces, &numbers.marks, &numbers.stops];
        let mut entries: Vec<_> = (0..)
            .zip(buffers)
            .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })
            .collect();
        let sheet = &from.unwrap_or(&self.empty).view;
        entries.push(wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(sheet) });
        let inputs = self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.marks.layout,
            entries: &entries,
        });
        let mut pass = self.pass(target, wgpu::LoadOp::Load);
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &inputs, &[]);
        for (corners, times) in draws {
            pass.draw(corners.clone(), times.clone());
        }
    }
}

struct Numbers {
    lines: wgpu::Buffer,
    dabs: wgpu::Buffer,
    soft: wgpu::Buffer,
    marks: wgpu::Buffer,
    stops: wgpu::Buffer,
}

impl Numbers {
    fn new(gpu: &Gpu, load: &Load) -> Self {
        let storage = |rows: &[Row]| buffer(gpu, rows, wgpu::BufferUsages::STORAGE);
        Self {
            lines: storage(&load.lines),
            dabs: storage(&load.dabs),
            soft: storage(&load.soft),
            marks: storage(&load.marks),
            stops: storage(&load.stops),
        }
    }
}

/// Never empty: the card does not take a buffer without room for one of what is in it.
fn buffer(gpu: &Gpu, rows: &[Row], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    let nothing = [[0.0; 4]; ROWS_OF_A_MARK];
    let contents = bytes_of(if rows.is_empty() { &nothing } else { rows });
    gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &contents, usage })
}

const ROWS_OF_A_MARK: usize = 11;

impl Load {
    fn new(marks: &[Mark], sheet: &Sheet) -> Self {
        let mut load = Self::default();
        for ((mark, corner), i) in marks.iter().zip(&sheet.corners).zip(0..) {
            let [x, y] = corner.map(f64::from);
            let [w, h] = room(mark).map(f64::from);
            let room = [x, y, x + w, y + h];
            match &mark.cover {
                Cover::Lines(lines) => {
                    // What lies below the room or beside it has nothing to give.
                    let counts = |l: &&[f64; 4]| {
                        let [ax, ay, bx, by] = **l;
                        ay.min(by) < h && ax.max(bx) > 0.0 && ax.min(bx) < w
                    };
                    for [ax, ay, bx, by] in lines.iter().filter(counts) {
                        load.lines.extend([[ax + x, ay + y, bx + x, by + y], room]);
                    }
                }
                Cover::Dabs(dabs, flow) => {
                    for [ax, ay, from, to] in dabs {
                        load.dabs.extend([[ax + x, ay + y, *from, *to], room, [*flow, 0.0, 0.0, 0.0]]);
                    }
                }
                Cover::Soft(corners) => {
                    for [ax, ay, faded] in corners {
                        load.soft.extend([[ax + x, ay + y, *faded, 0.0], room]);
                    }
                }
                Cover::All => {}
            }
            if mark.blur > 0.0 {
                load.blurs.push(i);
            }
            load.mark(mark, room);
        }
        load
    }

    fn mark(&mut self, mark: &Mark, room: Row) {
        let first = self.stops.len() / 2;
        let (kind, color, radius, stops): (_, _, _, &[InkStop]) = match &mark.ink {
            Ink::Color(color) => (0.0, to_light(*color), 0.0, &[]),
            Ink::Linear { from, to, stops } => (1.0, [from[0], from[1], to[0], to[1]], 0.0, stops),
            Ink::Radial { center, radius, stops } => (2.0, [center[0], center[1], 0.0, 0.0], *radius, stops),
        };
        for stop in stops {
            self.stops.extend([[stop.at, 0.0, 0.0, 0.0], stop.color]);
        }
        // A gradient without stops has no colour at all.
        let opacity = if kind > 0.0 && stops.is_empty() { 0.0 } else { mark.opacity };
        let (place, detail) = (mark.place, mark.detail);
        let corner = place.origin() - mark.room.origin();
        let covered = f64::from(u8::from(!matches!(mark.cover, Cover::All)));
        let [ink_x, ink_y] = rows(&mark.to_ink);
        let (clip, to_clip) = mark.clip.unwrap_or((Rect::ZERO, Affine::IDENTITY));
        let [clip_x, clip_y] = rows(&to_clip);
        let is_cut = f64::from(u8::from(mark.clip.is_some()));
        let made: [Row; ROWS_OF_A_MARK] = [
            [place.x0, place.y0, place.width(), place.height()],
            [room[0] + corner.x * detail, room[1] + corner.y * detail, detail, covered],
            [ink_x[0], ink_x[1], ink_x[2], kind],
            [ink_y[0], ink_y[1], ink_y[2], opacity],
            color,
            [radius, first as f64, stops.len() as f64, is_cut],
            [clip.x0, clip.y0, clip.x1, clip.y1],
            [clip_x[0], clip_x[1], clip_x[2], 0.0],
            [clip_y[0], clip_y[1], clip_y[2], 0.0],
            room,
            [mark.blur, 0.0, 0.0, 0.0],
        ];
        self.marks.extend(made);
    }
}

fn rows(m: &Affine) -> [[f64; 3]; 2] {
    let [a, b, c, d, e, f] = m.as_coeffs();
    [[a, c, e], [b, d, f]]
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    let numbers = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let storage = numbers(wgpu::BufferBindingType::Storage { read_only: true });
    let sheet = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let entries: [_; ENTRIES] = [
        entry(0, numbers(wgpu::BufferBindingType::Uniform)),
        entry(1, storage),
        entry(2, storage),
        entry(3, storage),
        entry(4, sheet),
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
}
