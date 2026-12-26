//! What is cut out of a film, on the card.

use super::Films;
use crate::graph::key_of;
use crate::passes::Passes;
use crate::pool::SHOWN;
use crate::recorded::Texture;
use crate::{Cover, CoverAsk, HairAsk, HairPixels, MediaPictures, RenderError};
use app_project::ItemId;
use app_time::Frame;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// So many are kept: the ones in the picture, and the last few of what plays.
const MOST: usize = 24;

#[derive(Default)]
pub(super) struct Covers {
    kept: HashMap<ItemId, Vec<Kept>>,
}

struct Kept {
    /// Of the film.
    frame: Frame,
    source: Weak<Cover>,
    texture: Arc<Texture>,
}

impl Films {
    /// White where the cutout is. `None` = it is not made yet, and then it covers nothing. What it was for this frame
    /// before he painted the last stroke stands until the new is there.
    pub fn cover(
        &mut self,
        passes: &mut Passes,
        media: &dyn MediaPictures,
        (part, ask): (ItemId, &CoverAsk<'_>),
    ) -> Option<Arc<Texture>> {
        match media.cover(ask) {
            Some(Ok(cover)) => Some(self.covers.texture(passes, (part, ask.frame), &cover, None)),
            Some(Err(error)) => {
                if media.is_strict() {
                    self.fault = Some(RenderError::File { path: ask.item.path.clone(), error });
                }
                None
            }
            None => {
                self.is_waiting = true;
                // He has painted some more, and it is being found anew.
                self.covers.kept.get(&part)?.iter().rfind(|k| k.frame == ask.frame).map(|k| k.texture.clone())
            }
        }
    }
}

impl Films {
    /// The edge that a model finds in `asked`, which is as `clean_matte/ask.wgsl` makes it. `None` = it is not made yet.
    pub fn hair(
        &mut self,
        passes: &mut Passes,
        media: &dyn MediaPictures,
        (part, asked): (ItemId, &Arc<Texture>),
    ) -> Option<Arc<Texture>> {
        if self.is_small {
            return None;
        }
        let name = asked.name();
        let mut pixels = || passes.numbers(asked).map(HairPixels::of);
        match media.hair(HairAsk { part, name, pixels: &mut pixels }) {
            Some(Ok(cover)) => {
                Some(self.covers.texture(passes, (part, Frame(0)), &cover, Some(key_of(&("hair", name)))))
            }
            Some(Err(error)) => {
                if media.is_strict() {
                    self.fault = Some(RenderError::File { path: String::new(), error });
                }
                None
            }
            None => {
                self.is_waiting |= !self.is_dry;
                self.no_hair.push((part, name));
                None
            }
        }
    }
}

impl Covers {
    /// `name` = what it is called on the disk. `None` = by what is in it.
    fn texture(
        &mut self,
        passes: &mut Passes,
        (part, frame): (ItemId, Frame),
        cover: &Arc<Cover>,
        name: Option<u64>,
    ) -> Arc<Texture> {
        let kept = self.kept.entry(part).or_default();
        if let Some(found) = kept.iter().find(|k| k.source.as_ptr() == Arc::as_ptr(cover)) {
            return found.texture.clone();
        }
        let longest = passes.gpu.longest_side();
        let [width, height] = cover.size;
        if width == 0 || height == 0 || width > longest || height > longest {
            return passes.room([1, 1]);
        }
        // Drawn over all of it below, so it does not matter what is left in it.
        let room = passes.pool.take(&passes.gpu, cover.size, SHOWN);
        let texels: Vec<u8> = cover.alpha.iter().flat_map(|a| [*a; 4]).collect();
        let layout =
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) };
        let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        passes.gpu.queue.write_texture(room.texture.as_image_copy(), &texels, layout, extent);
        let texture = passes.handed_in(room, name.unwrap_or_else(|| key_of(&(&cover.alpha, cover.size))));
        kept.push(Kept { frame, source: Arc::downgrade(cover), texture: texture.clone() });
        texture
    }

    /// Those that are gone, and the oldest when there are many. Only between two pictures: what is written to a texture
    /// is there before all that the picture draws.
    pub fn tidy(&mut self) {
        self.kept.retain(|_, kept| {
            kept.retain(|k| k.source.strong_count() > 0);
            kept.drain(..kept.len().saturating_sub(MOST));
            !kept.is_empty()
        });
    }
}
