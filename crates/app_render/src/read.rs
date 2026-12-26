use crate::passes::Passes;
use crate::pool::LIGHT;
use crate::recorded::Texture;
use crate::{RenderError, Renderer};
use std::sync::mpsc::{Receiver, channel};

/// A picture back from the card, row by row, four numbers for each pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Pixels {
    pub size: [u32; 2],
    pub rgba: Vec<f32>,
}

impl Pixels {
    pub fn at(&self, x: u32, y: u32) -> [f32; 4] {
        let start = (y as usize * self.size[0] as usize + x as usize) * 4;
        std::array::from_fn(|i| self.rgba.get(start + i).copied().unwrap_or(f32::NAN))
    }
}

impl Renderer {
    /// Waits for the card. For the export, small pictures and tests; never on the window's thread.
    pub fn read(&mut self, texture: &Texture) -> Result<Pixels, RenderError> {
        let bytes = self.bytes(texture)?;
        let rgba = if texture.is_light() {
            bytes.as_chunks::<2>().0.iter().map(|b| half(u16::from_le_bytes(*b))).collect()
        } else {
            bytes.iter().map(|b| f32::from(*b) / 255.0).collect()
        };
        Ok(Pixels { size: texture.size(), rgba })
    }

    /// The numbers as they are on the card, row after row.
    pub(crate) fn bytes(&mut self, texture: &Texture) -> Result<Vec<u8>, RenderError> {
        let back = self.send_back(texture)?;
        let mut all = Vec::with_capacity(back.line * back.size[1] as usize);
        self.take(back, |row| all.extend_from_slice(row))?;
        Ok(all)
    }

    /// Sends it on its way. The next picture can be drawn before this one is taken.
    pub(crate) fn send_back(&mut self, texture: &Texture) -> Result<Back, RenderError> {
        let room = match texture.room() {
            Some(room) => room,
            None => self.passes.watched(|passes| Ok(passes.made(texture)))?,
        };
        let size @ [width, height] = room.size();
        let line = width * room.texture.format().block_copy_size(None).unwrap_or(4);
        let row = line.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let bytes = u64::from(row) * u64::from(height);
        let used = self.used.iter().position(|b| b.size() == bytes).map(|at| self.used.swap_remove(at));
        let buffer = used.unwrap_or_else(|| {
            self.passes.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        self.passes.encoder().copy_texture_to_buffer(
            room.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.passes.send();
        let answer = asked(&buffer);
        Ok(Back { size, line: line as usize, row: row as usize, buffer, answer })
    }

    /// Waits for a picture that is on its way, and hands over its rows from the top.
    pub(crate) fn take(&mut self, back: Back, mut each: impl FnMut(&[u8])) -> Result<(), RenderError> {
        let card = |e: &dyn std::fmt::Display| RenderError::Card(e.to_string());
        let Back { line, row, buffer, answer, .. } = back;
        self.passes.gpu.answer(&answer).ok_or(RenderError::Card("it does not answer".into()))?.map_err(|e| card(&e))?;
        {
            let bytes = buffer.slice(..).get_mapped_range().map_err(|e| card(&e))?;
            bytes.chunks(row).filter_map(|r| r.get(..line)).for_each(&mut each);
        }
        buffer.unmap();
        self.used.truncate(BUFFERS - 1);
        self.used.insert(0, buffer);
        Ok(())
    }
}

impl Passes {
    /// The numbers in a small picture, right in the middle of making another one. It waits for the card, so ask only for
    /// what is kept then. `None` = the card does not answer.
    pub(crate) fn numbers(&mut self, texture: &Texture) -> Option<Pixels> {
        let room = self.made(texture);
        let size @ [width, height] = room.size();
        let line = width * LIGHT.block_copy_size(None).unwrap_or(8);
        let row = line.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        self.encoder().copy_texture_to_buffer(
            room.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.submit();
        self.gpu.answer(&asked(&buffer))?.ok()?;
        let bytes = buffer.slice(..).get_mapped_range().ok()?;
        let rows = bytes.chunks(row as usize).filter_map(|r| r.get(..line as usize));
        let rgba = rows.flat_map(|r| r.as_chunks::<2>().0).map(|b| half(u16::from_le_bytes(*b))).collect();
        Some(Pixels { size, rgba })
    }
}

/// So many are kept to be used again: an export has two pictures on their way at once.
const BUFFERS: usize = 2;

/// A picture on its way back from the card.
pub(crate) struct Back {
    pub size: [u32; 2],
    /// The bytes of a row, and how far it is from one row to the next.
    line: usize,
    row: usize,
    buffer: wgpu::Buffer,
    answer: Receiver<Result<(), wgpu::BufferAsyncError>>,
}

/// Asks for what is in a buffer. The answer comes when the card has filled it.
pub(crate) fn asked(buffer: &wgpu::Buffer) -> Receiver<Result<(), wgpu::BufferAsyncError>> {
    let (done, answer) = channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
        let _ = done.send(result);
    });
    answer
}

/// 16 bit float to 32 bit.
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let (exponent, part) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023) / 1024.0);
    sign * match exponent {
        0 => part * 2f32.powi(-14),
        31 if part == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + part) * 2f32.powi(exponent - 15),
    }
}

/// And back, to the nearest. Too large becomes the largest there is.
pub(crate) fn to_half(value: f32) -> u16 {
    let sign = if value.is_sign_negative() { 0x8000 } else { 0 };
    let size = value.abs().min(65504.0);
    let bits = if size < 2f32.powi(-14) {
        (size * 2f32.powi(24)).round() as u16
    } else {
        let exponent = size.log2().floor();
        ((exponent as i32 + 14) as u16 * 1024) + (size / exponent.exp2() * 1024.0).round() as u16
    };
    sign | bits
}

#[cfg(test)]
mod tests {
    #[test]
    fn half_floats_are_read_right() {
        let all = [0x3c00, 0xc000, 0x3800, 0x0001, 0x7bff].map(super::half);
        assert_eq!(all, [1.0, -2.0, 0.5, 2f32.powi(-24), 65504.0]);
        for bits in (0..=0x7bff_u16).chain(0x8001..=0xfbff) {
            assert_eq!(super::to_half(super::half(bits)), bits);
        }
    }
}
