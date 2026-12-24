//! From the file the 3D program wrote to a picture the engine takes.

use app_media::{Coding, Layout, Picture};
use app_project::ScenePass;
use exr::block::reader::{ChunksReader, Reader};
use exr::error::Error;
use exr::meta::MetaData;
use exr::meta::attribute::SampleType;
use half::f16;
use half::slice::HalfFloatSliceExt;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

#[derive(Debug)]
pub(crate) enum ReadFault {
    /// The file is fine, but was made without this pass.
    NoPass,
    Broken(String),
}

/// How the parts of the file are called there: the view layer, a point, and one of these. What the compositor of the
/// scene made of it goes before the bare picture.
fn endings(pass: ScenePass) -> &'static [&'static str] {
    match pass {
        ScenePass::Picture => &["Composite.Combined", ".Combined"],
        ScenePass::Depth => &[".Depth"],
        ScenePass::Mist => &[".Mist"],
        ScenePass::Normal => &[".Normal"],
        ScenePass::SurfaceColor => &[".Diffuse Color", ".DiffCol"],
        ScenePass::Glow => &[".Emission", ".Emit"],
        ScenePass::Occlusion => &[".Ambient Occlusion", ".AO"],
        ScenePass::Background => &[".Environment", ".Env"],
    }
}

pub(crate) fn read_picture(path: &Path, pass: ScenePass) -> Result<Picture, ReadFault> {
    let broken = |e: Error| ReadFault::Broken(format!("{}: {e}", path.display()));
    let head = MetaData::read_from_file(path, false).map_err(broken)?;
    let names = head.headers.iter().map(|h| h.own_attributes.layer_name.as_ref().map(ToString::to_string));
    let names: Vec<String> = names.map(Option::unwrap_or_default).collect();
    let place = endings(pass).iter().find_map(|end| names.iter().position(|n| n.ends_with(end)));
    let place = place.ok_or(ReadFault::NoPass)?;

    let Planes { size, all } = planes(path, place).map_err(broken)?;
    let mut all: HashMap<char, Vec<f16>> = all;
    // Colours are called R, G, B, directions X, Y, Z, and a pass of one number Z or V, or whatever that version says.
    let direction = all.contains_key(&'X');
    let mut take = |name: char| all.remove(&name);
    let alpha = take('A').filter(|_| pass == ScenePass::Picture);
    let (first, second, third) =
        if direction { (take('X'), take('Y'), take('Z')) } else { (take('R'), take('G'), take('B')) };
    let first = first.or_else(|| all.into_values().next()).ok_or(ReadFault::NoPass)?;

    let mut bytes = vec![0_u8; size[0] * size[1] * 8];
    let rows = bytes.par_chunks_mut((size[0] * 8).max(1)).enumerate();
    rows.for_each(|(y, row)| {
        let from = y * size[0];
        for (x, pixel) in row.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let at = |plane: &Option<Vec<f16>>| plane.as_ref().and_then(|p| p.get(from + x)).copied();
            let r = first.get(from + x).copied().unwrap_or_default();
            let (g, b) = (at(&second).unwrap_or(r), at(&third).unwrap_or(r));
            let out = straight([r, g, b], at(&alpha).unwrap_or(f16::ONE));
            pixel.as_chunks_mut::<2>().0.iter_mut().zip(out).for_each(|(p, v)| *p = v.to_le_bytes());
        }
    });
    let size = size.map(|n| u32::try_from(n).unwrap_or(0));
    Picture::from_planes(size, Layout::RgbaF16, Coding::default(), vec![bytes])
        .ok_or_else(|| ReadFault::Broken(path.display().to_string()))
}

struct Planes {
    size: [usize; 2],
    /// By the last letter of their name.
    all: HashMap<char, Vec<f16>>,
}

/// Only the wanted part is taken off the disk and unpacked.
fn planes(path: &Path, place: usize) -> Result<Planes, Error> {
    let file = Reader::read_from_buffered(BufReader::new(File::open(path)?), false)?;
    let header = file.headers().get(place).ok_or(invalid("part"))?.clone();
    let size = [header.layer_size.0, header.layer_size.1];
    if size.iter().any(|n| *n > MOST_PIXELS) {
        return Err(invalid("size"));
    }
    let names = header.channels.list.iter().map(|c| c.name.to_string().chars().last().unwrap_or('V'));
    let mut planes: Vec<(char, Vec<f16>)> = names.map(|n| (n, vec![f16::ZERO; size[0] * size[1]])).collect();
    let chunks = file.filter_chunks(false, |_, _, block| block.layer == place)?;
    chunks.decompress_parallel(false, |_, block| {
        for line in block.lines(&header.channels) {
            let (at, count) = (line.location, line.location.sample_count);
            let from = at.position.1 * size[0] + at.position.0;
            let plane = planes.get_mut(at.channel).and_then(|(_, p)| p.get_mut(from..from + count));
            let kind = header.channels.list.get(at.channel).map(|c| c.sample_type);
            let (Some(out), Some(kind)) = (plane, kind) else { return Err(invalid("line")) };
            // Unpacked numbers are in the order of this computer.
            match kind {
                SampleType::F16 => {
                    let numbers = line.value.as_chunks::<2>().0;
                    out.iter_mut().zip(numbers).for_each(|(o, v)| *o = f16::from_ne_bytes(*v));
                }
                SampleType::F32 => {
                    // More than 16 bits can hold (the sky is infinitely far away) becomes the most they can.
                    let limit = f16::MAX.to_f32();
                    let numbers = line.value.as_chunks::<4>().0.iter().map(|v| f32::from_ne_bytes(*v));
                    let numbers: Vec<f32> = numbers.map(|v| v.clamp(-limit, limit)).collect();
                    let count = numbers.len().min(out.len());
                    if let (Some(out), Some(numbers)) = (out.get_mut(..count), numbers.get(..count)) {
                        out.convert_from_f32_slice(numbers);
                    }
                }
                SampleType::U32 => return Err(invalid("whole numbers")),
            }
        }
        Ok(())
    })?;
    Ok(Planes { size, all: planes.into_iter().collect() })
}

/// A longer side is a fault in the file.
const MOST_PIXELS: usize = 32_768;

/// So much brighter than its alpha a colour may be. Beyond it 16 bits would soon be full.
const MOST: f32 = 1024.0;

/// The program multiplies the colour with alpha, our pictures do not. Light that covers nothing (a glow, fire) has no
/// alpha to divide by: it gets the least that keeps its light, so it still adds up as it should.
fn straight(color: [f16; 3], alpha: f16) -> [f16; 4] {
    let [r, g, b] = color;
    if alpha == f16::ONE {
        return [r, g, b, alpha];
    }
    let light = color.map(f16::to_f32);
    let most = light.iter().fold(0.0_f32, |a, b| a.max(b.abs()));
    let alpha = alpha.to_f32().clamp(0.0, 1.0).max((most / MOST).min(1.0));
    if alpha <= 0.0 {
        return [f16::ZERO; 4];
    }
    let [r, g, b] = light.map(|v| f16::from_f32(v / alpha));
    [r, g, b, f16::from_f32(alpha)]
}

fn invalid(what: &'static str) -> Error {
    Error::Invalid(what.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(color: [f32; 3], alpha: f32) -> [f32; 4] {
        straight(color.map(f16::from_f32), f16::from_f32(alpha)).map(f16::to_f32)
    }

    #[test]
    fn colours_stand_alone_and_light_without_alpha_stays() {
        assert_eq!(seen([0.25, 0.5, 0.125], 0.5), [0.5, 1.0, 0.25, 0.5]);
        assert_eq!(seen([4.0, 0.5, 0.0], 1.0), [4.0, 0.5, 0.0, 1.0]);
        assert_eq!(seen([0.0; 3], 0.0), [0.0; 4]);
        let [r, g, _, alpha] = seen([2.0, 1.0, 0.0], 0.0);
        assert!(alpha < 0.002, "it covers next to nothing");
        assert!((r * alpha - 2.0).abs() < 0.01 && (g * alpha - 1.0).abs() < 0.01, "and gives all its light");
    }
}
