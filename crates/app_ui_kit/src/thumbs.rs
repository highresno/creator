use app_project::LayerId;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// Small square pictures of layers. A panel takes the one it needs while it draws; the window has the missing ones made.
#[derive(Default)]
pub struct Thumbs {
    wanted: RefCell<BTreeSet<LayerId>>,
    made: BTreeMap<LayerId, Thumb>,
}

pub struct Thumb {
    pub picture: TextureHandle,
    pub is_see_through: bool,
}

impl Thumb {
    /// `rgba` = 8 bits each, multiplied with alpha.
    pub fn new(ctx: &Context, side: u32, rgba: &[u8], is_see_through: bool) -> Self {
        let image = ColorImage::from_rgba_premultiplied([side as usize; 2], rgba);
        Self { picture: ctx.load_texture("thumb", image, TextureOptions::LINEAR), is_see_through }
    }
}

impl Thumbs {
    /// Asking is what keeps it up to date. `None` = not made yet, or the layer has nothing to show.
    pub fn get(&self, layer: LayerId) -> Option<&Thumb> {
        self.wanted.borrow_mut().insert(layer);
        self.made.get(&layer)
    }

    /// The layers that were drawn since last time.
    pub fn take_wanted(&self) -> BTreeSet<LayerId> {
        self.wanted.take()
    }

    pub fn put(&mut self, layer: LayerId, thumb: Option<Thumb>) {
        match thumb {
            Some(thumb) => {
                self.made.insert(layer, thumb);
            }
            None => {
                self.made.remove(&layer);
            }
        }
    }

    /// Only those that are still in the project.
    pub fn keep(&mut self, is_there: impl Fn(LayerId) -> bool) {
        self.made.retain(|layer, _| is_there(*layer));
    }
}
