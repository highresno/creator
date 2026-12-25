//! Pictures in a graph may cover different parts of the layer: a blur adds room, a Transform moves. Before two of them
//! meet they are laid on the same frame.

use super::Walk;
use crate::compose::Stage;
use crate::passes::{Onto, Passes, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A picture without anything in it yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub origin: [f64; 2],
    pub size: [u32; 2],
    pub detail: f64,
    pub loose: bool,
}

impl Hash for Frame {
    fn hash<H: Hasher>(&self, state: &mut H) {
        super::Exact(&[self.origin[0], self.origin[1], self.detail]).hash(state);
        (self.size, self.loose).hash(state);
    }
}

impl Frame {
    pub fn of(picture: &Picture) -> Self {
        let Picture { origin, detail, loose, .. } = *picture;
        Self { origin, size: picture.texture.size(), detail, loose }
    }

    pub fn around([left, top, right, bottom]: [f64; 4], detail: f64, loose: bool, passes: &Passes) -> Self {
        let (size, detail) = passes.fit([right - left, bottom - top], detail);
        Self { origin: [left, top], size, detail, loose }
    }

    /// Holds all of these.
    pub fn all(pictures: &[&Picture], passes: &Passes) -> Option<Self> {
        let first = Self::of(pictures.first()?);
        if pictures.iter().all(|p| Self::of(p) == first) {
            return Some(first);
        }
        let mut edges = pictures.first()?.edges();
        for more in pictures.iter().map(|p| p.edges()) {
            edges = [edges[0].min(more[0]), edges[1].min(more[1]), edges[2].max(more[2]), edges[3].max(more[3])];
        }
        let detail = pictures.iter().map(|p| p.detail).fold(0.0, f64::max);
        Some(Self::around(edges, detail, pictures.iter().any(|p| p.loose), passes))
    }

    pub fn holding(&self, texture: Arc<Texture>) -> Picture {
        Picture { texture, origin: self.origin, detail: self.detail, loose: self.loose }
    }

    pub fn covers(&self) -> [f64; 2] {
        self.size.map(|n| f64::from(n) / self.detail)
    }

    /// Where these edges are in it: the left top corner and the size, in uv.
    pub fn place_of(&self, [left, top, right, bottom]: [f64; 4]) -> [f64; 4] {
        let ([x, y], [w, h]) = (self.origin, self.covers());
        [(left - x) / w, (top - y) / h, (right - left) / w, (bottom - top) / h]
    }
}

impl Stage<'_> {
    /// The picture as it lies in this frame. Nothing outside it.
    pub(super) fn laid(&mut self, picture: &Picture, frame: &Frame) -> Arc<Texture> {
        let own = Frame::of(picture);
        if own.origin == frame.origin && own.size == frame.size && own.detail == frame.detail {
            return picture.texture.clone();
        }
        let texture = self.passes.room(frame.size);
        let place = frame.place_of(picture.edges());
        self.passes.draw(shader!("place"), &[place], &[&picture.texture], Onto::Nothing, &texture);
        texture
    }
}

impl Walk<'_, '_> {
    /// The layer's rectangle, as finely as what goes into the effect.
    pub(super) fn layer_frame(&self) -> Frame {
        Frame::around(self.site.around.area, self.incoming.picture.detail, false, self.stage.borrow().passes)
    }
}
