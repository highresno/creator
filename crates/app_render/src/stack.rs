//! The effects of a layer, one after the other, each inside its mask.

use crate::compose::Stage;
use crate::effects::{self, Setting};
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::pool::Texture;
use app_geom::Mat3;
use app_project::schema::GRAPH_EFFECT;
use app_project::{Family, Item, ItemId, Layer, LayerKind, Moment};
use std::sync::Arc;

pub(crate) const MASK: &str = "mask";

/// What an effect may need to know about where the picture is.
#[derive(Clone, Copy)]
pub(crate) struct Around {
    /// Left, top, right, bottom of the layer, in its own pixels.
    pub area: [f64; 4],
    /// From pixels of the picture to pixels of the comp.
    pub to_comp: Mat3,
}

fn enabled(layer: &Layer) -> impl Iterator<Item = &Item> + Clone {
    layer.items.of(Family::Effect).iter().filter(|i| i.enabled)
}

fn is_mask(item: &Item) -> bool {
    item.kind.as_str() == MASK
}

impl Stage<'_> {
    /// `until` = only those that come before this one.
    pub(crate) fn effects(
        &mut self,
        layer: &Layer,
        moment: Moment,
        start: Picture,
        around: Around,
        until: Option<ItemId>,
    ) -> Picture {
        let on_adjustment = layer.kind == LayerKind::Adjustment;
        let mut picture = start;
        for item in enabled(layer).take_while(|i| Some(i.id) != until) {
            if is_mask(item) {
                // An adjustment layer has no picture of its own to cut: there it limits where all of it shows.
                if !on_adjustment && let Some(mask) = self.mask(item, moment, &picture, &around.to_comp) {
                    picture = self.cut(picture, &mask);
                }
                continue;
            }
            let setting = Setting { moment, area: around.area, on_adjustment, on_shape: false };
            let after = if item.kind.as_str() == GRAPH_EFFECT {
                self.graph((layer, item), moment, &picture, around)
            } else {
                effects::draw(self.passes, self.eval, item, &picture, setting)
            };
            let Some(after) = after else { continue };
            // A node he looks at is seen as it is, however much of the graph is laid on.
            if self.look.shown.as_ref().is_some_and(|(effect, ..)| *effect == item.id) {
                picture = after;
                continue;
            }
            let mask = self.mask(item, moment, &after, &around.to_comp);
            let all = (&picture, after, mask.as_deref());
            picture = effects::mixed(self.passes, self.eval, item, all, setting);
        }
        picture
    }

    fn cut(&mut self, picture: Picture, mask: &Texture) -> Picture {
        let texture = self.passes.room(picture.texture.size());
        self.passes.draw(shader!("mask_cut"), &[], &[&picture.texture, mask], Onto::Nothing, &texture);
        Picture { texture, ..picture }
    }

    /// The shape of an adjustment layer, softened by the same blurs that are not cut at the layer. `None` = its edge is
    /// sharp. `place` = the first four rows of `layer.wgsl`.
    pub(crate) fn soft_shape(
        &mut self,
        layer: &Layer,
        moment: Moment,
        frame: &Picture,
        place: [[f64; 4]; 4],
    ) -> Option<Arc<Texture>> {
        let mut soft: Option<Picture> = None;
        for item in enabled(layer).filter(|i| i.params.get("clip").is_some()) {
            let values = self.eval.values(app_project::Thing::Item(item.id), moment);
            if values.is_on("clip") || !values.is_on("blur_alpha") && item.params.get("blur_alpha").is_some() {
                continue;
            }
            let start = if let Some(soft) = &soft {
                soft.clone()
            } else {
                let texture = self.passes.room(frame.texture.size());
                let [a, b, c, area] = place;
                let rows = [a, b, c, area, [0.0; 4], [1.0, 0.0, 0.0, 0.0], [1.0; 4]];
                self.passes.draw(shader!("layer"), &rows, &[], Onto::Nothing, &texture);
                Picture { texture, ..frame.clone() }
            };
            let setting = Setting { moment, area: frame.edges(), on_adjustment: true, on_shape: true };
            soft = effects::draw(self.passes, self.eval, item, &start, setting).or(soft);
        }
        soft.map(|p| p.texture)
    }

    /// All Mask effects of an adjustment layer as one, with what limits it already.
    pub(crate) fn masks_together(
        &mut self,
        layer: &Layer,
        moment: Moment,
        frame: &Picture,
        limit: Option<Arc<Texture>>,
    ) -> Option<Arc<Texture>> {
        let mut limit = limit.map(|texture| Picture { texture, ..frame.clone() });
        for item in enabled(layer).filter(|i| is_mask(i)) {
            let Some(mask) = self.mask(item, moment, frame, &Mat3::IDENTITY) else { continue };
            limit = Some(match limit {
                Some(limit) => self.cut(limit, &mask),
                None => Picture { texture: mask, ..frame.clone() },
            });
        }
        limit.map(|p| p.texture)
    }
}
