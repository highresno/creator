use crate::kept::Followed;
use app_solve::{Follower, Gray, LeaveOut, SolveFault};

/// About how many points each frame has.
const WANTED: usize = 700;

/// The film as the work needs it. Frames are counted as in the file.
pub trait Film: Sync {
    /// Its own size. The pictures may be smaller.
    fn size(&self) -> [u32; 2];
    fn gray(&self, frame: i64) -> Option<Gray>;
    /// What no point may be on in this frame, by places in the film's own pixels.
    fn left_out(&self, frame: i64) -> Option<Box<dyn LeaveOut + Sync + '_>>;
}

/// Finds points and follows them from the first to the last frame. `tell` hears how far it is, 0 to 1, and
/// says whether to go on.
pub fn follow(film: &dyn Film, [first, last]: [i64; 2], tell: &dyn Fn(f64) -> bool) -> Result<Followed, SolveFault> {
    let mut follower = Follower::new(WANTED);
    let [width, _] = film.size().map(f64::from);
    let count = (last - first + 1).max(1) as f64;
    let mut frames = Vec::new();
    for frame in first..=last {
        if !tell((frame - first) as f64 / count) {
            return Err(SolveFault::Stopped);
        }
        let picture = film.gray(frame).ok_or(SolveFault::Picture)?;
        let [small, _] = picture.size();
        let times = width / small as f64;
        let out = film.left_out(frame);
        let is_out = |at: [f64; 2]| out.as_ref().is_some_and(|out| out.is_out(at.map(|n| n * times)));
        let mut seen = follower.push(picture, &is_out).to_vec();
        seen.iter_mut().for_each(|s| s.at = s.at.map(|n| n * times));
        frames.push(seen);
    }
    Ok(Followed { first, size: film.size(), frames })
}
