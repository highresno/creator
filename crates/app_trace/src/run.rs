//! Follows a surface through a film: from a picture he has vouched for towards the next one, or to where he stopped it.

use crate::fit::one;
use crate::surface::{Pictures, Reference, Sight, Solved, Subject, Surface, apart};
use app_geom::Mat3;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Less sure than this: it is lost, and what lies between the last and the next sure frame is filled straight across.
pub const LOST: f64 = 0.16;
/// From here on it is good enough to go on from when the pictures he vouched for no longer look like it.
const STEADY: f64 = 0.55;
/// Less than this from those, and the last steady picture has a say.
const WEAK: f64 = 0.4;

/// Where it lies in a frame, vouched for: the frame it was drawn in, or one he has put right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    pub frame: i64,
    /// From the frame it was drawn in to this one.
    pub pose: Mat3,
}

/// What has been found out about a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    pub frame: i64,
    pub pose: Mat3,
    /// 0 = it was not seen.
    pub sure: f64,
}

/// What is to be done.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    /// All of them, sorted by frame.
    pub anchors: Vec<Anchor>,
    /// About where it is, where something is known from before.
    pub about: BTreeMap<i64, Mat3>,
    /// Each way that is to be gone: from an anchor or a frame that is known, to this frame, both with.
    pub legs: Vec<Leg>,
    /// He pulled this one into place by hand: first it is laid exactly.
    pub lay: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leg {
    pub from: i64,
    pub to: i64,
}

/// Goes on until all is done, or `tell` says no.
pub fn run<P: Pictures>(
    subject: &Subject,
    film: [f64; 2],
    mut work: Work,
    pictures: &mut P,
    tell: &mut dyn FnMut(Told) -> bool,
) -> Result<(), P::Fault> {
    let Some(surface) = Surface::new(subject.clone(), film) else { return Ok(()) };
    if let Some(laid) = work.lay
        && let Some(new) = lay(&surface, &work, laid, pictures)?
    {
        work.anchors.iter_mut().filter(|a| a.frame == laid).for_each(|a| a.pose = new);
        if !tell(Told::Laid(Anchor { frame: laid, pose: new })) {
            return Ok(());
        }
    }
    for leg in &work.legs {
        if !go(&surface, &work, *leg, pictures, tell)? {
            break;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// The one he pulled into place lies here exactly.
    Laid(Anchor),
    /// One frame, and those before it that were filled in because of it.
    Found(Vec<Found>),
}

/// The nearest one on each side, this frame not among them.
fn beside(anchors: &[Anchor], frame: i64) -> [Option<Anchor>; 2] {
    let before = anchors.iter().rev().find(|a| a.frame < frame).copied();
    [before, anchors.iter().find(|a| a.frame > frame).copied()]
}

/// The hand is a little off, always. When what is seen lies close to where he put it, that is what he meant.
fn lay<P: Pictures>(surface: &Surface, work: &Work, at: i64, pictures: &mut P) -> Result<Option<Mat3>, P::Fault> {
    const CLOSE: f64 = 8.0;
    let Some(own) = work.anchors.iter().find(|a| a.frame == at) else { return Ok(None) };
    let sight = pictures.sight(at)?;
    let mut best: Option<Solved> = None;
    for other in beside(&work.anchors, at).into_iter().flatten() {
        let mut reference = surface.reference(other.frame, &*pictures.sight(other.frame)?, other.pose);
        let found = surface.found(&mut reference, &sight, own.pose);
        best = found.into_iter().chain(best).max_by(|a, b| a.sure.total_cmp(&b.sure));
    }
    let good = best.filter(|s| s.sure >= WEAK && apart(&surface.corners(), &own.pose, &s.pose) < CLOSE);
    Ok(good.map(|s| s.pose))
}

/// The last picture where it was surely seen.
struct Steady {
    frame: i64,
    pose: Mat3,
    sight: Arc<Sight>,
    reference: Option<Reference>,
}

/// `Ok(false)` = he stopped it.
fn go<P: Pictures>(
    surface: &Surface,
    work: &Work,
    leg: Leg,
    pictures: &mut P,
    tell: &mut dyn FnMut(Told) -> bool,
) -> Result<bool, P::Fault> {
    let step = if leg.to < leg.from { -1 } else { 1 };
    let known = |frame: i64| {
        let vouched = work.anchors.iter().find(|a| a.frame == frame).map(|a| a.pose);
        vouched.or_else(|| work.about.get(&frame).copied())
    };
    let Some(mut last) = known(leg.from) else { return Ok(true) };
    let middle = leg.from + step;
    let sides = beside(&work.anchors, middle);
    // The one it starts at lies on the side it comes from.
    let vouched = work.anchors.iter().find(|a| a.frame == leg.from).copied();
    let sides = if step > 0 { [vouched.or(sides[0]), sides[1]] } else { [sides[0], vouched.or(sides[1])] };
    let mut references = Vec::new();
    for side in sides.into_iter().flatten() {
        references.push(surface.reference(side.frame, &*pictures.sight(side.frame)?, side.pose));
    }
    let mut steady: Option<Steady> = None;
    let mut before: Option<Mat3> = None;
    let mut lost: Vec<i64> = Vec::new();
    let mut seen = last;
    let mut frame = leg.from;
    while frame != leg.to {
        frame += step;
        if work.anchors.iter().any(|a| a.frame == frame) {
            break;
        }
        let sight = pictures.sight(frame)?;
        // Where it was found before is nearer the truth than where it was in the frame before this.
        let mut guesses = vec![known(frame).unwrap_or(last)];
        guesses.extend(before.and_then(|old| Some(one(last.after(&old.inverse()?).after(&last)))));
        if lost.is_empty() {
            guesses.push(last)
        };
        let mut found = None;
        for guess in guesses {
            found = by_all(surface, &mut references, &sight, frame, guess);
            if found.is_some_and(|f| f.sure >= WEAK) {
                break;
            }
        }
        if found.is_none_or(|f| f.sure < WEAK) {
            let helped = steady.as_mut().and_then(|s| s.found(surface, &sight, last));
            let other = helped.map(|s| Solved { sure: s.sure * 0.8, ..s });
            found = found.into_iter().chain(other).max_by(|a, b| a.sure.total_cmp(&b.sure));
        }
        if !lost.is_empty() && found.is_none_or(|f| f.sure < WEAK) {
            let near = references.iter_mut().min_by_key(|r| r.frame.abs_diff(frame));
            found = near.and_then(|r| {
                let about = surface.searched(r, &sight, last)?;
                surface.found(r, &sight, about)
            });
        }
        // Once it is lost, it takes more to believe that it is back.
        let enough = if lost.is_empty() { LOST } else { WEAK };
        let news = match found.filter(|f| f.sure >= enough) {
            Some(Solved { pose, sure }) => {
                let many = lost.len() as f64 + 1.0;
                let between = std::mem::take(&mut lost).into_iter().enumerate().map(|(i, frame)| Found {
                    frame,
                    pose: surface.mixed(&seen, &pose, (i as f64 + 1.0) / many),
                    sure: 0.0,
                });
                let mut news: Vec<_> = between.collect();
                news.push(Found { frame, pose, sure });
                before = news.len().eq(&1).then_some(last);
                (last, seen) = (pose, pose);
                if sure >= STEADY {
                    steady = Some(Steady { frame, pose, sight, reference: None });
                }
                news
            }
            None => {
                lost.push(frame);
                before = None;
                // It lies still until it is seen again, or goes as it went before he put it right.
                last = known(frame).unwrap_or(last);
                vec![Found { frame, pose: last, sure: 0.0 }]
            }
        };
        if !tell(Told::Found(news)) {
            return Ok(false);
        }
    }
    // Lost all the way to the next one that is vouched for.
    if let Some(end) = work.anchors.iter().find(|a| a.frame == frame).filter(|_| !lost.is_empty()) {
        let many = lost.len() as f64 + 1.0;
        let fill = lost.into_iter().enumerate().map(|(i, frame)| Found {
            frame,
            pose: surface.mixed(&seen, &end.pose, (i as f64 + 1.0) / many),
            sure: 0.0,
        });
        return Ok(tell(Told::Found(fill.collect())));
    }
    Ok(true)
}

impl Steady {
    fn found(&mut self, surface: &Surface, sight: &Sight, guess: Mat3) -> Option<Solved> {
        let (frame, own, pose) = (self.frame, &self.sight, self.pose);
        let reference = self.reference.get_or_insert_with(|| surface.reference(frame, own, pose));
        surface.found(reference, sight, guess)
    }
}

/// Each picture he vouched for says where it is. The nearer in time, the more it has to say: so it goes evenly from one
/// to the next, and lies exactly at both.
fn by_all(surface: &Surface, references: &mut [Reference], sight: &Sight, frame: i64, guess: Mat3) -> Option<Solved> {
    let said: Vec<_> = references.iter_mut().map(|r| (r.frame, surface.found(r, sight, guess))).collect();
    match said.as_slice() {
        [(a, Some(one)), (b, Some(other))] => {
            let part = (frame - a) as f64 / (b - a).max(1) as f64;
            let (near, far) = ((1.0 - part) * one.sure, part * other.sure);
            let share = far / (near + far).max(1e-9);
            let sure = one.sure * (1.0 - share) + other.sure * share;
            Some(Solved { pose: surface.mixed(&one.pose, &other.pose, share), sure })
        }
        _ => said.into_iter().filter_map(|(_, found)| found).max_by(|a, b| a.sure.total_cmp(&b.sure)),
    }
}
