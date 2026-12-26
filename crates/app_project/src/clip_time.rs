//! The time of a clip: points that say which moment of the film is seen when. Between two points it goes evenly, and two
//! points at the same time are a jump. Freeze, backwards and any speed are only how two points lie to each other.
//!
//! Only the rules, which know nothing of layers. `at` and `film` are both in seconds. How a clip gets another time is
//! `Edit::set_clip_time`.

mod change;

use serde::{Deserialize, Serialize};

/// Less than this is nothing.
const HAIR: f64 = 1e-6;
/// The shortest a stretch he pulls or types can be, in seconds. Shorter is a jump.
const LEAST: f64 = 0.04;
/// The fastest there is, both ways. 1 = as it was filmed.
pub const FASTEST: f64 = 2000.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimePoint {
    /// Only its own clip knows this number. It is kept while the point is.
    pub id: u32,
    /// When, in the time of the clip: see `Layer::clip_time`.
    pub at: f64,
    /// The moment of the film that is seen then.
    pub film: f64,
    /// For how long before and after it the speed goes over softly.
    #[serde(default)]
    pub soft: f64,
}

/// In time. Without points the film is seen as it was filmed: clip and film count the same seconds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClipTime {
    points: Vec<TimePoint>,
}

/// From one point to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub from: TimePoint,
    pub to: TimePoint,
}

impl Stretch {
    pub fn long(&self) -> f64 {
        self.to.at - self.from.at
    }

    /// How far it goes in the film. Below 0 = backwards.
    pub fn film(&self) -> f64 {
        self.to.film - self.from.film
    }

    pub fn is_jump(&self) -> bool {
        self.long() < HAIR
    }

    /// 1 = as it was filmed, 0 = it stands still, below 0 = backwards.
    pub fn speed(&self) -> f64 {
        if self.is_jump() { 0.0 } else { self.film() / self.long() }
    }

    fn even(&self, at: f64) -> f64 {
        self.from.film + self.speed() * (at - self.from.at)
    }
}

/// What he typed for a place in the film: `-20` = from the one before, `20` = there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilmPlace {
    By(f64),
    To(f64),
}

impl FilmPlace {
    fn from(self, before: f64) -> f64 {
        match self {
            Self::By(by) => before + by,
            Self::To(to) => to,
        }
    }
}

impl ClipTime {
    /// From here to there in the film, at this speed from `at` on.
    pub fn even(at: [f64; 2], film: [f64; 2]) -> Self {
        let point = |id, i: usize| TimePoint { id, at: at[i], film: film[i], soft: 0.0 };
        Self { points: vec![point(0, 0), point(1, 1)] }
    }

    /// Through these, each with its time, its moment of the film and how soft it is. `None` = they are no clip.
    pub fn through(all: &[[f64; 3]]) -> Option<Self> {
        let point = |(id, [at, film, soft]): (u32, &[f64; 3])| TimePoint { id, at: *at, film: *film, soft: *soft };
        let mut out = Self { points: (0..).zip(all).map(point).collect() };
        let is_one = out.points.len() > 1 && out.is_whole();
        out.settle();
        is_one.then(|| out.clone().or_as_it_was(&Self::default())).filter(|t| !t.is_plain())
    }

    pub fn points(&self) -> &[TimePoint] {
        &self.points
    }

    /// Nothing has been done with it.
    pub fn is_plain(&self) -> bool {
        self.points.is_empty()
    }

    /// Does it hang together? For a file that somebody else has written.
    pub(crate) fn is_whole(&self) -> bool {
        let is_real = |p: &TimePoint| p.at.is_finite() && p.film.is_finite() && p.soft.is_finite() && p.soft >= 0.0;
        let mut ids: Vec<_> = self.points.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.len() == self.points.len()
            && self.points.iter().all(is_real)
            && self.points.is_sorted_by(|a, b| a.at <= b.at)
            && (self.is_plain() || self.stretches().any(|s| !s.is_jump()))
    }

    pub fn stretch(&self, i: usize) -> Option<Stretch> {
        Some(Stretch { from: *self.points.get(i)?, to: *self.points.get(i + 1)? })
    }

    pub fn stretches(&self) -> impl DoubleEndedIterator<Item = Stretch> + ExactSizeIterator {
        self.points.windows(2).map(|two| Stretch { from: two[0], to: two[1] })
    }

    pub fn number(&self, id: u32) -> Option<usize> {
        self.points.iter().position(|p| p.id == id)
    }

    /// When it begins and ends.
    pub fn ends(&self) -> [f64; 2] {
        [self.points.first(), self.points.last()].map(|p| p.map_or(0.0, |p| p.at))
    }

    /// The stretch at this time. Before the first and after the last it is that one: the film goes on as it went.
    pub fn stretch_at(&self, at: f64) -> usize {
        let last = self.points.len().saturating_sub(2);
        let mut found = self.stretches().position(|s| at < s.to.at - HAIR).unwrap_or(last);
        while found > 0 && self.is_jump(found) {
            found -= 1;
        }
        // A jump at the very beginning is over at once.
        while found < last && self.is_jump(found) {
            found += 1;
        }
        found
    }

    fn is_jump(&self, i: usize) -> bool {
        self.stretch(i).is_none_or(|s| s.is_jump())
    }

    /// How soft a point really is: never past the middle of the stretches beside it, and never over a jump.
    pub fn softness(&self, i: usize) -> f64 {
        let beside = i.checked_sub(1).and_then(|b| self.stretch(b)).zip(self.stretch(i));
        beside.filter(|(a, b)| !a.is_jump() && !b.is_jump()).map_or(0.0, |(a, b)| {
            let own = self.points.get(i).map_or(0.0, |p| p.soft);
            own.min(a.long() / 2.0).min(b.long() / 2.0)
        })
    }

    /// The soft point that decides here: its number, how soft, and how far through it (0 to 1).
    fn soft_at(&self, i: usize, at: f64) -> Option<(Stretch, Stretch, f64, f64)> {
        [i, i + 1].into_iter().find_map(|n| {
            let (soft, point) = (self.softness(n), self.points.get(n)?);
            let is_near = soft > 0.0 && (at - point.at).abs() < soft;
            let (before, after) = (self.stretch(n.checked_sub(1)?)?, self.stretch(n)?);
            is_near.then(|| (before, after, soft, (at - point.at + soft) / (2.0 * soft)))
        })
    }

    /// The moment of the film that is seen at this time.
    pub fn film(&self, at: f64) -> f64 {
        if self.is_plain() { at } else { self.film_on(self.stretch_at(at), at) }
    }

    /// The even way over is as much above as below, so nothing outside the soft part moves, and the clip stays as long.
    fn film_on(&self, i: usize, at: f64) -> f64 {
        let Some(own) = self.stretch(i) else { return at };
        let Some((before, after, soft, u)) = self.soft_at(i, at) else { return own.even(at) };
        let (slow, fast) = (before.speed(), after.speed());
        after.from.film - slow * soft + 2.0 * soft * (slow * u + (fast - slow) * (u.powi(3) - u.powi(4) / 2.0))
    }

    /// The moment whose picture is seen from this time on. A picture lasts until the next one, so on the way back it is
    /// the one before a moment that comes first, and where a clip stands still at its end the last one that was seen.
    pub fn picture(&self, at: f64) -> f64 {
        /// Shorter than any picture, and more than what is lost in counting.
        const JUST_BEFORE: f64 = 1e-4;
        let (film, speed) = (self.film(at), self.speed(at));
        let i = self.stretch_at(at);
        let came = || i.checked_sub(1).and_then(|b| self.stretch(b)).is_some_and(|s| s.speed() > HAIR);
        let is_end = || speed.abs() < HAIR && i + 2 == self.points.len() && came();
        if film > JUST_BEFORE && (speed < -HAIR || is_end()) { film - JUST_BEFORE } else { film }
    }

    /// How fast the film goes at this time.
    pub fn speed(&self, at: f64) -> f64 {
        if self.is_plain() {
            return 1.0;
        }
        let i = self.stretch_at(at);
        match self.soft_at(i, at) {
            Some((before, after, _, u)) => {
                before.speed() + (after.speed() - before.speed()) * (u * u * (3.0 - 2.0 * u))
            }
            None => self.stretch(i).map_or(1.0, |s| s.speed()),
        }
    }

    /// The first and the last moment of the film that can be seen between two times.
    pub fn film_between(&self, from: f64, to: f64) -> [f64; 2] {
        let ends = [self.film(from), self.film(to)];
        let inside = self.points.iter().filter(|p| p.at > from - HAIR && p.at < to + HAIR).map(|p| p.film);
        let all = || ends.into_iter().chain(inside.clone());
        [all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max)]
    }

    /// How far a clip can be let out before the film, from 0 to `long`, has no more. A clip that stands still at an end
    /// has no end there.
    pub fn reach(&self, long: f64) -> [f64; 2] {
        if self.is_plain() {
            return [0.0, long];
        }
        let [first, last] = self.ends();
        let to = |stretch: Option<Stretch>, back: bool| {
            let none = if back { f64::NEG_INFINITY } else { f64::INFINITY };
            let Some(s) = stretch.filter(|s| s.speed().abs() > HAIR) else { return none };
            let edge = if (s.speed() > 0.0) == back { 0.0 } else { long };
            if back { s.from.at + (edge - s.from.film) / s.speed() } else { s.to.at + (edge - s.to.film) / s.speed() }
        };
        [to(self.stretch(self.stretch_at(first)), true), to(self.stretch(self.stretch_at(last)), false)]
    }

    /// The same with a point where the clip is seen from, and one where it is seen to when that is after the last one.
    /// What he sees he can take hold of. What is hidden behind the end is still there.
    pub fn over(&self, from: f64, to: f64) -> Self {
        if self.is_plain() {
            return Self::even([from, to], [from, to]);
        }
        let mut out = self.out_to(to);
        let [first, last] = out.ends();
        if from < first - HAIR {
            // A jump at the very end is not on the way out.
            while out.points.len() > 2 && out.is_jump(0) {
                out.points.remove(0);
            }
            let film = out.film(from);
            out.put(0, |p| (p.at, p.film) = (from, film));
        } else if from > first + HAIR && from < last - HAIR {
            let (i, film) = (out.stretch_at(from), out.film(from));
            out.points.drain(..i);
            out.put(0, |p| (p.at, p.film, p.soft) = (from, film, 0.0));
        }
        out
    }

    /// Its last point is here when it was before, and the film went on to there as it does.
    #[must_use]
    pub(crate) fn out_to(&self, to: f64) -> Self {
        let mut out = self.clone();
        if !self.is_plain() && to > self.ends()[1] + HAIR {
            while out.points.len() > 2 && out.is_jump(out.points.len() - 2) {
                out.points.pop();
            }
            let (i, film) = (out.points.len() - 1, out.film(to));
            out.put(i, |p| (p.at, p.film) = (to, film));
        }
        out
    }

    /// Without what comes after this time.
    #[must_use]
    pub fn until(&self, to: f64) -> Self {
        let [first, last] = self.ends();
        if to <= first + HAIR || to >= last - HAIR {
            return self.clone();
        }
        let (mut out, i) = (self.clone(), self.stretch_at(to));
        let film = self.film(to);
        out.points.truncate(i + 2);
        out.put(i + 1, |p| (p.at, p.film, p.soft) = (to, film, 0.0));
        out
    }

    /// The part before a time and the part after it. `None` = there is nothing to part, or it is soft there.
    pub fn split(&self, at: f64) -> Option<[Self; 2]> {
        let [first, last] = self.ends();
        if self.is_plain() || at <= first + HAIR || at >= last - HAIR {
            return None;
        }
        let i = self.stretch_at(at);
        if self.soft_at(i, at).is_some() {
            return None;
        }
        let here = TimePoint { id: self.free_id(), at, film: self.film(at), soft: 0.0 };
        let mut before: Vec<_> = self.points.iter().filter(|p| p.at < at - HAIR).copied().collect();
        before.push(here);
        let after = self.points.iter().filter(|p| p.at > at + HAIR).copied();
        let after = [here].into_iter().chain(after).collect();
        let two = [Self { points: before }, Self { points: after }];
        two.iter().all(|t| t.points.len() > 1).then_some(two)
    }

    /// Two points as it was filmed are no other time than none. So much more the clip then counts.
    pub(crate) fn plain_shift(&self) -> Option<f64> {
        let [a, b] = self.points.as_slice() else { return None };
        let shift = a.film - a.at;
        (b.film - b.at - shift).abs().lt(&HAIR).then_some(shift)
    }

    pub fn free_id(&self) -> u32 {
        self.points.iter().map(|p| p.id.saturating_add(1)).max().unwrap_or(0)
    }

    /// The same with numbers that this one does not have, for points that have nothing to do with those that were there.
    #[must_use]
    pub fn unlike(mut self, was: &Self) -> Self {
        let free = was.free_id();
        self.points.iter_mut().for_each(|p| p.id = p.id.saturating_add(free));
        self
    }

    /// When the moment that was seen at this time is seen now, in the same stretch. What stood on it is moved there.
    pub fn carried(&self, now: &Self, at: f64) -> f64 {
        let ([first, last], ends) = (self.ends(), now.ends());
        if at < first - HAIR {
            return at + ends[0] - first;
        }
        if at > last + HAIR {
            return at + ends[1] - last;
        }
        let i = self.stretch_at(at);
        let known = |p: &TimePoint| now.number(p.id);
        // The points around it that are still there. New ones may have come between them.
        let from = self.points.iter().take(i + 1).rev().find_map(|p| Some((p, known(p)?)));
        let to = self.points.iter().skip(i + 1).find_map(|p| Some((p, known(p)?)));
        let (from, to) = (from.unzip(), to.unzip());
        let (begins, finishes) = (from.1.unwrap_or(0), to.1.unwrap_or(now.points.len() - 1));
        let film = self.film_on(i, at);
        if let Some(found) = (begins..finishes).find_map(|n| now.when(n, film)) {
            return found;
        }
        let was = [from.0.map_or(first, |p| p.at), to.0.map_or(last, |p| p.at)];
        let is = [begins, finishes].map(|n| now.points.get(n).map_or(0.0, |p| p.at));
        let share = if was[1] - was[0] > HAIR { (at - was[0]) / (was[1] - was[0]) } else { 0.0 };
        is[0] + share * (is[1] - is[0])
    }

    /// The first time between two when this moment of the film is seen. When it is not, as if the film went on evenly.
    pub fn first_time(&self, film: f64, [from, to]: [f64; 2]) -> f64 {
        let time = self.over(from, to);
        let own = (0..time.points.len()).filter_map(|i| time.when(i, film));
        let still = time.stretches().filter(|s| s.speed().abs() < HAIR && (s.from.film - film).abs() < HAIR);
        let all = own.chain(still.map(|s| s.from.at)).filter(|t| *t > from - HAIR && *t < to + HAIR);
        let nearest = || from + film - self.film(from);
        all.min_by(f64::total_cmp).unwrap_or_else(nearest)
    }

    /// When a stretch shows this moment of the film. `None` = never, or all of the time.
    fn when(&self, i: usize, film: f64) -> Option<f64> {
        let own = self.stretch(i).filter(|s| !s.is_jump() && s.film().abs() > HAIR)?;
        let at = |t: f64| self.film_on(i, t);
        let way = own.film().signum();
        let (mut low, mut high) = (own.from.at, own.to.at);
        let hair = 1e-4;
        if (film - at(low)) * way < -hair || (at(high) - film) * way < -hair {
            return None;
        }
        let is_even = [i, i + 1].iter().all(|n| self.softness(*n) == 0.0);
        if is_even {
            return Some((own.from.at + (film - own.from.film) / own.speed()).clamp(low, high));
        }
        for _ in 0..50 {
            let middle = f64::midpoint(low, high);
            if (at(middle) - film) * way < 0.0 { low = middle } else { high = middle }
        }
        Some(high)
    }
}

/// `-20 +5 -50`: with a sign it is from where the one before is, without it is the place in the film.
pub fn read_places(words: &str) -> Vec<FilmPlace> {
    let words = words.replace(['\u{2212}', '\u{2013}'], "-").replace(',', ".");
    let mut out = Vec::new();
    let mut now = String::new();
    // A space may stand between a sign and its number.
    for c in words.chars().chain([' ']) {
        let has_number = now.contains(|c: char| c.is_ascii_digit());
        match c {
            '0'..='9' => now.push(c),
            '.' if !now.contains('.') => now.push(c),
            ' ' if !has_number => {}
            _ => {
                if has_number && let Ok(number) = now.parse::<f64>() {
                    let is_by = now.starts_with(['+', '-']);
                    out.push(if is_by { FilmPlace::By(number) } else { FilmPlace::To(number) });
                }
                now.clear();
                if matches!(c, '+' | '-') {
                    now.push(c);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long the film is here.
    const FILM: f64 = 80.0;

    fn whole() -> ClipTime {
        ClipTime::even([0.0, FILM], [0.0, FILM])
    }

    /// With points at 30 and 50.
    fn three() -> ClipTime {
        whole().with_point(30.0).0.with_point(50.0).0
    }

    fn long(time: &ClipTime) -> f64 {
        let [first, last] = time.ends();
        last - first
    }

    #[track_caller]
    fn is(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} is not {b}");
    }

    #[test]
    fn slower_is_longer_and_backwards_begins_at_the_end() {
        let slow = whole().with_speed(0, 0.5, FILM);
        is(long(&slow), 160.0);
        is(slow.film(80.0), 40.0);
        let back = whole().with_speed(0, -1.0, FILM);
        assert_eq!([back.film(0.0), back.film(80.0)], [80.0, 0.0]);
        is(back.with_speed(0, 1.0, FILM).film(0.0), 0.0);
        // Before the first and after the last point the film goes on as it went.
        is(slow.film(-10.0), -5.0);
        assert_eq!(slow.reach(FILM), [0.0, 160.0]);
    }

    /// To the end, 20 back, 5 on, 50 back.
    #[test]
    fn places_typed_after_each_other_are_played_one_by_one() {
        let time = read_places("-20 +5 \u{2212}50").into_iter().fold(whole(), |t, place| t.and_then(place, FILM));
        is(long(&time), 155.0);
        for (at, film) in [(100.0, 60.0), (105.0, 65.0), (155.0, 15.0)] {
            is(time.film(at), film);
        }
        let jumps = time.jumping(1);
        is(long(&jumps), 135.0);
        is(jumps.film(80.0), 60.0);
        is(jumps.film(79.999), 79.999);
        is(long(&jumps.playing(1)), 155.0);
        assert_eq!(time.film_between(70.0, 101.0), [60.0, 80.0]);
        assert_eq!(read_places("- 2,5 7"), [FilmPlace::By(-2.5), FilmPlace::To(7.0)]);
        assert!(read_places("fast").is_empty());
    }

    #[test]
    fn a_stretch_that_changes_skips_nothing_after_it() {
        let slow = three().with_speed(1, 0.25, FILM);
        is(long(&slow), 140.0);
        is(slow.film(110.0), 50.0);
        let still = three().with_speed(1, 0.0, FILM);
        for (at, film) in [(49.0, 30.0), (50.0, 30.0), (60.0, 40.0), (long(&still), 80.0)] {
            is(still.film(at), film);
        }
        let back = three().with_speed(1, -1.0, FILM);
        is(back.film(50.0), 10.0);
        is(back.film(long(&back)), 80.0);
    }

    #[test]
    fn a_soft_point_moves_nothing_outside_it_and_makes_no_step() {
        let hard = three().with_speed(1, 0.25, FILM);
        let ids: Vec<_> = hard.points().iter().map(|p| p.id).collect();
        let soft = hard.softer(&ids[1..2], 4.0).softer(&ids[2..3], 6.0);
        for at in [0.0, 20.0, 26.0, 34.0, 60.0, 104.0, 116.0, 140.0] {
            is(soft.film(at), hard.film(at));
        }
        for at in (0..13_900).map(|i| f64::from(i) / 100.0) {
            let step = soft.film(at + 0.01) - soft.film(at);
            assert!((0.0..0.0101).contains(&step), "{step} at {at}");
            assert!((step * 100.0 - soft.speed(at + 0.005)).abs() < 1e-3);
        }
        is(hard.softer(&ids[1..2], 900.0).points()[1].soft, 15.0);
        assert!(soft.split(31.0).is_none(), "it can not be parted there");
    }

    #[test]
    fn what_stands_on_a_moment_of_the_film_follows_it() {
        let slow = three().with_speed(1, 0.5, FILM);
        for at in [10.0, 40.0, 60.0] {
            is(slow.film(three().carried(&slow, at)), at);
        }
        let frozen = whole().frozen(30.0, 2.0);
        is(long(&frozen), 82.0);
        assert_eq!([frozen.film(31.0), frozen.film(40.0)], [30.0, 38.0]);
        is(whole().carried(&frozen, 20.0), 20.0);
        is(whole().carried(&frozen, 50.0), 52.0);
        let ids: Vec<_> = slow.points().iter().map(|p| p.id).collect();
        let soft = slow.softer(&ids, 8.0);
        is(soft.film(slow.carried(&soft, 33.0)), slow.film(33.0));
        is(soft.carried(&whole(), 90.0), soft.film(90.0));
    }

    #[test]
    fn a_point_is_pulled_as_far_as_the_ones_beside_it() {
        let time = three().pulled(1, 999.0, 10.0, FILM);
        assert_eq!((time.points()[1].at, time.points()[1].film), (50.0, 10.0));
        assert!(time.stretch(1).unwrap().is_jump());
        let time = three().with_place(1, FilmPlace::To(20.0), FILM);
        assert_eq!((long(&time), time.points()[1].at), (80.0, 20.0));
        let both = three().points()[1..3].iter().map(|p| p.id).collect::<Vec<_>>();
        let time = three().moved(&both, -5.0, 90.0, FILM);
        assert_eq!(
            time.points()[1..3].iter().map(|p| (p.at, p.film)).collect::<Vec<_>>(),
            [(25.0, 60.0), (45.0, 80.0)]
        );
        assert_eq!(three().without(&both), whole());
    }

    #[test]
    fn a_clip_that_is_let_out_gets_its_ends_there_and_can_be_cut_in_two() {
        assert_eq!(ClipTime::default().over(3.0, 9.0), ClipTime::even([3.0, 9.0], [3.0, 9.0]));
        let slow = ClipTime::even([2.0, 6.0], [2.0, 4.0]);
        let out = slow.over(1.0, 10.0);
        assert_eq!((out.ends(), out.film(1.0), out.film(10.0)), ([1.0, 10.0], 1.5, 6.0));
        assert_eq!(slow.over(3.0, 5.0), ClipTime::even([3.0, 6.0], [2.5, 4.0]), "what is hidden at the end stays");
        assert_eq!(slow.until(4.0), ClipTime::even([2.0, 4.0], [2.0, 3.0]));
        let [a, b] = three().split(40.0).unwrap();
        assert_eq!((a.ends(), b.ends()), ([0.0, 40.0], [40.0, 80.0]));
        assert!(a.is_whole() && b.is_whole());
        assert!(three().split(80.0).is_none());
    }

    #[test]
    fn nothing_he_can_do_gives_a_time_that_does_not_hang_together() {
        let mut seed: u64 = 5;
        let mut chance = || {
            seed = seed * 16_807 % 2_147_483_647;
            seed as f64 / 2_147_483_647.0
        };
        let mut time = whole();
        for _ in 0..60_000 {
            let i = (chance() * (time.points.len() - 1) as f64) as usize;
            let at = chance() * long(&time);
            let ids = [i, i + 1].map(|i| time.points[i].id);
            let what = (chance() * 12.0) as usize;
            let (speed, film, more) = (chance() * 8.0 - 4.0, chance() * 90.0 - 5.0, chance() * 1.3);
            let new = match what {
                0 => time.with_speed(i, speed, FILM),
                1 => time.with_place(i, FilmPlace::To(film), FILM),
                2 => time.and_then(FilmPlace::By(speed * 10.0), FILM),
                3 => time.with_point(at).0,
                4 => time.pulled(i + 1, at * more, film, FILM),
                5 => time.without(&ids),
                6 => time.jumping(i),
                7 => time.playing(i),
                8 => time.moved(&ids, speed * 5.0, film, FILM),
                9 => time.softer(&ids, at),
                10 => time.pulled(i, at, film, FILM),
                _ => time.frozen(at, 2.0),
            };
            assert!(new.is_whole(), "{what} on {i} of {time:?} gives {new:?}");
            assert!(new.points.len() > 1 && new.ends()[0] == 0.0 && long(&new) > 0.01, "{what}: {new:?}");
            assert!(new.points.iter().all(|p| (-1e-6..=FILM + 1e-6).contains(&p.film)), "{what}: {new:?}");
            assert!((-1e-3..=FILM + 1e-3).contains(&new.film(at.min(long(&new)))), "{what} at {at}: {new:?}");
            let there = time.carried(&new, at);
            assert!((-1e-6..=long(&new) + 1e-6).contains(&there), "{what}: {at} goes to {there} in {new:?}");
            time = if new.points.len() > 14 || long(&new) > 2000.0 { whole() } else { new };
        }
    }
}
