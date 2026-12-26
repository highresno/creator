//! What he does with the time of a clip. Each gives another time, and the one it had stays as it was.

use super::{ClipTime, FASTEST, FilmPlace, HAIR, LEAST, Stretch, TimePoint};

impl ClipTime {
    /// Moves the points from this one on. Those that come to lie on the one before do so exactly.
    pub(super) fn later(&mut self, from: usize, by: f64) {
        self.points.iter_mut().skip(from).for_each(|p| p.at += by);
        self.settle();
    }

    /// A clip is never nothing.
    pub(super) fn or_as_it_was(self, was: &Self) -> Self {
        let [first, last] = self.ends();
        if last - first < LEAST / 2.0 { was.clone() } else { self }
    }

    pub(super) fn settle(&mut self) {
        let mut before = f64::NEG_INFINITY;
        for p in &mut self.points {
            if p.at < before + HAIR {
                p.at = before;
            }
            before = p.at;
        }
    }

    pub(super) fn put(&mut self, i: usize, change: impl FnMut(&mut TimePoint)) {
        self.points.get_mut(i).into_iter().for_each(change);
    }

    /// The film goes on from where a changed stretch ended: the next one that plays forwards gets longer or shorter, so
    /// nothing is skipped.
    pub(super) fn go_on(&mut self, from: usize, was: &Self, film: f64) {
        for i in from.. {
            let (Some(old), Some(now)) = (was.stretch(i), self.stretch(i)) else { return };
            if old.is_jump() {
                return;
            }
            let speed = old.speed();
            if speed > HAIR && now.film() > HAIR {
                return self.later(i + 1, now.film() / speed - now.long());
            }
            let to = (now.from.film + old.film()).clamp(0.0, film);
            if speed.abs() > HAIR {
                self.later(i + 1, (to - now.from.film).abs() / speed.abs() - now.long());
            }
            self.put(i + 1, |p| p.film = to);
        }
    }

    /// How fast one stretch goes. As much of the film is seen as before; standing still, it is as long as it was. `film`
    /// = how long the film is.
    #[must_use]
    pub fn with_speed(&self, i: usize, speed: f64, film: f64) -> Self {
        let Some(old) = self.stretch(i).filter(|s| !s.is_jump()) else { return self.clone() };
        let speed = speed.clamp(-FASTEST, FASTEST);
        let mut new = self.clone();
        let much = if old.film().abs() > HAIR { old.film().abs() } else { old.long() * speed.abs() };
        let (mut begins, mut ends, mut long) = (old.from.film, old.from.film, old.long());
        if speed.abs() >= HAIR {
            // The first one turned round begins where it ended.
            if (old.film() * speed) < 0.0 && i == 0 {
                (begins, ends) = (old.to.film, old.from.film);
            } else {
                ends = (begins + much.copysign(speed)).clamp(0.0, film);
            }
            long = (ends - begins).abs() / speed.abs();
        }
        if long < LEAST {
            return new;
        }
        new.put(i, |p| p.film = begins);
        new.put(i + 1, |p| p.film = ends);
        new.later(i + 1, long - old.long());
        if (ends - old.to.film).abs() > HAIR {
            new.go_on(i + 1, self, film);
        }
        new.or_as_it_was(self)
    }

    /// Another place in the film for a point. The stretches beside it go as fast as they did, and what comes after goes
    /// along.
    #[must_use]
    pub fn with_place(&self, i: usize, place: FilmPlace, film: f64) -> Self {
        let Some(own) = self.points.get(i) else { return self.clone() };
        let before = i.checked_sub(1).and_then(|b| self.points.get(b)).unwrap_or(own);
        let mut new = self.clone();
        new.put(i, |p| p.film = place.from(before.film).clamp(0.0, film));
        for beside in [i.checked_sub(1), Some(i)].into_iter().flatten() {
            let Some(old) = self.stretch(beside).filter(|s| !s.is_jump()) else { continue };
            let Some(now) = new.stretch(beside).filter(|s| s.film().abs() > HAIR) else { continue };
            let speed = if old.speed().abs() > HAIR { old.speed().abs() } else { 1.0 };
            new.later(beside + 1, now.film().abs() / speed - old.long());
        }
        new.or_as_it_was(self)
    }

    /// Goes on from the end to another place in the film, as fast as it was filmed.
    #[must_use]
    pub fn and_then(&self, place: FilmPlace, film: f64) -> Self {
        let mut new = self.clone();
        let Some(last) = self.points.last() else { return new };
        let to = place.from(last.film).clamp(0.0, film);
        let far = (to - last.film).abs();
        if far > HAIR {
            new.points.push(TimePoint { id: self.free_id(), at: last.at + far, film: to, soft: 0.0 });
        }
        new
    }

    /// He pulls a new end out of the last point, to a time and a place in the film.
    #[must_use]
    pub fn and_to(&self, at: f64, film_at: f64, film: f64) -> Self {
        let mut new = self.clone();
        let Some(last) = self.points.last() else { return new };
        new.points.push(TimePoint { id: self.free_id(), at: last.at + LEAST, film: last.film, soft: 0.0 });
        new.pulled(self.points.len(), at.max(last.at + LEAST), film_at, film)
    }

    /// One more point on the line. Its number, or that of the one that is there already.
    #[must_use]
    pub fn with_point(&self, at: f64) -> (Self, usize) {
        let mut new = self.clone();
        let i = self.stretch_at(at);
        let Some(own) = self.stretch(i) else { return (new, 0) };
        if at <= own.from.at + LEAST / 2.0 {
            return (new, i);
        }
        if at >= own.to.at - LEAST / 2.0 {
            return (new, i + 1);
        }
        new.points.insert(i + 1, TimePoint { id: self.free_id(), at, film: own.even(at), soft: 0.0 });
        (new, i + 1)
    }

    /// These points, with the other side of every jump they are part of.
    fn with_jumps(&self, some: &[usize]) -> Vec<usize> {
        let mut out: Vec<bool> = (0..self.points.len()).map(|i| some.contains(&i)).collect();
        let jumps: Vec<_> = self.stretches().enumerate().filter(|(_, s)| s.is_jump()).map(|(i, _)| i).collect();
        for i in jumps.iter().chain(jumps.iter().rev()) {
            if out.get(*i) == Some(&true) || out.get(i + 1) == Some(&true) {
                out.iter_mut().skip(*i).take(2).for_each(|on| *on = true);
            }
        }
        out.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect()
    }

    /// He pulls one point to a time and a place in the film. It goes only as far as the ones beside it. All the way in
    /// at one of them it lies at the same time, which is a jump. The first point has no other time.
    #[must_use]
    pub fn pulled(&self, i: usize, at: f64, film_at: f64, film: f64) -> Self {
        let mut new = self.clone();
        new.put(i, |p| p.film = film_at.clamp(0.0, film));
        let mut own = self.with_jumps(&[i]);
        if own.first() == Some(&0) {
            // The clip begins with a jump: what he holds comes loose from it.
            own.retain(|n| *n >= i && *n > 0);
        }
        let Some((first, last)) = own.first().zip(own.last()).filter(|_| i > 0) else { return new };
        let before = self.points.get(first - 1).map_or(0.0, |p| p.at);
        let after = self.points.get(last + 1).map(|p| p.at);
        let at = match after {
            Some(after) => snug(at.clamp(before, after), before, after),
            None => snug(at.max(before), before, f64::INFINITY).max(self.ends()[0] + LEAST),
        };
        own.iter().for_each(|n| new.put(*n, |p| p.at = at));
        new
    }

    /// He pulls several points as one, so far in time and in the film. They stop together at the first that meets one
    /// that stays, or an end of the film.
    #[must_use]
    pub fn moved(&self, ids: &[u32], by: f64, film_by: f64, film: f64) -> Self {
        let mut new = self.clone();
        let some: Vec<_> = ids.iter().filter_map(|id| self.number(*id)).collect();
        let films = || some.iter().filter_map(|i| self.points.get(*i)).map(|p| p.film);
        if some.is_empty() {
            return new;
        }
        let mut late = self.with_jumps(&some);
        if late.first() == Some(&0) {
            // The clip begins where it begins, and so does the other side of a jump there that he does not hold.
            let begins = |i: usize| (0..i).all(|b| self.is_jump(b));
            late.retain(|i| *i > 0 && (some.contains(i) || !begins(*i)));
        }
        let at = |i: usize| self.points.get(i).map(|p| p.at);
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        for i in &late {
            let own = at(*i).unwrap_or(0.0);
            if let Some(before) = i.checked_sub(1).filter(|b| !late.contains(b)).and_then(at) {
                low = low.max(before - own);
            }
            match at(i + 1) {
                Some(after) if !late.contains(&(i + 1)) => high = high.min(after - own),
                Some(_) => {}
                None => low = low.max(self.ends()[0] + LEAST - own),
            }
        }
        let (low, high) = (low.min(0.0), high.max(0.0));
        let by = if by.abs() > HAIR { snug(by.clamp(low, high), low, high) } else { 0.0 };
        let (least, most) = (films().fold(f64::INFINITY, f64::min), films().fold(f64::NEG_INFINITY, f64::max));
        let film_by = film_by.clamp(-least.max(0.0), (film - most).max(0.0));
        late.iter().for_each(|i| new.put(*i, |p| p.at += by));
        some.iter().for_each(|i| new.put(*i, |p| p.film += film_by));
        new.settle();
        new
    }

    /// Without these points. The first one stays, and there are always two. Of a jump both sides go, and what is after
    /// it is reached as fast as it was filmed.
    #[must_use]
    pub fn without(&self, ids: &[u32]) -> Self {
        let mut new = self.clone();
        for id in ids {
            let Some(i) = new.number(*id).filter(|i| *i > 0 && new.points.len() > 2) else { continue };
            let (before, after) = (new.is_jump(i - 1), i + 1 < new.points.len() && new.is_jump(i));
            if i + 1 == new.points.len() {
                new.points.pop();
                if before && new.points.len() > 2 {
                    new.points.pop();
                }
            } else if (before || after) && !(before && i == 1) {
                let from = if before { i - 1 } else { i };
                if new.points.len() < 4 {
                    // Only one side can go.
                    new.points.remove(i);
                    continue;
                }
                new.points.drain(from..from + 2);
                if let Some(over) = new.stretch(from - 1).filter(|s| s.film().abs() > HAIR) {
                    new.later(from, over.film().abs() - over.long());
                }
            } else {
                new.points.remove(i);
            }
        }
        new.or_as_it_was(self)
    }

    /// A stretch is skipped: it takes no time. Not the first or the last one, which have nothing on the other side.
    #[must_use]
    pub fn jumping(&self, i: usize) -> Self {
        let mut new = self.clone();
        if self.can_jump(i)
            && let Some(own) = self.stretch(i)
        {
            new.later(i + 1, -own.long());
        }
        new.or_as_it_was(self)
    }

    pub fn can_jump(&self, i: usize) -> bool {
        i > 0 && i + 2 < self.points.len() && !self.is_jump(i)
    }

    /// What was skipped is played, as fast as it was filmed.
    #[must_use]
    pub fn playing(&self, i: usize) -> Self {
        let mut new = self.clone();
        if let Some(jump) = self.stretch(i).filter(Stretch::is_jump) {
            new.later(i + 1, jump.film().abs().max(LEAST));
        }
        new
    }

    /// The picture at this time stands still for so long.
    #[must_use]
    pub fn frozen(&self, at: f64, long: f64) -> Self {
        let (mut new, i) = self.with_point(at);
        let Some(here) = new.points.get(i).copied() else { return new };
        new.later(i + 1, long);
        let stands = TimePoint { id: new.free_id(), at: here.at + long, ..here };
        new.put(i, |p| p.soft = 0.0);
        new.points.insert(i + 1, TimePoint { soft: 0.0, ..stands });
        new
    }

    /// As it was filmed from its first point on. Only the last point is still the same one.
    #[must_use]
    pub fn as_filmed(&self, at: [f64; 2], film: [f64; 2]) -> Self {
        let mut new = Self::even(at, film).unlike(self);
        if let Some(last) = self.points.last() {
            new.put(1, |p| p.id = last.id);
        }
        new
    }

    /// How soft these points are. The first and the last have nothing on the other side.
    #[must_use]
    pub fn softer(&self, ids: &[u32], soft: f64) -> Self {
        let mut new = self.clone();
        for p in new.points.iter_mut().filter(|p| ids.contains(&p.id)) {
            p.soft = soft.max(0.0);
        }
        let real: Vec<_> = (0..new.points.len()).map(|i| new.softness(i)).collect();
        for (p, real) in new.points.iter_mut().zip(real).filter(|(p, _)| ids.contains(&p.id)) {
            p.soft = real;
        }
        new
    }
}

/// Between two others, and all the way in when it is nearly there.
fn snug(at: f64, before: f64, after: f64) -> f64 {
    let near = LEAST / 2.0;
    match () {
        () if at - before < near || after - before < LEAST && at - before <= after - at => before,
        () if after - at < near => after,
        () => at.clamp(before + LEAST, (after - LEAST).max(before + LEAST)),
    }
}
