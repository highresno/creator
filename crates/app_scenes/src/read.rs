//! From the file the 3D program wrote to a picture the engine takes.

use app_media::{Coding, Layout, Picture, straight};
use app_project::ScenePass;
use exr::block::reader::{ChunksReader, Reader};
use exr::error::Error;
use exr::meta::MetaData;
use exr::meta::attribute::SampleType;
use half::f16;
use half::slice::HalfFloatSliceExt;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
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

/// Which part of the file it is.
fn place_of(head: &MetaData, pass: ScenePass) -> Option<usize> {
    let names = head.headers.iter().map(|h| h.own_attributes.layer_name.as_ref().map(ToString::to_string));
    let names: Vec<String> = names.map(Option::unwrap_or_default).collect();
    endings(pass).iter().find_map(|end| names.iter().position(|n| n.ends_with(end)))
}

/// Whether the file has all these, by what stands at its beginning.
pub(crate) fn holds(path: &Path, passes: &BTreeSet<ScenePass>) -> bool {
    MetaData::read_from_file(path, false).is_ok_and(|head| passes.iter().all(|p| place_of(&head, *p).is_some()))
}

pub(crate) fn read_picture(path: &Path, pass: ScenePass) -> Result<Picture, ReadFault> {
    let broken = |e: Error| ReadFault::Broken(format!("{}: {e}", path.display()));
    let head = MetaData::read_from_file(path, false).map_err(broken)?;
    let place = place_of(&head, pass).ok_or(ReadFault::NoPass)?;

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
            let out = straight([r, g, b, at(&alpha).unwrap_or(f16::ONE)].map(f16::to_f32)).map(f16::from_f32);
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

fn invalid(what: &'static str) -> Error {
    Error::Invalid(what.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use exr::prelude::*;

    #[test]
    fn a_file_says_which_passes_it_has() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("1.exr");
        let part = |name: &str| {
            let channels = SpecificChannels::rgb(|_: Vec2<usize>| (1.0_f32, 0.5_f32, 0.0_f32));
            Layer::new((4, 4), LayerAttributes::named(name), Encoding::FAST_LOSSLESS, channels)
        };
        Image::from_layer(part("ViewLayer.Combined")).write().to_file(&path).unwrap();
        assert!(holds(&path, &[ScenePass::Picture].into()));
        assert!(!holds(&path, &[ScenePass::Picture, ScenePass::Depth].into()));
        assert!(!holds(&folder.path().join("2.exr"), &[].into()));
    }
}
