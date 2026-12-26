use crate::recorded::Texture;
use std::sync::Arc;

/// Something drawn, and which part of its layer (or comp) it covers. An effect may need room outside the layer, and a
/// picture may be drawn smaller than it is while he works, so never assume that one texel is one pixel.
#[derive(Debug, Clone)]
pub struct Picture {
    pub texture: Arc<Texture>,
    /// Where its top left corner is, in pixels of the layer.
    pub origin: [f64; 2],
    /// Texels for each pixel of the layer: 1 is full size, 0.5 is half.
    pub detail: f64,
    /// It has left the rectangle of its layer (moved by an effect), so nothing is cut or drawn out at that rectangle.
    pub loose: bool,
}

impl Picture {
    pub(crate) fn new(texture: Arc<Texture>, origin: [f64; 2], detail: f64) -> Self {
        Self { texture, origin, detail, loose: false }
    }

    /// Left, top, right, bottom, in pixels of the layer.
    pub(crate) fn edges(&self) -> [f64; 4] {
        let ([x, y], [w, h]) = (self.origin, self.covers());
        [x, y, x + w, y + h]
    }

    /// How much of the layer it covers, in pixels of the layer.
    pub fn covers(&self) -> [f64; 2] {
        self.texture.size().map(|n| f64::from(n) / self.detail)
    }

    /// How a shader finds its place in this picture of numbers (`number_in_map`) when it draws what starts at `origin` and
    /// covers this much: where this lies in it, and which part of this counts.
    pub(crate) fn as_numbers(&self, (origin, covers): ([f64; 2], [f64; 2]), area: [f64; 4]) -> [[f64; 4]; 2] {
        let place = |[l, t, r, b]: [f64; 4], [x, y]: [f64; 2], [w, h]: [f64; 2]| {
            [(l - x) / w, (t - y) / h, (r - l) / w, (b - t) / h]
        };
        let own @ [left, top, right, bottom] = self.edges();
        let inside = [left.max(area[0]), top.max(area[1]), right.min(area[2]), bottom.min(area[3])];
        let inside = if inside[0] < inside[2] && inside[1] < inside[3] { inside } else { own };
        let [x, y, w, h] = place(inside, self.origin, self.covers());
        let [across, down] = self.texture.size().map(|n| 0.5 / f64::from(n));
        [place(own, origin, covers), [x + across, y + down, x + w - across, y + h - down]]
    }
}
