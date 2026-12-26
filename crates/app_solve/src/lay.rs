//! How what was worked out lies in the space of a comp: what is floor, what is its middle and how large it is.

use crate::{Pose, Solved};
use nalgebra::{Matrix3, Vector3};

/// What he said about the room. Points that were not found again are passed over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Room {
    /// Three or more that lie on the floor. The first of them becomes the middle of the comp.
    pub floor: Vec<u32>,
    /// Two points, and how many pixels of the comp there are between them.
    pub length: Option<([u32; 2], f64)>,
}

/// From the space of the solver to that of a comp, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lay {
    /// For a thing in the new space, by the axes of the old.
    turn: Matrix3<f64>,
    scale: f64,
    /// What ends up at `to`.
    from: Vector3<f64>,
    to: Vector3<f64>,
}

impl Lay {
    /// `size` = the comp. `away` = how far from a plain camera with this lens the comp fills its picture.
    pub fn of(solved: &Solved, room: &Room, size: [f64; 2], away: f64) -> Self {
        let place = |point: &u32| solved.places.iter().find(|p| p.point == *point).map(|p| Vector3::from(p.at));
        let middle = Vector3::new(size[0] / 2.0, size[1] / 2.0, 0.0);
        let scale = room.length.and_then(|([a, b], long)| {
            let far = (place(&a)? - place(&b)?).norm();
            (far > 1e-9 && long > 0.0).then(|| long / far)
        });
        let scale = scale.unwrap_or(away);
        let floor: Vec<_> = room.floor.iter().filter_map(place).collect();
        let first = solved.poses.iter().flatten().next();
        let turn = first.and_then(|camera| level(&floor, camera));
        match (turn, floor.first()) {
            (Some(turn), Some(from)) => Self { turn, scale, from: *from, to: middle },
            // What is about as far away as most points then lies where a new layer does.
            _ => Self { turn: Matrix3::identity(), scale, from: Vector3::z(), to: middle },
        }
    }

    /// Where the axes of the old space point in the new one, how much larger it is, and which place of the old one ends
    /// up where.
    pub fn parts(&self) -> ([[f64; 3]; 3], f64, [[f64; 3]; 2]) {
        let axes = [0, 1, 2].map(|i| self.turn.column(i).into_owned().into());
        (axes, self.scale, [self.from.into(), self.to.into()])
    }

    pub fn place(&self, at: [f64; 3]) -> [f64; 3] {
        (self.to + self.turn * (Vector3::from(at) - self.from) * self.scale).into()
    }

    pub fn pose(&self, pose: &Pose) -> Pose {
        Pose { at: self.place(pose.at), axes: pose.axes.map(|axis| (self.turn * Vector3::from(axis)).into()) }
    }
}

/// Turns the room so that the floor lies flat, below the camera, and away is still away from the first camera.
fn level(floor: &[Vector3<f64>], camera: &Pose) -> Option<Matrix3<f64>> {
    let count = floor.len();
    if count < 3 {
        return None;
    }
    let middle = floor.iter().sum::<Vector3<f64>>() / count as f64;
    let spread = floor.iter().map(|p| (p - middle) * (p - middle).transpose()).sum::<Matrix3<f64>>();
    let parts = spread.symmetric_eigen();
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| parts.eigenvalues[*a].total_cmp(&parts.eigenvalues[*b]));
    // On one line they do not say how the floor leans.
    if parts.eigenvalues[order[1]] < parts.eigenvalues[order[2]] * 1e-4 {
        return None;
    }
    let mut down = parts.eigenvectors.column(order[0]).into_owned();
    if down.dot(&(middle - Vector3::from(camera.at))) < 0.0 {
        down = -down;
    }
    // Looking straight down, up in the picture is away.
    let [_, camera_down, forward] = camera.axes.map(Vector3::from);
    let flat = |v: Vector3<f64>| v - down * v.dot(&down);
    let away = if flat(forward).norm() > 0.1 { flat(forward) } else { -flat(camera_down) };
    let away = away.try_normalize(1e-9)?;
    let right = down.cross(&away);
    Some(Matrix3::from_rows(&[right.transpose(), down.transpose(), away.transpose()]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lens, Motion, Place};

    fn solved() -> Solved {
        // A camera 2 above a floor, looking 30 degrees down.
        let (sin, cos) = 30.0_f64.to_radians().sin_cos();
        let camera = Pose { at: [0.0; 3], axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] };
        let from_room = |[x, y, z]: [f64; 3]| [x, y * cos - z * sin, y * sin + z * cos];
        let spots = [[0.0, 2.0, 3.0], [1.0, 2.0, 3.0], [0.0, 2.0, 5.0], [1.0, 1.0, 4.0]].map(from_room);
        let places = (0..).zip(spots).map(|(point, at)| Place { point, at, error: 0.1 }).collect();
        let lens = Lens { size: [100.0; 2], reach: 100.0, bend: [0.0; 2] };
        Solved { motion: Motion::Moved, lens, poses: vec![Some(camera)], errors: vec![Some(0.1)], places, angle: 9.0 }
    }

    fn near(a: [f64; 3], b: [f64; 3]) {
        assert!((Vector3::from(a) - Vector3::from(b)).norm() < 1e-6, "{a:?} {b:?}");
    }

    #[test]
    fn the_floor_lies_flat_and_as_large_as_he_says() {
        let solved = solved();
        let room = Room { floor: vec![0, 1, 2], length: Some(([0, 1], 100.0)) };
        let lay = Lay::of(&solved, &room, [1920.0, 1080.0], 500.0);
        let at = |n: usize| lay.place(solved.places[n].at);
        near(at(0), [960.0, 540.0, 0.0]);
        near(at(1), [1060.0, 540.0, 0.0]);
        near(at(2), [960.0, 540.0, 200.0]);
        // Up is less y, and the camera is up there.
        near(at(3), [1060.0, 440.0, 100.0]);
        near(lay.place([0.0; 3]), [960.0, 340.0, -300.0]);
    }

    #[test]
    fn with_nothing_said_the_first_camera_looks_as_a_new_one_does() {
        let solved = solved();
        // Points on a line, and one that is gone, say nothing about a floor.
        let room = Room { floor: vec![0, 1, 77], length: None };
        let lay = Lay::of(&solved, &room, [1920.0, 1080.0], 500.0);
        near(lay.place([0.0; 3]), [960.0, 540.0, -500.0]);
        near(lay.place([0.0, 0.0, 1.0]), [960.0, 540.0, 0.0]);
    }
}
