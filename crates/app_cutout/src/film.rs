//! The film, as the models look at it.

use crate::fault::CutoutFault;
use crate::order::{Order, Way};
use crate::pixels::{Photo, work_size};
use app_media::PictureReader;
use app_time::Frame;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Going back in a film means starting from an earlier place each time. So many are then read at once.
const BLOCK: i64 = 12;

pub(crate) struct Film {
    reader: PictureReader,
    size: [usize; 2],
    kept: BTreeMap<i64, Arc<Photo>>,
}

impl Film {
    pub fn open(order: &Order, longest: u32) -> Result<Self, CutoutFault> {
        let reader = PictureReader::open(&order.film, order.fps).map_err(|e| CutoutFault::Film(e.to_string()))?;
        Ok(Self { reader, size: work_size(order.size, longest), kept: BTreeMap::new() })
    }

    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    pub fn photo(&mut self, frame: i64, way: Way) -> Result<Arc<Photo>, CutoutFault> {
        if let Some(photo) = self.kept.get(&frame) {
            return Ok(photo.clone());
        }
        self.kept.clear();
        let first = if way == Way::Back { (frame - BLOCK + 1).max(0) } else { frame };
        for at in first..=frame {
            let picture = self.reader.picture(Frame(at)).map_err(|e| CutoutFault::Film(e.to_string()))?;
            self.kept.insert(at, Arc::new(Photo::of(&picture, self.size)));
        }
        self.kept.get(&frame).cloned().ok_or(CutoutFault::Canceled)
    }
}
