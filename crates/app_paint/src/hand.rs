use app_geom::Mat3;
use app_project::content::BrushStroke;

/// Steadies the hand: the brush follows the pointer at a distance and catches up.
#[derive(Debug, Clone, Copy)]
pub struct Smoother {
    follow: f64,
    /// A shorter move than this says nothing.
    shortest: f64,
    at: [f64; 3],
}

impl Smoother {
    /// `smoothing` 0..1. `pixel` = how big a pixel of the comp is in what is painted on. Points are x, y, pressure.
    pub fn new(smoothing: f64, pixel: f64, first: [f64; 3]) -> Self {
        Self { follow: 1.0 - smoothing * 0.93, shortest: pixel * 0.05, at: first }
    }

    /// Where the brush is when the pointer is at `to`. `None` = it did not move.
    pub fn to(&mut self, to: [f64; 3]) -> Option<[f64; 3]> {
        let ([x, y, pressure], [ax, ay, was]) = (to, self.at);
        if (x - ax).hypot(y - ay) < self.shortest {
            return None;
        }
        let near = |from: f64, to: f64, by: f64| from + (to - from) * by;
        // The pressure is never held back as much: a light touch must show at once.
        let pressed = near(was, pressure, self.follow.max(0.35));
        self.at = [near(ax, x, self.follow), near(ay, y, self.follow), pressed];
        Some(self.at)
    }

    /// The end of the stroke: where the pointer let go, not where the brush had come to.
    pub fn finish(&self, [x, y]: [f64; 2]) -> Option<[f64; 3]> {
        let [ax, ay, pressure] = self.at;
        ((x - ax).hypot(y - ay) > self.shortest).then_some([x, y, pressure])
    }
}

/// The same stroke in the pixels of something else, for paint that gets its layer when the pointer lets go.
#[must_use]
pub fn on_layer(stroke: &BrushStroke, to_layer: &Mat3) -> BrushStroke {
    let points = stroke.points.iter().map(|[x, y, pressure]| {
        let [x, y] = to_layer.point([*x, *y]);
        [x, y, *pressure]
    });
    // Its size is that where it begins: in space a layer is not the same size everywhere.
    let first = stroke.points.first().map_or([0.0; 2], |[x, y, _]| [*x, *y]);
    let [[ax, ay], [bx, by]] = [[1.0, 0.0], [0.0, 1.0]].map(|way| to_layer.moves(first, way));
    let scale = (ax * by - ay * bx).abs().sqrt();
    BrushStroke { points: points.collect(), size: stroke.size * scale, ..stroke.clone() }
}
