//! One ray that is thrown back twice, and how much light is left of it. `rays.wgsl` in the engine does the same on the
//! graphics card.

use crate::design::Lens;

/// Beyond so many times the width of the glass nobody follows it.
const LOST: f64 = 1.6;

/// Where a ray came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Landed {
    pub at: [f64; 2],
    /// How far out it went on the glass, 1 = at the edge.
    pub glass: f64,
    /// The same at the iris, the farthest of the times it went by.
    pub iris: f64,
}

impl Landed {
    /// 1 = something was just about to stop it.
    pub fn edge(&self) -> f64 {
        self.glass.max(self.iris)
    }
}

/// A ray of the one colour that says where things are. `shape` = how far out a place in the iris is, counted in its radius.
pub(crate) struct Path<'a> {
    pub lens: &'a Lens,
    pub pair: [usize; 2],
    pub iris: f64,
    pub shape: &'a dyn Fn([f64; 2]) -> f64,
}

impl Path<'_> {
    /// From this place on the front glass, in this direction. `None` = it never comes to the film.
    pub fn follow(&self, [mut x, mut y]: [f64; 2], [mut dx, mut dy, mut dz]: [f64; 3]) -> Option<Landed> {
        let Self { lens, pair: [front, behind], .. } = *self;
        let count = lens.surfaces.len();
        let (mut z, mut at, mut is_back, mut thrown) = (0.0, 0_usize, false, 0);
        let (mut glass, mut iris) = (0.0_f64, 0.0_f64);
        for _ in 0..3 * count + 6 {
            let Some(surface) = lens.surfaces.get(at) else {
                let t = (lens.film - z) / dz;
                x += t * dx;
                y += t * dy;
                z = lens.film;
                if thrown > 0 || behind != count {
                    return Some(Landed { at: [x, y], glass, iris });
                }
                (thrown, is_back, dz, at) = (1, true, -dz, count - 1);
                continue;
            };
            let next = if is_back { at.checked_sub(1) } else { Some(at + 1) };
            let t = (surface.z - z) / dz;
            x += t * dx;
            y += t * dy;
            z = surface.z;
            if surface.is_iris {
                iris = iris.max((self.shape)([x / self.iris, y / self.iris]));
                at = next?;
                continue;
            }
            let (c, e) = (surface.curve, f64::from(u8::from(surface.is_round)));
            let (a, b, q) = (dx * dx + e * dy * dy + dz * dz, x * dx + e * y * dy, x * x + e * y * y);
            let g = dz - c * b;
            let hit = g * g - c * c * a * q;
            if hit < 0.0 {
                return None;
            }
            let t = c * q / (g + dz.signum() * hit.sqrt());
            x += t * dx;
            y += t * dy;
            z += t * dz;
            glass = glass.max(x.hypot(y) / surface.half);
            if glass > LOST {
                return None;
            }
            let mut out = [-c * x, -c * e * y, 1.0 - c * (z - surface.z)];
            let mut along = out[0] * dx + out[1] * dy + out[2] * dz;
            if (thrown == 0 && at == behind) || (thrown == 1 && at == front) {
                dx -= 2.0 * along * out[0];
                dy -= 2.0 * along * out[1];
                dz -= 2.0 * along * out[2];
                thrown += 1;
                is_back = !is_back;
                at = if is_back { at.checked_sub(1)? } else { at + 1 };
                continue;
            }
            let [before, after] = lens.middle.get(at).copied().unwrap_or([1.0; 2]);
            let bend = if is_back { after / before } else { before / after };
            if along < 0.0 {
                out = out.map(|n| -n);
                along = -along;
            }
            let left = 1.0 - bend * bend * (1.0 - along * along);
            if left < 0.0 {
                return None;
            }
            let more = left.sqrt() - bend * along;
            dx = bend * dx + more * out[0];
            dy = bend * dy + more * out[1];
            dz = bend * dz + more * out[2];
            at = next?;
        }
        None
    }
}

/// A coating of glass: `amount` 0 = none, 0.5 = one layer, as from about 1940, 1 = the many layers of today. `wave` = the
/// colour it takes away the most of, in thousandths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coating {
    pub amount: f64,
    pub wave: f64,
}

/// How much one layer between two others throws back of what comes straight at it.
fn layer(from: f64, layer: f64, to: f64, made_for: f64, wave: f64) -> f64 {
    let (a, b) = ((from - layer) / (from + layer), (layer - to) / (layer + to));
    let turned = 2.0 * a * b * (std::f64::consts::PI * made_for / wave).cos();
    (a * a + b * b + turned) / (1.0 + a * a * b * b + turned)
}

impl Lens {
    /// How much of the light a surface throws back.
    pub(crate) fn thrown_back(&self, at: usize, wave: f64, coating: Coating) -> f64 {
        let Some(surface) = self.surfaces.get(at) else { return 0.05 };
        let [from, to] = self.indices(at, wave);
        // Glued together, and never coated.
        if from.min(to) > 1.2 {
            return ((from - to) / (from + to)).powi(2);
        }
        let made_for = coating.wave * surface.tint;
        let one = layer(from, 1.38, to, made_for, wave);
        if coating.amount < 0.5 {
            let bare = layer(from, from, to, made_for, wave);
            return bare + (one - bare) * coating.amount * 2.0;
        }
        let many = layer(from, (from * to).sqrt(), to, made_for, wave) * 0.6 + 0.0008;
        one + (many - one) * (coating.amount * 2.0 - 1.0)
    }
}
