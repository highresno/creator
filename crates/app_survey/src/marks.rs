//! Points of his own: he has said where they are in one frame or more, and they are followed from there to both sides.

use crate::film::Film;
use crate::kept::Followed;
use app_geom::Point;
use app_project::content::Survey;
use app_solve::{Seen, SolveFault, Steps};
use std::collections::BTreeMap;

type Marks = BTreeMap<u32, BTreeMap<i64, Point>>;

/// Where one was found, and how many frames from what he said.
type Found = BTreeMap<(i64, u32), (Point, i64)>;

/// Follows them through the film too, among the points it found by itself.
pub fn follow_own(
    film: &dyn Film,
    survey: &Survey,
    to: &mut Followed,
    tell: &dyn Fn(f64) -> bool,
) -> Result<(), SolveFault> {
    let marks = &survey.marks;
    if marks.is_empty() {
        return Ok(());
    }
    let last = to.first + to.frames.len() as i64 - 1;
    let ahead = one_way(film, marks, &mut (to.first..=last), &|part| tell(part / 2.0))?;
    let back = one_way(film, marks, &mut (to.first..=last).rev(), &|part| tell(0.5 + part / 2.0))?;
    let mut all = ahead;
    for (key, (at, far)) in back {
        let met = all.get(&key).map_or((at, far), |(other, other_far)| {
            // The nearer it is to what he said, the more it counts. In that frame itself both are what he said.
            let part = if far + other_far == 0 { 0.5 } else { *other_far as f64 / (far + other_far) as f64 };
            ([0, 1].map(|i| other[i] + (at[i] - other[i]) * part), far.min(*other_far))
        });
        all.insert(key, met);
    }
    for ((frame, point), (at, _)) in all {
        let own = usize::try_from(frame - to.first).ok().and_then(|f| to.frames.get_mut(f));
        own.into_iter().for_each(|seen| seen.push(Seen { point, at }));
    }
    Ok(())
}

fn one_way(
    film: &dyn Film,
    marks: &Marks,
    frames: &mut dyn ExactLength<Item = i64>,
    tell: &dyn Fn(f64) -> bool,
) -> Result<Found, SolveFault> {
    let count = frames.long().max(1) as f64;
    let width = f64::from(film.size()[0]);
    let mut found = Found::new();
    let mut now: BTreeMap<u32, (Point, i64)> = BTreeMap::new();
    let mut before: Option<Steps> = None;
    for (done, frame) in frames.enumerate() {
        if !tell(done as f64 / count) {
            return Err(SolveFault::Stopped);
        }
        let said = marks.iter().filter_map(|(point, at)| Some((*point, (*at.get(&frame)?, 0))));
        let said: Vec<_> = said.collect();
        // Nothing to follow yet: the film need not be read.
        if now.is_empty() && said.is_empty() {
            before = None;
            continue;
        }
        let picture = film.gray(frame).ok_or(SolveFault::Picture)?;
        let times = width / picture.size()[0] as f64;
        let steps = Steps::of(picture);
        let follow = |(at, far): &(Point, i64)| {
            let there = before.as_ref()?.follow(&steps, at.map(|n| n / times))?;
            Some((there.map(|n| n * times), far + 1))
        };
        now = now.iter().filter_map(|(point, one)| Some((*point, follow(one)?))).collect();
        now.extend(said);
        found.extend(now.iter().map(|(point, one)| ((frame, *point), *one)));
        before = Some(steps);
    }
    Ok(found)
}

/// Frames in either direction, and how many.
trait ExactLength: Iterator {
    fn long(&self) -> usize;
}

impl<I: Iterator> ExactLength for I {
    fn long(&self) -> usize {
        self.size_hint().0
    }
}
