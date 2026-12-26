//! The edge in the film's own detail, out of what was found and what the models of the edge say. The picture is about
//! 1920 pixels wide here, and all sizes are for that.

use crate::model::follow::Found;
use crate::pixels::Plane;

/// So far outside of what was found hair may still be.
const HAIR_OUT: f32 = 72.0;
/// So far inside there are no holes.
const HAIR_IN: f32 = 28.0;
/// The same for other things, whose edges are where they were found.
const SOFT: f32 = 14.0;
/// How much surer it is made of itself where the outline is to be sharp.
const CRISP: f32 = 4.0;

pub(crate) struct Around {
    /// Above 0 is in.
    sure: Plane,
    /// How far from what is in, and from what is out.
    out: Plane,
    inside: Plane,
    unit: f32,
}

impl Around {
    pub fn new(found: &Found, size: [usize; 2]) -> Self {
        let sure = found.plane().resized(size);
        let (out, inside) = (sure.distance(|v| v > 0.0), sure.distance(|v| v <= 0.0));
        let unit = size[0].max(size[1]) as f32 / 1920.0;
        // A small thing has a small edge.
        let area = sure.data.iter().filter(|v| **v > 0.0).count() as f32;
        let unit = unit.min(area.sqrt() / 200.0);
        Self { sure, out, inside, unit: unit.max(0.05) }
    }

    /// As it was found, where it is unsure too: only the outline itself is between in and out.
    pub fn sharp(&self) -> Plane {
        self.sure.map(|v| 1.0 / (1.0 + (-v * CRISP).exp()))
    }

    /// In or out, with small holes and cracks closed.
    pub fn whole(&self) -> Plane {
        let reach = 5.0 * self.unit;
        self.out
            .map(|far| f32::from(u8::from(far <= reach)))
            .distance(|v| v < 0.5)
            .map(|far| f32::from(u8::from(far > reach)))
    }

    /// What a model says about hair, kept to where the person is.
    pub fn hair(&self, edge: &Plane) -> Plane {
        let ([low, high], inner) = ([HAIR_OUT * 0.6, HAIR_OUT].map(|v| v * self.unit), HAIR_IN * self.unit);
        let mut out = edge.clone();
        for ((value, far), deep) in out.data.iter_mut().zip(&self.out.data).zip(&self.inside.data) {
            *value = (*value * (1.0 - step(low, high, *far))).max(step(inner * 0.5, inner, *deep));
        }
        out
    }

    /// 1 where it is in, 0 where it is out, a half where the edge is.
    pub fn known(&self) -> Plane {
        let reach = SOFT * self.unit;
        let data = self.out.data.iter().zip(&self.inside.data);
        let known = data.map(|(far, deep)| {
            if *far > reach {
                0.0
            } else if *deep > reach {
                1.0
            } else {
                0.5
            }
        });
        Plane::new(self.sure.size, known.collect())
    }

    /// How much of what one of them has the other has too. 1 = they agree.
    pub fn agrees(&self, edge: &Plane) -> f32 {
        let (mut both, mut any) = (0_u32, 0_u32);
        for (sure, edge) in self.sure.data.iter().zip(&edge.data) {
            let (a, b) = (*sure > 0.0, *edge > 0.5);
            both += u32::from(a && b);
            any += u32::from(a || b);
        }
        both as f32 / any.max(1) as f32
    }
}

fn step(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
