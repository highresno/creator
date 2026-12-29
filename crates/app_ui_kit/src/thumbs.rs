use app_project::graph::Spot;
use app_project::{CompId, LayerId, MaskId};
use app_time::Frame;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Small pictures of layers, squares, and of comps in their own shape. A panel takes the one it needs while it draws; the window has the missing ones made.
#[derive(Default)]
pub struct Thumbs {
    wanted: RefCell<BTreeSet<LayerId>>,
    made: BTreeMap<LayerId, Thumb>,
    wanted_comps: RefCell<BTreeMap<CompId, Frame>>,
    comps: BTreeMap<CompId, Thumb>,
    wanted_masks: RefCell<BTreeSet<MaskId>>,
    masks: BTreeMap<MaskId, Thumb>,
    wanted_assets: RefCell<BTreeMap<Arc<str>, Frame>>,
    assets: BTreeMap<Arc<str>, Thumb>,
    wanted_tones: RefCell<BTreeSet<LayerId>>,
    tones: BTreeMap<LayerId, Tones>,
    wanted_close: RefCell<BTreeMap<(LayerId, Frame), CloseWish>>,
    close: BTreeMap<(LayerId, Frame), ClosePicture>,
    nodes: RefCell<BTreeSet<Spot>>,
    pictures: BTreeMap<Spot, NodePicture>,
}

/// A part of what a layer shows by itself, a texel for each of its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseWish {
    /// Left, top, right and bottom, in pixels of the layer.
    pub area: [i32; 4],
    /// So near that each pixel has its edges.
    pub has_edges: bool,
}

pub struct ClosePicture {
    pub of: CloseWish,
    pub picture: TextureHandle,
    image: Arc<ColorImage>,
}

impl ClosePicture {
    /// `rgba` = 8 bits each, multiplied with alpha.
    pub fn new(ctx: &Context, area: [i32; 4], size: [u32; 2], rgba: &[u8]) -> Self {
        let image = Arc::new(ColorImage::from_rgba_premultiplied(size.map(|n| n as usize), rgba));
        let picture = ctx.load_texture("close", Arc::clone(&image), TextureOptions::LINEAR);
        Self { of: CloseWish { area, has_edges: false }, picture, image }
    }

    fn look(&mut self, has_edges: bool) {
        if std::mem::replace(&mut self.of.has_edges, has_edges) != has_edges {
            let look = if has_edges { TextureOptions::NEAREST } else { TextureOptions::LINEAR };
            self.picture.set(Arc::clone(&self.image), look);
        }
    }
}

/// What a node of the open graph gives, and how long it took.
pub struct NodePicture {
    pub picture: Option<TextureHandle>,
    pub milliseconds: Option<f64>,
}

impl NodePicture {
    /// `picture` = its size, and 8 bits for each number, multiplied with alpha.
    pub fn new(ctx: &Context, picture: Option<([usize; 2], Vec<u8>)>, milliseconds: Option<f64>) -> Self {
        let load = |(size, rgba): ([usize; 2], Vec<u8>)| {
            let image = ColorImage::from_rgba_premultiplied(size, &rgba);
            ctx.load_texture("node", image, TextureOptions::LINEAR)
        };
        Self { picture: picture.map(load), milliseconds }
    }
}

/// How much there is of each tone in a layer before its effects, from black to white, the most of one is 1: of how
/// light it is, of red, green and blue.
#[derive(Debug, Clone, PartialEq)]
pub struct Tones(pub [Vec<f32>; 4]);

/// So little alpha is nothing to count.
const NEARLY_NOTHING: u8 = 8;

/// How many pixels have each tone: of how light they are, of red, green and blue. And how many there are of them.
/// `rgba` = 8 bits each, multiplied with alpha.
pub(crate) fn counted(rgba: &[u8]) -> ([Vec<f32>; 4], f32) {
    let mut many = 0.0;
    let mut all: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; 256]);
    for pixel in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] >= NEARLY_NOTHING) {
        many += 1.0;
        let alpha = f32::from(pixel[3]);
        let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(|c| (f32::from(c) * 255.0 / alpha).min(255.0));
        let light = app_color::brightness([r, g, b].map(f64::from)) as f32;
        for (tones, at) in all.iter_mut().zip([light, r, g, b]) {
            if let Some(one) = tones.get_mut(at.round() as usize) {
                *one += 1.0;
            }
        }
    }
    (all, many)
}

impl Tones {
    /// `rgba` = 8 bits each, multiplied with alpha.
    pub fn count(rgba: &[u8]) -> Self {
        let (mut all, _) = counted(rgba);
        for tones in &mut all {
            let most = tones.iter().copied().fold(1.0, f32::max);
            // The root, so what there is little of is seen too.
            tones.iter_mut().for_each(|n| *n = (*n / most).sqrt());
        }
        Self(all)
    }
}

pub struct Thumb {
    pub picture: TextureHandle,
    pub is_see_through: bool,
    /// What there is most of in it, as a label colour. `None` = it is grey.
    pub main: Option<Color32>,
}

impl Thumb {
    /// `rgba` = 8 bits each, multiplied with alpha.
    pub fn new(ctx: &Context, size: [u32; 2], rgba: &[u8], is_see_through: bool) -> Self {
        let image = ColorImage::from_rgba_premultiplied(size.map(|n| n as usize), rgba);
        Self {
            picture: ctx.load_texture("thumb", image, TextureOptions::LINEAR),
            is_see_through,
            main: crate::tokens::label_of(rgba),
        }
    }
}

impl Thumbs {
    /// Asking is what keeps it up to date. `None` = not made yet, or the layer has nothing to show.
    pub fn get(&self, layer: LayerId) -> Option<&Thumb> {
        self.wanted.borrow_mut().insert(layer);
        self.made.get(&layer)
    }

    /// A comp on a frame. The same as for `get`; until that frame is made the last one stands there.
    pub fn comp(&self, comp: CompId, frame: Frame) -> Option<&Thumb> {
        self.wanted_comps.borrow_mut().insert(comp, frame);
        self.comps.get(&comp)
    }

    /// The last one that was made of a comp, without asking for another.
    pub fn last_of_comp(&self, comp: CompId) -> Option<&Thumb> {
        self.comps.get(&comp)
    }

    /// What a mask covers on the frame he is on: white, and the rest see-through. The same as for `get`.
    pub fn mask(&self, mask: MaskId) -> Option<&Thumb> {
        self.wanted_masks.borrow_mut().insert(mask);
        self.masks.get(&mask)
    }

    pub fn take_wanted_masks(&self) -> BTreeSet<MaskId> {
        self.wanted_masks.take()
    }

    pub fn put_mask(&mut self, mask: MaskId, thumb: Thumb) {
        self.masks.insert(mask, thumb);
    }

    pub fn keep_masks(&mut self, is_there: impl Fn(MaskId) -> bool) {
        self.masks.retain(|mask, _| is_there(*mask));
    }

    /// Something in his library, on a frame. The same as for `comp`.
    pub fn asset(&self, number: &Arc<str>, frame: Frame) -> Option<&Thumb> {
        self.wanted_assets.borrow_mut().insert(Arc::clone(number), frame);
        self.assets.get(number)
    }

    /// A part of a layer on a frame, sharp. The same as for `get`; until that part is made the last one stands there.
    pub fn close(&self, layer: LayerId, frame: Frame, wish: CloseWish) -> Option<&ClosePicture> {
        self.wanted_close.borrow_mut().insert((layer, frame), wish);
        self.close.get(&(layer, frame))
    }

    /// Those that were drawn since last time. No others are kept.
    pub fn take_wanted_close(&mut self) -> BTreeMap<(LayerId, Frame), CloseWish> {
        let wanted = self.wanted_close.take();
        self.close.retain(|key, close| wanted.get(key).inspect(|wish| close.look(wish.has_edges)).is_some());
        wanted
    }

    pub fn put_close(&mut self, layer: LayerId, frame: Frame, picture: Option<ClosePicture>) {
        self.close.remove(&(layer, frame));
        self.close.extend(picture.map(|p| ((layer, frame), p)));
    }

    pub fn take_wanted_assets(&self) -> BTreeMap<Arc<str>, Frame> {
        self.wanted_assets.take()
    }

    pub fn put_asset(&mut self, number: Arc<str>, thumb: Thumb) {
        self.assets.insert(number, thumb);
    }

    /// Only those that are still in the library.
    pub fn keep_assets(&mut self, is_there: impl Fn(&str) -> bool) {
        self.assets.retain(|number, _| is_there(number));
    }

    /// The comps that were drawn since last time.
    pub fn take_wanted_comps(&self) -> BTreeMap<CompId, Frame> {
        self.wanted_comps.take()
    }

    pub fn put_comp(&mut self, comp: CompId, thumb: Thumb) {
        self.comps.insert(comp, thumb);
    }

    /// The colours in the layer on the frame he is on. The same as for `get`.
    pub fn tones(&self, layer: LayerId) -> Option<&Tones> {
        self.wanted_tones.borrow_mut().insert(layer);
        self.tones.get(&layer)
    }

    /// The picture of a node in the graph he looks at. The same as for `get`.
    pub fn node(&self, node: &Spot) -> Option<&NodePicture> {
        self.nodes.borrow_mut().insert(node.clone());
        self.pictures.get(node)
    }

    /// The nodes whose pictures were drawn in the last picture of the window.
    pub fn wanted_nodes(&self) -> BTreeSet<Spot> {
        self.nodes.borrow().clone()
    }

    /// Before the panels are drawn.
    pub fn begin(&self) {
        self.nodes.borrow_mut().clear();
    }

    /// Only those that are asked for are kept.
    pub fn put_nodes(&mut self, pictures: BTreeMap<Spot, NodePicture>) {
        self.pictures = pictures;
    }

    /// The layers that were drawn since last time: those whose picture, and those whose tones.
    pub fn take_wanted(&self) -> [BTreeSet<LayerId>; 2] {
        [self.wanted.take(), self.wanted_tones.take()]
    }

    pub fn put_tones(&mut self, layer: LayerId, tones: Option<Tones>) {
        self.tones.remove(&layer);
        self.tones.extend(tones.map(|t| (layer, t)));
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
    pub fn keep(&mut self, is_there: impl Fn(LayerId) -> bool, has_comp: impl Fn(CompId) -> bool) {
        self.comps.retain(|comp, _| has_comp(*comp));
        self.made.retain(|layer, _| is_there(*layer));
        self.tones.retain(|layer, _| is_there(*layer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_are_counted_without_alpha_and_nothing_is_not_counted() {
        let half_red = [128, 0, 0, 128];
        let Tones([light, red, green, _]) = Tones::count(&[half_red, half_red, [0, 0, 0, 255], [0; 4]].concat());
        assert_eq!((red[255], green[0]), (1.0, 1.0));
        assert!((red[0] - 0.5_f32.sqrt()).abs() < 1e-6 && light[54] == 1.0, "{light:?}");
    }
}
