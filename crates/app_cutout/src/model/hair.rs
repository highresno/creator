//! The edge of people: hair and what moves fast, with MatAnyone 2. It remembers what it has seen, so the edge does not
//! flicker. Its licence is for private use only (docs/licences.md).

use super::net::{Block, Net, Runtime};
use crate::fault::CutoutFault;
use crate::pixels::{Photo, Plane};
use std::collections::VecDeque;
use std::path::Path;

/// A picture is remembered each time so many have passed.
const EVERY: usize = 5;
/// So many of them, beside the first one.
const MEMORIES: usize = 4;
/// The first picture is looked at so many times before it is trusted.
const WARM: usize = 11;
/// So many places are asked about at once, however large the picture is. The same number each time, so the card does not
/// have to learn a new size.
const BAND: usize = 2048;

const KEYS: usize = 64;
const VALUES: usize = 256;

pub(crate) struct Hair {
    look: Net,
    keep: Net,
    match_up: Net,
    read: Net,
    draw: Net,
}

/// What it remembers on its way.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Strand {
    size: [usize; 2],
    /// Pictures since the last one that was remembered.
    since: usize,
    first: Memory,
    recent: VecDeque<Memory>,
    sensory: Block,
    object: Block,
    last_value: Block,
    last_look: Block,
    last_mask: Block,
}

#[derive(Debug, Clone, PartialEq)]
struct Memory {
    key: Vec<f32>,
    shrink: Vec<f32>,
    value: Vec<f32>,
}

/// What it saw in a picture.
struct Sight {
    image: Block,
    layers: [Block; 4],
    look: Block,
    key: Block,
    shrink: Block,
    select: Block,
}

impl Hair {
    pub fn load(runtime: &Runtime, folder: &Path) -> Result<Self, CutoutFault> {
        let load = |name: &str| runtime.load(&folder.join(name));
        Ok(Self {
            look: load("ma2_encode.onnx")?,
            keep: load("ma2_mask_encode.onnx")?,
            match_up: load("ma2_affinity.onnx")?,
            read: load("ma2_read_tail.onnx")?,
            draw: load("ma2_decode.onnx")?,
        })
    }

    /// Begins from a mask that is known. Gives the edge in this picture.
    pub fn begin(&mut self, photo: &Photo, mask: &Plane) -> Result<(Strand, Plane), CutoutFault> {
        let sight = self.see(photo)?;
        let [width, height] = photo.size;
        let none = Block::zeros([1, 1, VALUES, height / 16, width / 16]);
        let mask = Block::new([1, 1, height, width], mask.data.clone());
        let [last_value, sensory, object] = self.memorize(&sight, &none, &mask)?;
        let first = sight.memory(&last_value);
        let last_look = sight.look.clone();
        let mut strand = Strand {
            size: photo.size,
            since: 0,
            first,
            recent: VecDeque::new(),
            sensory,
            object,
            last_value,
            last_look,
            last_mask: mask,
        };
        for _ in 0..WARM {
            let seen = strand.last_value.clone();
            strand.last_look = sight.look.clone();
            self.draw(&mut strand, &sight, &seen)?;
            let [value, sensory, object] = self.memorize(&sight, &strand.sensory, &strand.last_mask)?;
            strand.first = sight.memory(&value);
            (strand.last_value, strand.sensory, strand.object) = (value, sensory, object);
        }
        let edge = strand.edge();
        Ok((strand, edge))
    }

    /// The picture after the last one.
    pub fn next(&mut self, strand: &mut Strand, photo: &Photo) -> Result<Plane, CutoutFault> {
        let sight = self.see(photo)?;
        let seen = self.recall(strand, &sight)?;
        self.draw(strand, &sight, &seen)?;
        strand.last_look = sight.look.clone();
        strand.since += 1;
        let [value, sensory, object] = self.memorize(&sight, &strand.sensory, &strand.last_mask)?;
        if strand.since >= EVERY {
            strand.since = 0;
            strand.recent.push_back(sight.memory(&value));
            if strand.recent.len() > MEMORIES {
                strand.recent.pop_front();
            }
            strand.sensory = sensory;
            strand.object.data.iter_mut().zip(&object.data).for_each(|(sum, new)| *sum += new);
        }
        strand.last_value = value;
        Ok(strand.edge())
    }

    fn see(&mut self, photo: &Photo) -> Result<Sight, CutoutFault> {
        let [width, height] = photo.size;
        let image = Block::new([1, 3, height, width], photo.listed(photo.size, [0.0; 3], [1.0; 3]));
        let wanted = ["f8", "f4", "f2", "f1", "pix_feat", "key", "shrinkage", "selection"];
        let [f8, f4, f2, f1, look, key, shrink, select] = self.look.run(&[("image", (&image).into())], wanted)?;
        Ok(Sight { image, layers: [f8, f4, f2, f1], look, key, shrink, select })
    }

    fn memorize(&mut self, sight: &Sight, sensory: &Block, mask: &Block) -> Result<[Block; 3], CutoutFault> {
        let given = [
            ("image", (&sight.image).into()),
            ("pix_feat", (&sight.look).into()),
            ("sensory", sensory.into()),
            ("mask", mask.into()),
        ];
        self.keep.run(&given, ["msk_value", "new_sensory", "obj_summary"])
    }

    /// What the pictures it remembers say about this one.
    fn recall(&mut self, strand: &Strand, sight: &Sight) -> Result<Block, CutoutFault> {
        let places = sight.shrink.data.len();
        let memories = || std::iter::once(&strand.first).chain(&strand.recent);
        let count = memories().count() * places;
        // One channel after the other, and in each the pictures after one another.
        let join = |channels: usize, of: fn(&Memory) -> &Vec<f32>| {
            let mut data = Vec::with_capacity(channels * count);
            for channel in 0..channels {
                memories().for_each(|m| data.extend_from_slice(&of(m)[channel * places..(channel + 1) * places]));
            }
            Block::new([1, channels, count], data)
        };
        let (key, shrink, value) = (join(KEYS, |m| &m.key), join(1, |m| &m.shrink), join(VALUES, |m| &m.value));
        let mut seen = vec![0.0; VALUES * places];
        for first in (0..places).step_by(BAND) {
            let part = |of: &Block| {
                let rows = of.data.chunks_exact(places);
                let data = rows.flat_map(|row| (first..first + BAND).map(|at| row[at.min(places - 1)])).collect();
                Block::new([1, KEYS, BAND], data)
            };
            let (query, select) = (part(&sight.key), part(&sight.select));
            let given = [
                ("query_key", (&query).into()),
                ("query_selection", (&select).into()),
                ("mem_key", (&key).into()),
                ("mem_shrinkage", (&shrink).into()),
                ("mem_value", (&value).into()),
            ];
            let [found] = self.match_up.run(&given, ["readout"])?;
            for (to, from) in seen.chunks_exact_mut(places).zip(found.data.as_chunks::<BAND>().0) {
                to[first..].iter_mut().zip(from).for_each(|(to, from)| *to = *from);
            }
        }
        Ok(Block::new(strand.last_value.shape.clone(), seen))
    }

    fn draw(&mut self, strand: &mut Strand, sight: &Sight, seen: &Block) -> Result<(), CutoutFault> {
        let object = Block::new([1, 1, 1, 16, 257], strand.object.data.clone());
        let given = [
            ("visual_readout", seen.into()),
            ("last_msk_value", (&strand.last_value).into()),
            ("pix_feat", (&sight.look).into()),
            ("last_pix_feat", (&strand.last_look).into()),
            ("last_mask", (&strand.last_mask).into()),
            ("sensory", (&strand.sensory).into()),
            ("obj_mem", (&object).into()),
        ];
        let [readout] = self.read.run(&given, ["readout"])?;
        let [f8, f4, f2, f1] = &sight.layers;
        let given = [
            ("f8", f8.into()),
            ("f4", f4.into()),
            ("f2", f2.into()),
            ("f1", f1.into()),
            ("readout", (&readout).into()),
            ("sensory", (&strand.sensory).into()),
        ];
        let [sensory, edge] = self.draw.run(&given, ["new_sensory", "alpha"])?;
        (strand.sensory, strand.last_mask) = (sensory, edge);
        Ok(())
    }
}

impl Sight {
    fn memory(&self, value: &Block) -> Memory {
        Memory { key: self.key.data.clone(), shrink: self.shrink.data.clone(), value: value.data.clone() }
    }
}

impl Strand {
    fn edge(&self) -> Plane {
        Plane::new(self.size, self.last_mask.data.iter().map(|v| v.clamp(0.0, 1.0)).collect())
    }

    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    /// Put away, so it can go on another day.
    pub fn to_bytes(&self) -> Vec<u8> {
        let head = [self.size[0], self.size[1], self.since, self.recent.len()];
        let mut out: Vec<u8> = head.iter().flat_map(|n| (*n as u32).to_le_bytes()).collect();
        let mut put = |data: &[f32]| out.extend(data.iter().flat_map(|v| v.to_le_bytes()));
        for memory in std::iter::once(&self.first).chain(&self.recent) {
            [&memory.key, &memory.shrink, &memory.value].iter().for_each(|data| put(data));
        }
        for block in [&self.sensory, &self.object, &self.last_value, &self.last_look, &self.last_mask] {
            put(&block.data);
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (head, rest) = bytes.split_first_chunk::<16>()?;
        let mut head = head.as_chunks::<4>().0.iter().map(|n| u32::from_le_bytes(*n) as usize);
        let (width, height, since, count) = (head.next()?, head.next()?, head.next()?, head.next()?);
        if count > MEMORIES || width.max(height) > 1 << 14 {
            return None;
        }
        let (h, w) = (height / 16, width / 16);
        let mut numbers = rest.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
        let mut take = |shape: &[usize]| {
            let wanted = shape.iter().product();
            let data: Vec<f32> = numbers.by_ref().take(wanted).collect();
            (data.len() == wanted).then(|| Block::new(shape, data))
        };
        let mut memory = || {
            let (key, shrink) = (take(&[KEYS, h, w])?.data, take(&[1, h, w])?.data);
            Some(Memory { key, shrink, value: take(&[VALUES, h, w])?.data })
        };
        let first = memory()?;
        let recent = (0..count).map(|_| memory()).collect::<Option<_>>()?;
        Some(Self {
            size: [width, height],
            since,
            first,
            recent,
            sensory: take(&[1, 1, VALUES, h, w])?,
            object: take(&[1, 1, 16, 257])?,
            last_value: take(&[1, 1, VALUES, h, w])?,
            last_look: take(&[1, VALUES, h, w])?,
            last_mask: take(&[1, 1, height, width])?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_remembers_is_the_same_after_it_was_put_away() {
        let block = |shape: &[usize]| Block::new(shape, (0..shape.iter().product()).map(|n| n as f32).collect());
        let memory = |n: f32| Memory { key: vec![n; 64 * 2], shrink: vec![n; 2], value: vec![n; 256 * 2] };
        let strand = Strand {
            size: [32, 16],
            since: 3,
            first: memory(1.0),
            recent: [memory(2.0), memory(3.0)].into(),
            sensory: block(&[1, 1, 256, 1, 2]),
            object: block(&[1, 1, 16, 257]),
            last_value: block(&[1, 1, 256, 1, 2]),
            last_look: block(&[1, 256, 1, 2]),
            last_mask: block(&[1, 1, 16, 32]),
        };
        let bytes = strand.to_bytes();
        assert_eq!(Strand::from_bytes(&bytes), Some(strand));
        assert_eq!(Strand::from_bytes(&bytes[..bytes.len() - 4]), None);
    }
}
