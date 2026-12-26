//! Works out how the camera moved in a film, from points that were followed through it.
//!
//! [`Follower`] finds the points by itself. [`solve`] takes them, and whatever was placed by hand, and gives the lens, where
//! the camera was in each frame, and where the points are in space. It knows nothing of projects, films or the window.
//!
//! Space here: x to the right, y down, z away from who looks, as in a comp. How large it is nobody can know from a film
//! alone: it is made so that the points are about 1 away from the first camera, which stands in the middle and looks along z.

mod follow;
mod gray;
mod lay;
mod lens;
mod moving;
mod picks;
mod stand;
mod turning;

pub use follow::{Follower, LeaveOut, Seen};
pub use gray::{Gray, Steps};
pub use lay::{Lay, Room};
pub use lens::Lens;

use nalgebra::{Matrix3, Point3, Vector3};
use std::collections::BTreeSet;

/// Why there is no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveFault {
    /// Too small, or not the size it says.
    Picture,
    /// Fewer than two frames.
    TooShort,
    /// Not enough points stay long enough to say anything.
    TooFewPoints,
    /// The points do not agree on one camera.
    NoAgreement,
    /// He stopped it.
    Stopped,
}

/// What was seen in each frame, and what the solver must know about it.
#[derive(Debug, Clone, Default)]
pub struct Sight {
    /// Width and height of the picture the points are counted in.
    pub size: [f64; 2],
    pub frames: Vec<Vec<Seen>>,
    /// Points he placed himself. They are never thrown away.
    pub by_hand: BTreeSet<u32>,
}

/// Where the camera was, and how it was turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub at: [f64; 3],
    /// Its own right, down and forward, as directions in space.
    pub axes: [[f64; 3]; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub point: u32,
    /// For a camera that only turned: a direction, 1 long.
    pub at: [f64; 3],
    /// How far off it is in the picture, in pixels, in the middle one of its frames.
    pub error: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// It went somewhere, so distances are known.
    Moved,
    /// It stood on a tripod. Nothing can be said about distances.
    Turned,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    pub motion: Motion,
    pub lens: Lens,
    /// One for each frame. `None` = too little to see there.
    pub poses: Vec<Option<Pose>>,
    /// How far off the points are in each frame, in pixels: half of them are better than this.
    pub errors: Vec<Option<f64>>,
    pub places: Vec<Place>,
    /// From how different angles the points were seen, in degrees: one in four was seen from more. Under 1 the distances are
    /// not to be trusted.
    pub angle: f64,
}

/// Works it out. `is_stopped` is asked now and then.
pub fn solve(sight: &Sight, is_stopped: &(dyn Fn() -> bool + Sync)) -> Result<Solved, SolveFault> {
    if sight.frames.len() < 2 {
        return Err(SolveFault::TooShort);
    }
    let picks = picks::picks(sight);
    let turned = turning::solve(sight, &picks);
    if is_stopped() {
        return Err(SolveFault::Stopped);
    }
    let moved = moving::solve(sight, &picks, is_stopped);
    if is_stopped() {
        return Err(SolveFault::Stopped);
    }
    match (turned, moved) {
        (Ok(turned), Ok(moved)) => {
            // A camera that moves explains a tripod too, with distances it made up. So the simple answer wins when it is as good.
            Ok(if explains_as_well(&turned, &moved) { turned } else { moved })
        }
        (Ok(turned), Err(_)) if middle(turned.errors.iter().flatten().copied()) < 1.0 => Ok(turned),
        (_, moved) => moved,
    }
}

fn explains_as_well(simple: &Solved, full: &Solved) -> bool {
    let error = |s: &Solved| middle(s.errors.iter().flatten().copied());
    let frames = |s: &Solved| s.poses.iter().flatten().count();
    error(simple) < error(full) * 1.4 + 0.08 && frames(simple) * 10 >= frames(full) * 9
}

/// The one in the middle. Nothing gives infinity: no answer is not a good answer.
fn middle(values: impl Iterator<Item = f64>) -> f64 {
    let mut all: Vec<f64> = values.filter(|v| v.is_finite()).collect();
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(f64::INFINITY)
}

/// `turn` takes a direction in space to one in the camera.
fn pose_of(turn: &Matrix3<f64>, at: Vector3<f64>) -> Pose {
    let row = |i: usize| [turn[(i, 0)], turn[(i, 1)], turn[(i, 2)]];
    Pose { at: at.into(), axes: [row(0), row(1), row(2)] }
}

impl Pose {
    /// A place in space, as the camera has it: how far to its right, down and forward.
    pub fn from_here(&self, place: [f64; 3]) -> [f64; 3] {
        let away = Point3::from(place) - Point3::from(self.at);
        self.axes.map(|axis| Vector3::from(axis).dot(&away))
    }
}
