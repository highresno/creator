//! Where the camera stands in one frame, when the lens and the points in space are known.

use crate::lens::slopes;
use crate::{Lens, middle};
use nalgebra::{Matrix3, Matrix6, Rotation3, Vector2, Vector3, Vector6};

/// How the camera is turned (from space to itself), and where it is.
#[derive(Debug, Clone, Copy)]
pub struct Stand {
    pub turn: Matrix3<f64>,
    pub at: Vector3<f64>,
}

/// A point in space, and where it was seen.
pub type Pair = (Vector3<f64>, [f64; 2]);

impl Stand {
    /// How many pixels away from `at` a place is seen. Behind the camera is as far off as can be.
    pub fn off(&self, lens: &Lens, place: &Vector3<f64>, at: [f64; 2]) -> f64 {
        let seen = lens.seen((self.turn * (place - self.at)).into());
        seen.map_or(f64::INFINITY, |p| (p[0] - at[0]).hypot(p[1] - at[1]))
    }

    /// How many pixels off each of them is.
    pub fn missed(&self, lens: &Lens, pairs: &[Pair]) -> Vec<f64> {
        pairs.iter().map(|(place, at)| self.off(lens, place, *at)).collect()
    }

    /// From a guess close by. What does not fit counts for little.
    pub fn better(self, lens: &Lens, pairs: &[Pair]) -> Option<Self> {
        if pairs.len() < 6 {
            return None;
        }
        let mut now = self;
        for round in 0..40 {
            let doubt = middle(now.missed(lens, pairs).into_iter()).clamp(0.3, 50.0) * 2.0;
            let mut left = Matrix6::<f64>::zeros();
            let mut right = Vector6::<f64>::zeros();
            for (place, at) in pairs {
                let own = now.turn * (place - now.at);
                let Some(slopes) = slopes(lens, &own) else { continue };
                let missed = Vector2::from(*at) - slopes.seen;
                let weight = 1.0 / (1.0 + missed.norm_squared() / doubt / doubt).powi(2);
                let turns = slopes.place * -own.cross_matrix();
                let moves = -slopes.place * now.turn;
                let both = nalgebra::Matrix2x6::from_columns(&[
                    turns.column(0),
                    turns.column(1),
                    turns.column(2),
                    moves.column(0),
                    moves.column(1),
                    moves.column(2),
                ]);
                left += both.transpose() * both * weight;
                right += both.transpose() * missed * weight;
            }
            for i in 0..6 {
                left[(i, i)] *= 1.0 + 1e-6;
            }
            let change = left.cholesky()?.solve(&right);
            now.turn = Rotation3::new(change.fixed_rows::<3>(0).into_owned()).matrix() * now.turn;
            now.at += change.fixed_rows::<3>(3);
            if round > 3 && change.norm() < 1e-10 {
                break;
            }
        }
        now.at.iter().all(|v| v.is_finite()).then_some(now)
    }

    /// The line a pixel looks along, in space.
    fn line(&self, lens: &Lens, at: [f64; 2]) -> Vector3<f64> {
        (self.turn.transpose() * Vector3::from(lens.direction(at))).normalize()
    }
}

/// Where the lines from several places meet, as near as can be. `None` = they run beside each other, or meet behind.
pub fn meet(lens: &Lens, from: &[(Stand, [f64; 2])]) -> Option<Vector3<f64>> {
    let mut left = Matrix3::zeros();
    let mut right = Vector3::zeros();
    if widest(lens, from) < 0.3_f64.to_radians() {
        return None;
    }
    for (stand, at) in from {
        let line = stand.line(lens, *at);
        let flat = Matrix3::identity() - line * line.transpose();
        left += flat;
        right += flat * stand.at;
    }
    let place = left.try_inverse()? * right;
    from.iter().all(|(stand, at)| stand.off(lens, &place, *at) < 20.0).then_some(place)
}

/// The largest angle between the first line and any other, in radians.
pub fn widest(lens: &Lens, from: &[(Stand, [f64; 2])]) -> f64 {
    let Some((first, at)) = from.first() else { return 0.0 };
    let line = first.line(lens, *at);
    from.iter().map(|(stand, at)| stand.line(lens, *at).cross(&line).norm().min(1.0).asin()).fold(0.0, f64::max)
}
