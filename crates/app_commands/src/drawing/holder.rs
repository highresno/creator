//! What the drawing tools work on: the shapes of a vector layer, or of the mask that the picked effect uses. Both hold
//! the same shapes, so nothing here or in the tools asks which of the two it is.

use crate::App;
use app_geom::Mat3;
use app_path::{PointAt, ShapeValues, VectorPicture, shapes, vector_picture};
use app_project::{Expressions, Family, Item, ItemId, LayerId, LayerKind, MaskId, Thing};
use std::collections::BTreeSet;

/// A shape as the tools see it.
#[derive(Debug, Clone)]
pub struct ToolShape {
    pub values: ShapeValues,
    /// From the shape's own pixels to the comp.
    pub to_comp: Mat3,
}

impl ToolShape {
    pub fn id(&self) -> ItemId {
        self.values.item
    }

    /// Every point, and where it is in the comp.
    pub fn points(&self) -> impl Iterator<Item = (PointAt, app_geom::Point)> + '_ {
        let contours = self.values.path.contours.iter().enumerate();
        contours.flat_map(move |(contour, c)| {
            let points = c.points.iter().enumerate();
            points.map(move |(point, p)| (PointAt { contour, point }, self.to_comp.point(p.at)))
        })
    }
}

impl App {
    /// The active layer, when it may be changed.
    pub fn open_layer(&self) -> Option<LayerId> {
        self.session.active.filter(|active| self.is_target(*active))
    }

    /// The mask an effect uses.
    pub fn mask_of(&self, effect: ItemId) -> Option<MaskId> {
        let project = self.store.project();
        Some(project.mask_of(project.item(effect)?)?.id)
    }

    /// The painting a Paint effect shows.
    pub fn painting_of(&self, effect: ItemId) -> Option<MaskId> {
        let project = self.store.project();
        Some(project.painting_of(project.item(effect)?)?.id)
    }

    /// The mask that is open in the viewer: that of the picked effect.
    pub fn active_mask(&self) -> Option<MaskId> {
        self.open_layer()?;
        self.mask_of(self.shown_effect()?)
    }

    /// Where the shapes are that the tools show and change.
    pub fn holder(&self) -> Option<Thing> {
        let layer = self.open_layer()?;
        let kind = self.store.project().layer(layer).map(|l| &l.kind);
        let is_vector = matches!(kind, Some(LayerKind::Vector | LayerKind::Trace));
        self.active_mask().map(Thing::Mask).or(is_vector.then_some(Thing::Layer(layer)))
    }

    /// From the pixels shapes are counted in to the comp. A mask lies as the layer it follows.
    pub fn holder_matrix(&self, holder: Thing) -> Mat3 {
        let project = self.store.project();
        let place = match holder {
            Thing::Layer(layer) => self.seen_matrix(layer),
            Thing::Mask(mask) => project.mask(mask).and_then(|m| {
                let is_free = self.free_view().is_some();
                if is_free { self.seen_matrix(m.follows?) } else { Some(self.eval().mask_matrix(m, self.now()?)) }
            }),
            _ => None,
        };
        place.unwrap_or(Mat3::IDENTITY)
    }

    /// The outlines in it that are on, bottom first.
    pub fn tool_shapes(&self, holder: Thing) -> Vec<ToolShape> {
        let (Some(now), place) = (self.now(), self.holder_matrix(holder)) else { return Vec::new() };
        let all = shapes(&self.eval(), holder, now).into_iter();
        all.map(|values| ToolShape { to_comp: place.after(&values.place.into()), values }).collect()
    }

    pub fn tool_shape(&self, shape: ItemId) -> Option<ToolShape> {
        self.tool_shapes(self.store.project().holder(shape)?).into_iter().find(|s| s.id() == shape)
    }

    pub(crate) fn holder_picture(&self, holder: Thing) -> VectorPicture {
        self.now().map_or_else(VectorPicture::default, |now| vector_picture(&self.eval(), holder, now, 0.5))
    }

    /// Every part of it, also the ones without an outline.
    pub fn shape_items(&self, holder: Thing) -> &[Item] {
        self.store.project().items(holder).map_or(&[], |items| items.of(Family::Shape))
    }

    /// The picked shapes in it, bottom first.
    pub fn picked_shapes(&self, holder: Thing) -> Vec<ItemId> {
        self.shape_items(holder).iter().map(|i| i.id).filter(|id| self.session.parts.contains(id)).collect()
    }

    /// Picks these shapes and no others. What else is picked, such as the effect that shows the mask, stays.
    pub fn pick_shapes(&mut self, shapes: impl IntoIterator<Item = ItemId>) {
        let project = self.store.project();
        let is_shape = |id: ItemId| project.items(project.holder(id)?)?.get(id).map(|(family, _)| family);
        self.session.parts.retain(|id| is_shape(*id) != Some(Family::Shape));
        self.session.parts.extend(shapes);
        self.open_masks_of_picked();
        let parts = &self.session.parts;
        self.session.points.retain(|shape, _| parts.contains(shape));
    }

    /// Who picks something in a mask works on the mask, not on the effect that uses it.
    fn open_masks_of_picked(&mut self) {
        let project = self.store.project();
        let holders: BTreeSet<_> = self.session.parts.iter().filter_map(|id| project.holder(*id)).collect();
        let uses = |id: &&ItemId| self.mask_of(**id).is_some_and(|mask| holders.contains(&Thing::Mask(mask)));
        let open: Vec<_> = self.session.parts.iter().filter(uses).copied().collect();
        self.session.at_mask.extend(open);
    }

    /// A click on a shape. `more` = add it, or take it out again.
    pub fn pick_shape(&mut self, holder: Thing, shape: ItemId, more: bool) {
        let mut picked: BTreeSet<_> = self.picked_shapes(holder).into_iter().filter(|_| more).collect();
        if !picked.remove(&shape) {
            picked.insert(shape);
        }
        self.pick_shapes(picked);
    }

    /// The picked points of a shape that are there.
    pub fn picked_points(&self, shape: &ToolShape) -> BTreeSet<PointAt> {
        let Some(picked) = self.session.points.get(&shape.id()) else { return BTreeSet::new() };
        shape.points().map(|(at, _)| at).filter(|at| picked.contains(at)).collect()
    }

    pub(crate) fn code(&self) -> Option<std::sync::Arc<dyn Expressions + Send + Sync>> {
        self.expressions.clone()
    }
}
