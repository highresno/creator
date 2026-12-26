//! What is kept of each frame: how much of each pixel is in.

use crate::pixels::Plane;
use app_render::Cover;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};

/// No side is longer than this.
const LARGEST: u32 = 1 << 14;

pub(crate) fn to_bytes(plane: &Plane) -> std::io::Result<Vec<u8>> {
    let alpha: Vec<u8> = plane.data.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
    let mut out: Vec<u8> = plane.size.iter().flat_map(|n| (*n as u32).to_le_bytes()).collect();
    let mut packed = ZlibEncoder::new(&mut out, Compression::fast());
    packed.write_all(&alpha)?;
    packed.finish()?;
    Ok(out)
}

/// `None` = it is broken.
pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Cover> {
    let (width, rest) = bytes.split_first_chunk::<4>()?;
    let (height, rest) = rest.split_first_chunk::<4>()?;
    let size = [width, height].map(|n| u32::from_le_bytes(*n));
    if size.iter().any(|n| !(1..=LARGEST).contains(n)) {
        return None;
    }
    let count = size.map(|n| n as usize).iter().product();
    let mut alpha = Vec::with_capacity(count);
    ZlibDecoder::new(rest).take(count as u64 + 1).read_to_end(&mut alpha).ok()?;
    (alpha.len() == count).then_some(Cover { size, alpha })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_is_the_same_after_it_was_put_away() {
        let plane = Plane::new([3, 2], vec![0.0, 0.2, 0.4, 0.6, 1.0, 2.0]);
        let bytes = to_bytes(&plane).unwrap();
        assert_eq!(from_bytes(&bytes), Some(Cover { size: [3, 2], alpha: vec![0, 51, 102, 153, 255, 255] }));
        assert_eq!(from_bytes(&bytes[..bytes.len() - 6]), None);
        assert_eq!(from_bytes(&[]), None);
    }
}
