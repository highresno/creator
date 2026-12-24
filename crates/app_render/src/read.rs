use crate::pool::{LIGHT, Texture};
use crate::{RenderError, Renderer};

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
        let rgba = if texture.texture.format() == LIGHT {
            bytes.as_chunks::<2>().0.iter().map(|b| half(u16::from_le_bytes(*b))).collect()
        } else {
            bytes.iter().map(|b| f32::from(*b) / 255.0).collect()
        };
        Ok(Pixels { size: texture.size(), rgba })
    }

    /// The numbers as they are on the card, row after row.
    pub(crate) fn bytes(&mut self, texture: &Texture) -> Result<Vec<u8>, RenderError> {
        let card = |e: &dyn std::fmt::Display| RenderError::Card(e.to_string());
        let [width, height] = texture.size();
        let line = width * texture.texture.format().block_copy_size(None).unwrap_or(4);
        let row = line.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let gpu = self.passes.gpu.clone();
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        self.passes.encoder().copy_texture_to_buffer(
            texture.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.passes.send();
        let (done, wait) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            let _ = done.send(result);
        });
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).map_err(|e| card(&e))?;
        wait.recv().map_err(|e| card(&e))?.map_err(|e| card(&e))?;
        let bytes = buffer.slice(..).get_mapped_range().map_err(|e| card(&e))?;
        let mut all = Vec::with_capacity(line as usize * height as usize);
        bytes.chunks(row as usize).filter_map(|r| r.get(..line as usize)).for_each(|r| all.extend_from_slice(r));
        Ok(all)
    }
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
