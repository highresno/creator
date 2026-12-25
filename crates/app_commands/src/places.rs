//! Where layers are in the picture, and which one is under a point of it.

use crate::App;
use crate::seen_at::Spot;
use app_geom::{Mat3, NEAREST, Point};
use app_project::{Comp, Layer, LayerId, LayerKind, Moment, Prop, StoreId, Thing};
use app_time::Frame;
use std::collections::HashMap;

/// Left, top, right, bottom.
pub type Bounds = [f64; 4];

/// How far a drawn curve may be from the real one when only its box is wanted.
pub(crate) const TOLERANCE: f64 = 0.25;

fn own_corners([x0, y0, x1, y1]: Bounds) -> [Point; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// Where the corners of a box end up: top left, top right, bottom right, bottom left.
pub fn corners(matrix: &Mat3, bounds: Bounds) -> [Point; 4] {
    own_corners(bounds).map(|p| matrix.point(p))
}

/// The box around points.
pub fn around(points: impl IntoIterator<Item = Point>) -> Option<Bounds> {
    let one = points.into_iter().map(|[x, y]| [x, y, x, y]);
    one.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

/// Text and shapes take a while to measure, so each is measured once until something changes.
#[derive(Default)]
pub(crate) struct Boxes {
    at: Option<(StoreId, u64, Frame)>,
    known: HashMap<LayerId, Option<Bounds>>,
}

/// What it follows decides, not what is written in it.
pub(crate) fn follows(prop: &Prop) -> bool {
    prop.drivers.iter().any(|d| d.component.is_none())
}

impl App {
    /// Around the layer in its own picture: around the letters of a text and the lines of shapes. `None` for sound.
    pub fn layer_box(&self, layer: LayerId) -> Option<Bounds> {
        let now = (self.store.id(), self.store.revision(), self.session.frame);
        let mut boxes = self.boxes.borrow_mut();
        if boxes.at != Some(now) {
            *boxes = Boxes { at: Some(now), known: HashMap::new() };
        }
        *boxes.known.entry(layer).or_insert_with(|| self.measured(layer))
    }

    fn measured(&self, id: LayerId) -> Option<Bounds> {
        let project = self.store.project();
        let layer = project.layer(id)?;
        layer.params.get("position").filter(|_| layer.kind != LayerKind::Camera)?;
        Some(self.box_of(project.comp_of(Thing::Layer(id))?, layer, self.now()?))
    }

    /// The same for a layer in any comp, at any moment of that comp.
    pub(crate) fn box_of(&self, comp: &Comp, layer: &Layer, now: Moment) -> Bounds {
        let (eval, id) = (self.eval(), layer.id);
        let own = match layer.kind {
            LayerKind::Text => app_text::text_picture(&eval, &self.fonts, id, now, false).map(|p| p.bounds()),
            LayerKind::Vector => app_path::vector_picture(&eval, Thing::Layer(id), now, TOLERANCE).bounds(),
            _ => None,
        };
        let [w, h] = self.store.project().layer_size(comp, layer);
        own.map_or([0.0, 0.0, w, h], |r| [r.x0, r.y0, r.x1, r.y1])
    }

    /// Its corners in the picture he sees, from the top left and clockwise. `None` = it has none, or one of them is
    /// behind who looks.
    pub fn layer_corners(&self, layer: LayerId) -> Option<[Point; 4]> {
        let (matrix, bounds) = (self.seen_matrix(layer)?, self.layer_box(layer)?);
        let is_whole = own_corners(bounds).iter().all(|p| matrix.depth(*p) >= NEAREST);
        is_whole.then(|| corners(&matrix, bounds))
    }

    /// Around what is seen of it: more or fewer corners when a part of it is behind who looks.
    pub fn layer_outline(&self, layer: LayerId) -> Option<Vec<Point>> {
        let outline = self.seen_matrix(layer)?.outline(self.layer_box(layer)?);
        (!outline.is_empty()).then_some(outline)
    }

    /// Where its anchor is in the picture he sees. `None` = not in it.
    pub fn anchor_seen(&self, layer: &Layer) -> Option<Point> {
        let (eval, now) = (self.eval(), self.now()?);
        if layer.is_in_space() {
            return self.seen_from()?.project(eval.anchor_spot(layer.id, now));
        }
        Some(self.seen_matrix(layer.id)?.point(eval.pair(Thing::Layer(layer.id), "anchor", now)))
    }

    /// In the picture at the playhead: there now, not muted, not hidden by solo, and something to see.
    pub fn is_shown(&self, layer: &Layer) -> bool {
        self.has_place(layer) && self.comp().is_some_and(|c| !c.is_muted(layer))
    }

    /// The same, also when it is muted: he can still see where it is and move it when he has picked it.
    pub fn has_place(&self, layer: &Layer) -> bool {
        let there = layer.span.contains(self.session.frame) && self.layer_box(layer.id).is_some();
        let alone = self.solo_in_viewer().is_none_or(|solo| solo.contains(&layer.id));
        let is_in_view = layer.is_in_space() || self.free_view().is_none();
        there && is_in_view && alone
    }

    /// The nearest layer with ink under a point of the picture: the topmost, or of neighbours in space the one that is
    /// closest there. Where none has any, the one whose box is there. Not one on a locked track. `reach` = how close is close enough, for thin lines.
    pub fn layer_at(&self, at: Point, reach: f64) -> Option<LayerId> {
        if let Some(camera) = self.camera_at(at, reach) {
            return Some(camera);
        }
        self.nearest_at(at, reach, true).or_else(|| self.nearest_at(at, reach, false))
    }

    fn nearest_at(&self, at: Point, reach: f64, with_ink: bool) -> Option<LayerId> {
        let comp = self.comp()?;
        let mut nearest: Option<(f64, LayerId)> = None;
        for layer in comp.draw_order().into_iter().rev().filter(|l| self.is_shown(l)) {
            let hit = if comp.is_locked(layer) { None } else { self.hit(layer, at, reach, with_ink) };
            if layer.is_in_space() {
                // In the same plane the upper one is hit.
                let is_nearer = |depth: &f64| nearest.is_none_or(|(least, _)| *depth < least - 0.02);
                nearest = hit.filter(is_nearer).map(|depth| (depth, layer.id)).or(nearest);
            } else if nearest.is_some() && layer.kind != LayerKind::Empty {
                break;
            } else if nearest.is_none() && hit.is_some() {
                return Some(layer.id);
            }
        }
        nearest.map(|(_, layer)| layer)
    }

    /// How far away the layer is under a point of the picture. `None` = it is not there, or has no ink there.
    fn hit(&self, layer: &Layer, at: Point, reach: f64, with_ink: bool) -> Option<f64> {
        let (now, eval) = (self.now()?, self.eval());
        let matrix = self.seen_matrix(layer.id)?;
        let own = matrix.inverse()?.point(at);
        if matrix.depth(own) < NEAREST {
            return None;
        }
        let [sx, sy] = matrix.scale_at(own);
        let spot = Spot { at: own, reach: reach / sx.max(sy).max(f64::MIN_POSITIVE) };
        // Lines are thinner than what he can hit, so a shape is never asked only for its box.
        let is_shape = layer.kind == LayerKind::Vector;
        let is_near = || {
            let ([x, y], [x0, y0, x1, y1]) = (own, self.layer_box(layer.id)?);
            // The same goes for what is made thin.
            let room =
                |long: f64, scale: f64| if long * scale < 2.0 * reach { reach / scale.max(NEAREST) } else { 0.0 };
            let (beside, above) = (room(x1 - x0, sx), room(y1 - y0, sy));
            let is_in = |x_room: f64, y_room: f64| {
                (x0 - x_room..x1 + x_room).contains(&x) && (y0 - y_room..y1 + y_room).contains(&y)
            };
            Some((is_in(0.0, 0.0), is_in(beside, above)))
        };
        let is_on = if is_shape {
            self.has_ink(layer, spot, now)
        } else {
            let (is_in, is_near) = is_near()?;
            is_near && (!is_in || !with_ink || self.has_ink(layer, spot, now))
        };
        let [x, y] = own;
        is_on.then(|| self.seen_from().map_or(0.0, |v| v.depth(eval.space(layer.id, now).point([x, y, 0.0]))))
    }
}
