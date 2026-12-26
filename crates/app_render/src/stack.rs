//! The effects of a layer, one after the other, each inside its mask.

use crate::compose::Stage;
use crate::effects::{self, Setting, Sight};
use crate::graph::key_of;
use crate::paintings::is_paint;
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use app_geom::Mat3;
use app_project::schema::{CLEAN_MATTE, DENOISE, GRADE, GRAPH_EFFECT, LENS_FLARE};
use app_project::{Item, ItemId, Layer, LayerKind, Moment};
use std::sync::Arc;

pub(crate) const MASK: &str = "mask";

/// What an effect may need to know about where the picture is.
#[derive(Clone, Copy)]
pub(crate) struct Around {
    /// Left, top, right, bottom of the layer, in its own pixels.
    pub area: [f64; 4],
    /// What of the layer's plane lies in the comp, in the same pixels. `None` = not known.
    pub seen: Option<[f64; 4]>,
    /// From pixels of the picture to pixels of the comp.
    pub to_comp: Mat3,
    /// How large the comp is.
    pub comp: [f64; 2],
}

/// Which of the effects of a layer.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Part {
    All,
    Before(ItemId),
    /// Those before, but nothing is cut away: what lies behind the edge of a mask or a key is there.
    Whole(ItemId),
}

impl Part {
    fn until(self) -> Option<ItemId> {
        if let Self::Before(id) | Self::Whole(id) = self { Some(id) } else { None }
    }
}

/// All these do is to cut. A Chroma Key also changes colours, so it is asked not to cut.
const CUTS: &[&str] = &[MASK, "luma_key", "shrink_grow_matte", CLEAN_MATTE];

fn is_mask(item: &Item) -> bool {
    item.kind.as_str() == MASK
}

impl Stage<'_> {
    pub(crate) fn effects(
        &mut self,
        layer: &Layer,
        moment: Moment,
        start: Picture,
        around: Around,
        part: Part,
    ) -> Picture {
        let on_adjustment = layer.kind == LayerKind::Adjustment;
        let setting = |seen| Setting {
            moment,
            area: around.area,
            seen,
            to_comp: around.to_comp,
            comp: around.comp,
            on_adjustment,
            on_shape: false,
            whole: matches!(part, Part::Whole(_)),
        };
        let mut picture = start.clone();
        let mut is_open = self.opens(layer, moment);
        for (item, seen) in self.seen_after_each(layer, part.until(), &picture, setting(around.seen)) {
            if matches!(part, Part::Whole(_)) && CUTS.contains(&item.kind.as_str()) {
                continue;
            }
            // Light in the lens is in front of everything, and hides nothing.
            if self.is_for_lamp && item.kind.as_str() == LENS_FLARE {
                continue;
            }
            if is_mask(item) {
                // An adjustment layer has no picture of its own to cut: there it limits where all of it shows.
                if !on_adjustment && let Some(mask) = self.mask(item, moment, &picture, &around.to_comp) {
                    picture = self.cut(picture, &mask);
                }
                continue;
            }
            let setting = setting(seen);
            let before = picture.clone();
            let after = if item.kind.as_str() == GRAPH_EFFECT {
                self.graph((layer, item), moment, &picture, around)
            } else if is_paint(item) {
                self.painting(item, moment, (&picture, &around.to_comp), setting)
            } else if item.kind.as_str() == DENOISE {
                self.denoise(layer, item, moment, &picture)
            } else if item.kind.as_str() == CLEAN_MATTE {
                self.clean_matte(layer, item, (&start, &picture), Around { seen, ..around }, setting)
            } else if item.kind.as_str() == LENS_FLARE {
                self.lens_flare(layer, item, moment, &picture)
            } else {
                effects::draw(self.passes, self.eval, item, &picture, setting)
            };
            // Grade has had all of the light, so now it is softened: what it made, and what that is laid on.
            let after = if is_open && item.kind.as_str() == GRADE {
                is_open = false;
                picture = effects::soften(self.passes, &picture);
                after.map(|p| effects::soften(self.passes, &p))
            } else {
                after
            };
            // An effect at rest is worked with too.
            let Some(after) = after else {
                picture = if part == Part::All { self.tap(item.id, &before, picture) } else { picture };
                continue;
            };
            // A node he looks at is seen as it is, however much of the graph is laid on.
            if self.look.shown.as_ref().is_some_and(|(effect, ..)| *effect == item.id) {
                picture = after;
                continue;
            }
            let mask = self.mask(item, moment, &after, &around.to_comp);
            let all = (&picture, after, mask.as_deref());
            let mixed = effects::mixed(self.passes, self.eval, item, all, setting);
            picture = if part == Part::All { self.tap(item.id, &before, mixed) } else { mixed };
        }
        picture
    }

    /// A film whose highlights are made soft comes as it is when there is a Grade on it, which softens them itself at the
    /// end: what is softened first can not be brought back.
    pub(crate) fn opens(&self, layer: &Layer, moment: Moment) -> bool {
        let is_film = matches!(layer.kind, LayerKind::Video { .. } | LayerKind::Image { .. });
        is_film
            && self.effects_on(layer, moment).iter().any(|i| i.kind.as_str() == GRADE)
            && self
                .eval
                .media_of(layer)
                .and_then(|m| self.eval.project().media_item(m))
                .is_some_and(|m| self.films.softens(m))
    }

    /// `start` = the layer before all effects, `picture` = before this one.
    fn clean_matte(
        &mut self,
        layer: &Layer,
        item: &Item,
        (start, picture): (&Picture, &Picture),
        around: Around,
        setting: Setting,
    ) -> Option<Picture> {
        let Setting { moment, on_adjustment, .. } = setting;
        let whole = self.effects(layer, moment, start.clone(), around, Part::Whole(item.id));
        let asked = effects::detail_asked(self.passes, self.eval, item, picture, setting);
        // What lies below an adjustment layer is only there now, and is another picture with every layer he shows alone.
        let asked = asked.filter(|_| !on_adjustment);
        let hair = asked.and_then(|detail| self.hair((layer, moment), item, detail, around, setting));
        let now = Sight { picture: picture.clone(), whole, hair };
        let mut others = Vec::new();
        let frames = effects::frames_around(self.passes, self.eval, item, picture, setting);
        for by in frames.into_iter().filter(|_| !on_adjustment) {
            let then = Moment { frame: moment.frame + by, ..moment };
            if !layer.span.holds(then.frame) {
                continue;
            }
            let Some((start, area)) = self.plain(layer, then, start.detail, true) else { continue };
            // Where it lies then, unless it is looked at by itself.
            let is_in_comp = around.to_comp == self.eval.layer_matrix(layer.id, moment);
            let to_comp = if is_in_comp { self.eval.layer_matrix(layer.id, then) } else { around.to_comp };
            let around = Around { area, to_comp, ..around };
            let hair = asked.and_then(|detail| self.hair((layer, then), item, detail, around, setting));
            let mut part = |part| self.effects(layer, then, start.clone(), around, part);
            let (picture, whole) = (part(Part::Before(item.id)), part(Part::Whole(item.id)));
            others.push(Sight { picture, whole, hair });
        }
        effects::clean_matte(self.passes, self.eval, item, (&now, &others), setting)
    }

    /// The edge a model finds in this layer at some moment, with the values he has now. `None` = it is not made yet.
    fn hair(
        &mut self,
        (layer, moment): (&Layer, Moment),
        item: &Item,
        detail: f64,
        around: Around,
        setting: Setting,
    ) -> Option<Picture> {
        let (plain, area) = self.plain(layer, moment, detail, true)?;
        // On texels of its own, so it is the same picture whatever it was made from.
        let (size, detail) = self.passes.fit(plain.covers(), detail);
        let texture = self.passes.room(size);
        self.passes.draw(shader!("copy"), &[], &[&plain.texture], Onto::Nothing, &texture);
        texture.call(key_of(&("start", plain.texture.name(), size)));
        let start = Picture { texture, detail, ..plain };
        let around = Around { area, seen: None, ..around };
        let mut part = |part| self.effects(layer, moment, start.clone(), around, part);
        let (picture, whole) = (part(Part::Before(item.id)), part(Part::Whole(item.id)));
        let sight = Sight { picture, whole, hair: None };
        let asked = effects::asked(self.passes, self.eval, item, &sight, Setting { area, seen: None, ..setting });
        let media = self.sources.media.as_ref();
        let texture = self.films.hair(self.passes, media, (item.id, &asked.texture))?;
        Some(Picture { texture, ..asked })
    }

    /// The effects with what is looked at after each of them. A blur at the end needs more than what is in the comp.
    fn seen_after_each<'l>(
        &mut self,
        layer: &'l Layer,
        until: Option<ItemId>,
        picture: &Picture,
        setting: Setting,
    ) -> Vec<(&'l Item, Option<[f64; 4]>)> {
        let (mut all, mut seen): (Vec<_>, _) = (Vec::new(), setting.seen);
        let items: Vec<_> =
            self.effects_on(layer, setting.moment).into_iter().take_while(|i| Some(i.id) != until).collect();
        for item in items.into_iter().rev() {
            all.push((item, seen));
            if !is_mask(item) {
                seen = effects::needed(self.passes, self.eval, item, picture, Setting { seen, ..setting });
            }
        }
        all.reverse();
        all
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
        for item in self.look.effects(layer).filter(|i| i.params.get("clip").is_some()) {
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
            let setting = Setting {
                moment,
                area: frame.edges(),
                seen: None,
                to_comp: Mat3::IDENTITY,
                comp: frame.covers(),
                on_adjustment: true,
                on_shape: true,
                whole: false,
            };
            let Some(after) = effects::draw(self.passes, self.eval, item, &start, setting) else { continue };
            // As much of it, and inside the same mask, as on what lies below.
            let mask = self.mask(item, moment, &after, &Mat3::IDENTITY);
            soft = Some(effects::mixed(self.passes, self.eval, item, (&start, after, mask.as_deref()), setting));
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
        for item in self.look.effects(layer).filter(|i| is_mask(i)) {
            let Some(mask) = self.mask(item, moment, frame, &Mat3::IDENTITY) else { continue };
            limit = Some(match limit {
                Some(limit) => self.cut(limit, &mask),
                None => Picture { texture: mask, ..frame.clone() },
            });
        }
        limit.map(|p| p.texture)
    }
}
