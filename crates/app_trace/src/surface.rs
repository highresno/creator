//! What is followed: an area of any shape on something flat, places of his own on it, or both.
//!
//! It is always looked at straightened out, as it lies in the picture it was drawn in, and always beside the pictures he
//! has vouched for, never beside the one before. So nothing adds up over a long film.

use crate::fit::{Choice, Match, Motion, agreed, between, one};
use crate::flow::{Pyramid, find_surely};
use crate::gray::{Film, Gray};
use crate::search::Small;
use app_geom::{Mat3, Point};
use rayon::prelude::*;
use std::sync::Arc;

/// So long is the longest side of the straightened picture at most.
const LONGEST: f64 = 480.0;
/// Something small is looked at larger than it is, but not more than this.
const LARGEST: f64 = 2.0;
/// Around the area, so what lies at its edge has something around it.
const MARGIN: f64 = 16.0;
/// Around places of his own, in pixels of the film, when there is no area.
const AROUND: f64 = 60.0;
/// About so many places are looked for on the area.
const PLACES: f64 = 260.0;
/// From the middle to the side of what is looked at around each of them, and around one of his own.
const WINDOW: i32 = 12;
const OWN_WINDOW: i32 = 15;
/// One of his own counts as much as so many others.
const OWN_WEIGHT: f64 = 8.0;
/// So far off, in pixels of the straightened picture, something may be and still go along.
const OFF: f64 = 1.5;
/// Looks on end that must ask for a freer movement before it always has it. One may be mistaken.
const PATIENCE: usize = 8;

/// What is to be followed, in pixels of the film as it lies in the frame it was drawn in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Subject {
    /// Outlines that are closed. What is in any of them counts.
    pub area: Vec<Vec<Point>>,
    /// Places of his own.
    pub points: Vec<Point>,
    /// `None` = the simplest that explains what is seen.
    pub motion: Option<Motion>,
}

/// One picture of the film, and what in it is in the way (1 = it must not be looked at).
#[derive(Debug, Clone)]
pub struct Sight {
    pub film: Film,
    pub hidden: Option<Film>,
}

pub struct Surface {
    subject: Subject,
    /// From the straightened picture to the frame it was drawn in.
    pub(crate) to_base: Mat3,
    pub(crate) size: [usize; 2],
    /// 1 = on the area.
    pub(crate) inside: Gray,
    grid: Vec<Point>,
    /// See `Choice`.
    alike: f64,
    own: Vec<Point>,
}

/// A picture he has vouched for, or one that serves as such.
pub struct Reference {
    pub frame: i64,
    pub pose: Mat3,
    look: Look,
    pub(crate) small: Small,
    /// How freely it has had to move so far. It never goes back, or it would jump between two answers.
    freedom: Motion,
    /// So many pictures on end have asked for more.
    asked: usize,
}

struct Look {
    area: Option<Pyramid>,
    own: Option<Pyramid>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solved {
    pub pose: Mat3,
    /// 0 = lost, 1 = all of it agrees.
    pub sure: f64,
}

impl Surface {
    /// `None` = there is nothing to follow.
    pub fn new(subject: Subject, film: [f64; 2]) -> Option<Self> {
        let drawn: Vec<Point> = subject.area.iter().filter(|o| o.len() > 2).flatten().copied().collect();
        let around = if drawn.is_empty() { AROUND } else { 0.0 };
        let own = subject.points.iter().flat_map(|[x, y]| [[x - around, y - around], [x + around, y + around]]);
        let mut all = drawn.iter().copied().chain(own).filter(|p| p.iter().all(|n| n.is_finite()));
        let first = all.next()?;
        let [l, t, r, b] = all.fold([first[0], first[1], first[0], first[1]], |[l, t, r, b], [x, y]| {
            [l.min(x), t.min(y), r.max(x), b.max(y)]
        });
        // Nothing far outside the film is worth a look.
        let [w, h] = film;
        let (l, t, r, b) = (l.max(-w), t.max(-h), r.min(2.0 * w), b.min(2.0 * h));
        let (across, down) = (r - l, b - t);
        if across < 4.0 || down < 4.0 {
            return None;
        }
        let scale = (LONGEST / across.max(down)).min(LARGEST);
        let size = [across, down].map(|n| (n * scale + 2.0 * MARGIN).ceil() as usize);
        let to_plane = Mat3::moved([MARGIN; 2]).after(&Mat3::scaled([scale; 2])).after(&Mat3::moved([-l, -t]));
        let to_base = to_plane.inverse()?;
        let outlines: Vec<Vec<Point>> = subject
            .area
            .iter()
            .filter(|o| o.len() > 2)
            .map(|o| o.iter().map(|p| to_plane.point(*p)).collect())
            .collect();
        let inside = Gray::from_fn(size, |x, y| {
            let at = [x as f64 + 0.5, y as f64 + 0.5];
            f32::from(u8::from(outlines.iter().any(|o| is_in(o, at))))
        });
        let (grid, alike) = grid(&inside);
        let own = subject.points.iter().map(|p| to_plane.point(*p)).collect();
        Some(Self { subject, to_base, size, inside, grid, alike, own })
    }

    /// Its corners in the frame it was drawn in, around all of it.
    pub fn corners(&self) -> [Point; 4] {
        self.to_base.corners(self.size.map(|n| n as f64))
    }

    /// Straightened out, with the slow changes of light taken away: a shadow or a reflection must not pull it along.
    fn look(&self, sight: &Sight, pose: &Mat3) -> Look {
        let to_film = pose.after(&self.to_base);
        let light = sight.film.seen(&to_film, self.size);
        let hidden = sight.hidden.as_ref().map(|h| h.seen(&to_film, self.size));
        let film = sight.film.size();
        let seen = Gray::from_fn(self.size, |x, y| {
            let at = [x as f64 + 0.5, y as f64 + 0.5];
            let [u, v] = to_film.point(at);
            let is_there = to_film.depth(at) > 0.0 && u >= 0.0 && v >= 0.0 && u <= film[0] && v <= film[1];
            let hidden = hidden.as_ref().and_then(|h| h.data.get(y * self.size[0] + x)).copied().unwrap_or_default();
            if is_there && hidden < 0.02 { 1.0 } else { 0.0 }
        });
        let ready = |counts: Gray| Pyramid::new(even(&light, &counts), counts);
        let area = (!self.grid.is_empty()).then(|| ready(seen.with(&self.inside, |a, b| a * b)));
        let own = (!self.own.is_empty()).then(|| ready(seen));
        Look { area, own }
    }

    pub fn reference(&self, frame: i64, sight: &Sight, pose: Mat3) -> Reference {
        Reference {
            frame,
            pose,
            look: self.look(sight, &pose),
            small: Small::of(self, sight, &pose),
            freedom: Motion::Place,
            asked: 0,
        }
    }

    /// Where it is now, by this reference alone. `guess` is about where it is.
    pub fn found(&self, by: &mut Reference, sight: &Sight, guess: Mat3) -> Option<Solved> {
        const TURNS: usize = 3;
        let mut now = Solved { pose: guess, sure: 0.0 };
        for turn in 0..TURNS {
            let look = self.look(sight, &now.pose);
            let new = self.nearer(by, &look, now.pose)?;
            let moved = apart(&self.corners(), &now.pose, &new.pose);
            now = new;
            if turn > 0 && moved < 0.1 {
                break;
            }
        }
        Some(now)
    }

    fn nearer(&self, by: &mut Reference, look: &Look, pose: Mat3) -> Option<Solved> {
        let (before, now) = (by.pose.after(&self.to_base), pose.after(&self.to_base));
        let matches = |places: &[Point], from: Option<&Pyramid>, to: Option<&Pyramid>, window: i32, weight: f64| {
            let (Some(from), Some(to)) = (from, to) else { return Vec::new() };
            let one = |at: &Point| {
                let there = find_surely(from, to, *at, window)?;
                Some(Match { from: before.point(*at), to: now.point(there), weight })
            };
            places.par_iter().filter_map(one).collect::<Vec<_>>()
        };
        let mut all = matches(&self.grid, by.look.area.as_ref(), look.area.as_ref(), WINDOW, 1.0);
        all.extend(matches(&self.own, by.look.own.as_ref(), look.own.as_ref(), OWN_WINDOW, OWN_WEIGHT));
        let middle = self.size.map(|n| n as f64 / 2.0);
        let off = OFF * now.grows_at(middle).clamp(0.3, 20.0);
        let motion = self.subject.motion.unwrap_or(Motion::Perspective);
        let choice = Choice { at_least: by.freedom, alike: self.alike };
        let agreed = agreed(&all, off, motion, self.subject.motion.is_none().then_some(choice))?;
        let weight = |m: &Match| m.weight;
        let fit: f64 = all.iter().zip(&agreed.fits).filter(|(_, f)| **f).map(|(m, _)| weight(m)).sum();
        let tried = self.grid.len() as f64 + self.own.len() as f64 * OWN_WEIGHT;
        // Half of it out of sight is no reason to doubt the rest.
        let sure = fit / all.iter().map(weight).sum::<f64>().max(1.0) * (fit / tried / 0.4).min(1.0);
        by.asked = if agreed.motion > by.freedom { by.asked + 1 } else { 0 };
        if by.asked >= PATIENCE {
            (by.freedom, by.asked) = (agreed.motion, 0);
        }
        let new = one(agreed.by.after(&by.pose));
        self.is_likely(&pose, &new).then_some(Solved { pose: new, sure })
    }

    /// It has not turned inside out, and it is not suddenly somewhere else.
    fn is_likely(&self, old: &Mat3, new: &Mat3) -> bool {
        let corners = self.corners();
        let is_seen = corners.iter().all(|c| new.depth(*c) > 0.0) && !new.is_mirrored();
        let long = |m: &Mat3| {
            let [a, _, c, _] = corners.map(|p| m.point(p));
            (a[0] - c[0]).hypot(a[1] - c[1])
        };
        let grown = long(new) / long(old).max(1e-9);
        is_seen && (0.5..2.0).contains(&grown) && apart(&corners, old, new) < 0.5 * long(old) + 60.0
    }

    /// Part of the way from one pose to another, straight across for each corner.
    pub fn mixed(&self, from: &Mat3, to: &Mat3, part: f64) -> Mat3 {
        mixed(&self.corners(), from, to, part)
    }
}

pub fn mixed(corners: &[Point; 4], from: &Mat3, to: &Mat3, part: f64) -> Mat3 {
    if part <= 0.0 {
        return *from;
    }
    if part >= 1.0 {
        return *to;
    }
    let there = corners.map(|c| {
        let ([x, y], [u, v]) = (from.point(c), to.point(c));
        [x + (u - x) * part, y + (v - y) * part]
    });
    between(*corners, there).unwrap_or(*from)
}

/// The farthest any of the corners is from where the other one has it.
pub fn apart(corners: &[Point; 4], a: &Mat3, b: &Mat3) -> f64 {
    let far = |c: &Point| {
        let ([x, y], [u, v]) = (a.point(*c), b.point(*c));
        (x - u).hypot(y - v)
    };
    corners.iter().map(far).fold(0.0, f64::max)
}

fn even(light: &Gray, counts: &Gray) -> Gray {
    const NEAR: f32 = 6.0;
    const WIDE: f32 = 12.0;
    let share = |of: &Gray, sigma: f32| {
        let (sum, all) = (of.with(counts, |a, b| a * b).blurred(sigma), counts.blurred(sigma));
        sum.with(&all, |sum, all| if all > 1e-3 { sum / all } else { 0.0 })
    };
    let detail = light.with(&share(light, NEAR), |a, b| a - b);
    let strength = share(&detail.with(&detail, |a, b| a * b), WIDE);
    detail.with(&strength, |d, s| 40.0 * d / (s.max(0.0).sqrt() + 4.0)).with(counts, |d, c| d * c)
}

/// Even-odd, so an outline inside another one of the same shape is a hole.
fn is_in(outline: &[Point], [x, y]: Point) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crosses =
        |(&[ax, ay], &[bx, by]): (&Point, &Point)| (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax;
    outline.iter().zip(next).filter(|pair| crosses(*pair)).count() % 2 == 1
}

/// Evenly spread places on the area, and how many of them see about the same.
fn grid(inside: &Gray) -> (Vec<Point>, f64) {
    let [w, h] = inside.size;
    let area: f32 = inside.data.iter().sum();
    let step = (f64::from(area) / PLACES).sqrt().max(9.0);
    let line = |length: usize| {
        let many = (length as f64 / step).floor() as usize;
        (0..=many).map(move |i| step * (i as f64 + 0.5)).filter(move |v| *v < length as f64)
    };
    let all = line(h).flat_map(|y| line(w).map(move |x| [x, y]));
    let window = f64::from(2 * WINDOW + 1);
    (
        all.filter(|[x, y]| inside.at(*x as f32, *y as f32) > 0.5).collect(),
        (window * window / (step * step)).max(1.0) * 2.0,
    )
}

/// The pictures of a film, one after the other or anywhere.
pub trait Pictures {
    type Fault;
    fn sight(&mut self, frame: i64) -> Result<Arc<Sight>, Self::Fault>;
}
