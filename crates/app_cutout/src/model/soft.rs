//! The edge of things that are not people, with ViTMatte: one picture at a time, only where it is not sure.

use super::net::{Block, Net, Runtime};
use crate::fault::CutoutFault;
use crate::pixels::{Photo, Plane};
use std::path::Path;

/// It always sees a square of this size.
const SIDE: usize = 1024;

pub(crate) struct Soft {
    net: Net,
}

impl Soft {
    pub fn load(runtime: &Runtime, folder: &Path) -> Result<Self, CutoutFault> {
        Ok(Self { net: runtime.load_mended(&folder.join("vitmatte_s.onnx"))? })
    }

    /// `known` is 1 where it is in, 0 where it is out, and between where it must find out.
    pub fn edge(&mut self, photo: &Photo, known: &Plane) -> Result<Plane, CutoutFault> {
        let Some((corner, side)) = window(known) else { return Ok(known.clone()) };
        let near = photo.cut(corner, [side, side]);
        let mut list = near.listed([SIDE, SIDE], [0.5; 3], [0.5; 3]);
        let sort = |v: f32| {
            if v >= 0.999 {
                1.0
            } else if v <= 0.001 {
                0.0
            } else {
                0.5
            }
        };
        list.extend(known.cut(corner, [side, side]).resized([SIDE, SIDE]).data.into_iter().map(sort));
        let given = Block::new([1, 4, SIDE, SIDE], list);
        let [found] = self.net.run(&[("pixel_values", (&given).into())], ["alphas"])?;
        let found = Plane::new([SIDE, SIDE], found.data).resized([side, side]);
        let mut out = known.clone();
        for (y, row) in found.data.chunks_exact(side).enumerate() {
            for (x, value) in row.iter().enumerate() {
                let at = [corner[0] + x as i64, corner[1] + y as i64].map(usize::try_from);
                let [Ok(x), Ok(y)] = at else { continue };
                if x < out.size[0] && y < out.size[1] {
                    let slot = &mut out.data[y * known.size[0] + x];
                    if sort(*slot) == 0.5 {
                        *slot = value.clamp(0.0, 1.0);
                    }
                }
            }
        }
        Ok(out)
    }
}

/// A square around all that is not out, with some room. Its size goes in steps, so it does not breathe with the thing.
fn window(known: &Plane) -> Option<([i64; 2], usize)> {
    const STEP: usize = 64;
    let (low, size) = known.bounds(|v| v > 0.001)?;
    let side = (size[0].max(size[1]) + STEP).next_multiple_of(STEP);
    let corner = std::array::from_fn(|n| low[n] as i64 + size[n] as i64 / 2 - side as i64 / 2);
    Some((corner, side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_holds_the_whole_thing() {
        let mut known = Plane::even([640, 320], 0.0);
        known.data[320 * 200] = 1.0;
        known.data[640 * 100 + 300] = 0.5;
        let (corner, side) = window(&known).unwrap();
        assert!(corner[0] <= 0 && corner[1] <= 100 && corner[0] + side as i64 > 300);
        assert_eq!(side % 64, 0);
        assert_eq!(window(&Plane::even([64, 64], 0.0)), None);
    }
}
