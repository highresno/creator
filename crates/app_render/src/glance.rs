use crate::recorded::Texture;
use crate::{Gpu, Pixels};
use std::sync::mpsc::{Receiver, channel};

/// A few pixels of a finished picture on their way back from the card. Nobody waits: ask now and then.
pub struct Reading {
    /// The place that was asked for, 0 to 1 both ways.
    pub at: [f64; 2],
    side: u32,
    /// The part of the square that is inside the picture: its corner in the square, and its size.
    part: [u32; 4],
    buffer: wgpu::Buffer,
    answer: Receiver<bool>,
}

const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

impl Reading {
    /// A square with `side` pixels each way around `at`. Only for a picture that is ready for the screen.
    pub fn start(gpu: &Gpu, picture: &Texture, at: [f64; 2], side: u32) -> Self {
        let side = side.min(ROW / 4);
        let half = i64::from(side / 2);
        let size = picture.size();
        // Along one side: where the square begins in the picture, how much of it lies outside, how much is left.
        let along = |axis: usize| {
            let whole = i64::from(size[axis]);
            let middle = ((at[axis].clamp(0.0, 1.0) * whole as f64) as i64).min(whole - 1);
            let first = (middle - half).max(0);
            let last = (middle - half + i64::from(side)).min(whole);
            [first, first - (middle - half), last - first].map(|n| u32::try_from(n).unwrap_or(0))
        };
        let ([x, left, width], [y, top, height]) = (along(0), along(1));
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(ROW) * u64::from(side),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let (done, answer) = channel();
        if let Some(room) = picture.room().filter(|_| !picture.is_light()) {
            let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let from =
                wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z: 0 }, ..room.texture.as_image_copy() };
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ROW), rows_per_image: None };
            let area = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            encoder.copy_texture_to_buffer(from, wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, area);
            gpu.queue.submit([encoder.finish()]);
            buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                let _ = done.send(result.is_ok());
            });
        }
        Self { at, side, part: [left, top, width, height], buffer, answer }
    }

    /// `None` = not here yet. `Some(None)` = it went wrong. What is outside the picture has no colour and no alpha.
    pub fn done(&self) -> Option<Option<Pixels>> {
        match self.answer.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Ok(true) => {}
            _ => return Some(None),
        }
        let Ok(bytes) = self.buffer.slice(..).get_mapped_range() else { return Some(None) };
        let [left, top, width, height] = self.part;
        let pixel = |x: u32, y: u32| {
            let inside = (left..left + width).contains(&x) && (top..top + height).contains(&y);
            let start = if inside { ((y - top) * ROW + (x - left) * 4) as usize } else { usize::MAX - 4 };
            std::array::from_fn::<f32, 4, _>(|i| bytes.get(start + i).map_or(0.0, |b| f32::from(*b) / 255.0))
        };
        let all = (0..self.side).flat_map(|y| (0..self.side).map(move |x| (x, y)));
        let rgba = all.flat_map(|(x, y)| pixel(x, y)).collect();
        Some(Some(Pixels { size: [self.side; 2], rgba }))
    }
}
