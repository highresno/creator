use nalgebra::{Matrix2, Matrix2x3, Vector2, Vector3};

/// The lens the film was made with, as it bends the picture.
///
/// Everything is counted from the middle of the picture. A direction `(x, y, 1)` is seen at
/// `reach * (1 + bend[0] * r² + bend[1] * r⁴) * (x, y)`, where `r² = x² + y²`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lens {
    pub size: [f64; 2],
    /// The focal length, in pixels of `size`.
    pub reach: f64,
    pub bend: [f64; 2],
}

impl Lens {
    /// In mm on a film 36 mm wide, across the picture: what a camera layer counts in.
    pub fn focal(&self, film_width: f64) -> f64 {
        self.reach / self.size[0].max(1.0) * film_width
    }

    /// How much farther out than on a straight picture the film has its corners, as a part: by the square of how far from
    /// the middle, and by the fourth power. What the effect that straightens a film asks for.
    pub fn bend_at_corner(&self) -> [f64; 2] {
        let far = (self.size[0].hypot(self.size[1]) / 2.0 / self.reach).powi(2);
        [self.bend[0] * far, self.bend[1] * far * far]
    }

    /// The same lens from what `bend_at_corner` gives.
    pub fn with_corner(size: [f64; 2], reach: f64, [bend, edge]: [f64; 2]) -> Self {
        let far = (size[0].hypot(size[1]) / 2.0 / reach).powi(2);
        Self { size, reach, bend: [bend / far, edge / (far * far)] }
    }

    /// Where something is seen. `None` = it is behind.
    pub fn seen(&self, [x, y, z]: [f64; 3]) -> Option<[f64; 2]> {
        if z <= 1e-9 {
            return None;
        }
        let (x, y) = (x / z, y / z);
        let far = x * x + y * y;
        let scale = self.reach * (1.0 + self.bend[0] * far + self.bend[1] * far * far);
        Some([self.size[0] / 2.0 + scale * x, self.size[1] / 2.0 + scale * y])
    }

    /// Which way a pixel looks, with z = 1.
    pub fn direction(&self, at: [f64; 2]) -> [f64; 3] {
        let bent = [0, 1].map(|i| (at[i] - self.size[i] / 2.0) / self.reach);
        let far = bent[0].hypot(bent[1]);
        let mut straight = far;
        for _ in 0..20 {
            let r2 = straight * straight;
            let value = straight * (1.0 + self.bend[0] * r2 + self.bend[1] * r2 * r2) - far;
            let slope = 1.0 + 3.0 * self.bend[0] * r2 + 5.0 * self.bend[1] * r2 * r2;
            // Past here the lens would fold the picture over itself.
            if slope < 0.05 {
                break;
            }
            straight -= value / slope;
            if value.abs() < 1e-13 {
                break;
            }
        }
        let scale = if far > 1e-12 { straight / far } else { 1.0 };
        [bent[0] * scale, bent[1] * scale, 1.0]
    }
}

/// How a place in front of the camera moves in the picture when it, the focal length or the bend changes.
pub struct Slopes {
    pub seen: Vector2<f64>,
    pub place: Matrix2x3<f64>,
    pub lens: Matrix2<f64>,
}

pub fn slopes(lens: &Lens, p: &Vector3<f64>) -> Option<Slopes> {
    let seen = Vector2::from(lens.seen((*p).into())?);
    let (x, y) = (p.x / p.z, p.y / p.z);
    let far = x * x + y * y;
    let scale = 1.0 + lens.bend[0] * far + lens.bend[1] * far * far;
    let grows = 2.0 * (lens.bend[0] + 2.0 * lens.bend[1] * far);
    let flat = Matrix2::new(scale + grows * x * x, grows * x * y, grows * x * y, scale + grows * y * y) * lens.reach;
    let place = flat * Matrix2x3::new(1.0, 0.0, -x, 0.0, 1.0, -y) / p.z;
    let bend = lens.reach * far;
    Some(Slopes { seen, place, lens: Matrix2::new(scale * x * lens.reach, bend * x, scale * y * lens.reach, bend * y) })
}

#[cfg(test)]
mod tests {
    use super::Lens;

    const LENS: Lens = Lens { size: [1920.0, 1080.0], reach: 1400.0, bend: [-0.12, 0.05] };

    #[test]
    fn a_pixel_looks_back_to_where_it_is_seen() {
        for at in [[960.0, 540.0], [0.0, 0.0], [1700.0, 20.0]] {
            let again = LENS.seen(LENS.direction(at)).unwrap_or_default();
            assert!((again[0] - at[0]).hypot(again[1] - at[1]) < 1e-6, "{at:?} {again:?}");
        }
    }

    #[test]
    fn the_bend_at_the_corner_is_what_the_lens_does_there() {
        let straight = [960.0 / 1400.0, 540.0 / 1400.0, 1.0];
        let seen = LENS.seen(straight).unwrap_or_default();
        let [bend, edge] = LENS.bend_at_corner();
        let again = Lens::with_corner(LENS.size, LENS.reach, [bend, edge]);
        assert!(again.bend.iter().zip(LENS.bend).all(|(a, b)| (a - b).abs() < 1e-12), "{again:?}");
        assert!(((seen[0] - 960.0) / 960.0 - (1.0 + bend + edge)).abs() < 1e-9);
    }
}
