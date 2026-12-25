//! The camera and the empties of a scene, in the space of a comp, so flat layers can stand among what the scene shows.
//!
//! A comp: x to the right, y down, z away from you, in pixels. A scene: x to the right, y away, z up, in its own units.

use crate::fault::SceneFault;
use app_geom::space::{FILM_WIDTH, Space, Spot, View};
use serde::Deserialize;
use serde_json::Value;

/// One for each frame, from the first of the scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Tracks {
    camera: Vec<Lens>,
    things: Vec<Things>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Things {
    name: String,
    at: Vec<Sixteen>,
}

/// A matrix, row by row.
type Sixteen = [f64; 16];

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Lens {
    at: Sixteen,
    reach: f64,
    shift: [f64; 2],
    flat: bool,
    focus: Option<f64>,
    f_stop: f64,
}

/// How a scene lies in a comp: its middle in the middle of the comp, and so many pixels for one of its units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneSpace {
    pub size: [f64; 2],
    pub per_unit: f64,
}

/// A scene is most often built in metres. So a room is some comps wide.
pub(crate) const PER_UNIT: f64 = 100.0;

/// What each of our own axes is for a thing there.
type Axes = [Spot; 3];

/// The camera looks along its own z, with its y down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    pub place: Space,
    /// In mm on a film 36 mm wide, across the picture.
    pub focal: f64,
    /// How far to the right and down the lens moves what is seen, in widths and heights of the picture.
    pub shift: [f64; 2],
    /// It has no perspective. Then `focal` says nothing.
    pub is_flat: bool,
    /// How far away it is sharp, in pixels. `None` = everywhere.
    pub focus: Option<f64>,
    pub f_stop: f64,
}

impl Tracks {
    /// From what the program answers.
    pub fn of(answer: Value) -> Result<Self, SceneFault> {
        #[derive(Deserialize)]
        struct Answer {
            camera: Vec<Lens>,
            things: Vec<Things>,
        }
        let answer: Result<Answer, _> = serde_json::from_value(answer);
        answer.map(|a| Self { camera: a.camera, things: a.things }).map_err(|e| SceneFault::Failed(e.to_string()))
    }

    /// `wide`: how wide the picture of the scene is shown, as a part of the comp. It is made larger or smaller to fill a
    /// comp of another shape, and the lens must follow.
    pub fn camera(&self, space: SceneSpace, wide: f64) -> Vec<CameraPose> {
        let one = |lens @ Lens { shift: [x, y], .. }: &Lens| CameraPose {
            // Theirs looks against its own z, with its y up.
            place: space.place(&lens.at, [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]]),
            focal: lens.reach * FILM_WIDTH * wide,
            shift: [-x * wide, *y * wide],
            is_flat: lens.flat,
            focus: lens.focus.map(|f| f * space.per_unit),
            f_stop: lens.f_stop,
        };
        self.camera.iter().map(one).collect()
    }

    /// Whether it looks past its own middle, as a lens that is shifted does.
    pub(crate) fn is_shifted(&self) -> bool {
        self.camera.iter().any(|c| c.shift.iter().any(|n| n.abs() >= 1e-3))
    }

    /// The empties by the names they have in the scene.
    pub fn empties(&self, space: SceneSpace) -> impl Iterator<Item = (&str, Vec<Space>)> {
        // A thing that is not turned there is not turned here: its axes are named as those of the comp.
        let own = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
        let all = move |t: &Things| t.at.iter().map(|at| space.place(at, own)).collect();
        self.things.iter().map(move |t| (t.name.as_str(), all(t)))
    }
}

/// x stays, up becomes against y, away becomes z.
fn turned([x, y, z]: [f64; 3]) -> [f64; 3] {
    [x, -z, y]
}

impl SceneSpace {
    fn place(&self, m: &Sixteen, axes: Axes) -> Space {
        let [a, b, c, x, d, e, f, y, g, h, i, z, ..] = *m;
        let there = |[p, q, r]: Spot| turned([a * p + b * q + c * r, d * p + e * q + f * r, g * p + h * q + i * r]);
        let ([right, down, away], [x, y, z]) = (axes.map(there), turned([x, y, z]).map(|n| n * self.per_unit));
        let [w, h] = self.size;
        Space { x: right, y: down, z: away, at: [x + w / 2.0, y + h / 2.0, z] }
    }
}

impl CameraPose {
    /// What it sees in a comp of this size.
    pub fn view(&self, size: [f64; 2]) -> View {
        let mut view = View::from_place(&self.place, View::distance_for(self.focal, size[0]), size);
        let ([x, y], [right, down], [w, h]) = (view.middle, self.shift, size);
        view.middle = [x + right * w, y + down * h];
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: SceneSpace = SceneSpace { size: [1920.0, 1080.0], per_unit: 100.0 };

    #[test]
    fn what_is_not_turned_there_is_not_turned_here() {
        let at = [2.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0, 3.0, 0.0, 0.0, 0.0, 1.0];
        let tracks = Tracks { camera: vec![], things: vec![Things { name: "a".into(), at: vec![at] }] };
        let (name, poses) = tracks.empties(SPACE).next().unwrap();
        let wanted = Space { x: [2.0, 0.0, 0.0], at: [1060.0, 240.0, 200.0], ..Space::IDENTITY };
        assert_eq!((name, poses[0]), ("a", wanted));
    }
}
