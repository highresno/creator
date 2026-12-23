use crate::pool::Texture;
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
}

impl Picture {
    /// How much of the layer it covers, in pixels of the layer.
    pub fn covers(&self) -> [f64; 2] {
        self.texture.size().map(|n| f64::from(n) / self.detail)
    }
}
