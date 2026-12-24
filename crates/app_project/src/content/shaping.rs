//! What he does to a curve or a gradient by hand: points and stops that come, move and go. Nothing here changes the
//! project; it gives the new curve or gradient.

use super::{Between, Curves, Gradient, Stop};

/// Points never come closer to each other than this.
const APART: f64 = 0.004;

impl Curves {
    pub fn points(&self, channel: usize) -> &[[f64; 2]] {
        self.channels.get(channel).map_or(&[], Vec::as_slice)
    }

    pub fn channel_is_straight(&self, channel: usize) -> bool {
        self.points(channel) == [[0.0, 0.0], [1.0, 1.0]]
    }

    fn with(&self, channel: usize, change: impl FnOnce(&mut Vec<[f64; 2]>)) -> Self {
        let mut new = self.clone();
        if let Some(points) = new.channels.get_mut(channel) {
            change(points);
        }
        new
    }

    /// A new point, and which it became. Where there is one already it is that one.
    pub fn with_new_point(&self, channel: usize, [x, y]: [f64; 2]) -> (Self, usize) {
        let [x, y] = [x, y].map(|n| n.clamp(0.0, 1.0));
        let points = self.points(channel);
        if let Some(there) = points.iter().position(|[at, _]| (at - x).abs() < 2.0 * APART) {
            return (self.clone(), there);
        }
        let place = points.partition_point(|[at, _]| *at < x);
        (self.with(channel, |points| points.insert(place, [x, y])), place)
    }

    /// The point somewhere else, never past the ones beside it.
    pub fn with_point_at(&self, channel: usize, point: usize, [x, y]: [f64; 2]) -> Self {
        let beside = |i: Option<usize>| i.and_then(|i| self.points(channel).get(i)).map(|[x, _]| *x);
        let least = beside(point.checked_sub(1)).map_or(0.0, |x| x + APART);
        let most = beside(Some(point + 1)).map_or(1.0, |x| x - APART);
        self.with(channel, |points| {
            if let Some(there) = points.get_mut(point) {
                *there = [x.min(most).max(least), y.clamp(0.0, 1.0)];
            }
        })
    }

    /// `None` = there must be two.
    pub fn without_point(&self, channel: usize, point: usize) -> Option<Self> {
        let points = self.points(channel).len();
        (points > 2 && point < points).then(|| {
            self.with(channel, |points| {
                points.remove(point);
            })
        })
    }

    pub fn with_straight(&self, channel: usize) -> Self {
        self.with(channel, |points| *points = vec![[0.0, 0.0], [1.0, 1.0]])
    }
}

impl Gradient {
    /// Sorted again. Also where the stop that was number `of` is now.
    fn sorted(stops: Vec<Stop>, of: usize) -> (Self, usize) {
        let mut stops: Vec<_> = stops.into_iter().enumerate().collect();
        stops.sort_by(|(_, a), (_, b)| a.at.total_cmp(&b.at));
        let now = stops.iter().position(|(was, _)| *was == of).unwrap_or(0);
        (Self { stops: stops.into_iter().map(|(_, stop)| stop).collect() }, now)
    }

    /// A new stop with the colour that is there already, and which it became.
    pub fn with_new_stop(&self, at: f64, between: Between) -> (Self, usize) {
        let at = at.clamp(0.0, 1.0);
        let mut stops = self.stops.clone();
        stops.push(Stop { at, color: self.color_at(at, between) });
        Self::sorted(stops, self.stops.len())
    }

    /// The stop somewhere else, also past others, and which it became.
    pub fn with_stop_at(&self, stop: usize, at: f64) -> (Self, usize) {
        let mut stops = self.stops.clone();
        if let Some(stop) = stops.get_mut(stop) {
            stop.at = at.clamp(0.0, 1.0);
        }
        Self::sorted(stops, stop)
    }

    #[must_use]
    pub fn with_stop_color(&self, stop: usize, color: [f64; 4]) -> Self {
        let mut new = self.clone();
        if let Some(stop) = new.stops.get_mut(stop) {
            stop.color = color;
        }
        new
    }

    /// `None` = there must be one.
    pub fn without_stop(&self, stop: usize) -> Option<Self> {
        let mut new = self.clone();
        (new.stops.len() > 1 && stop < new.stops.len()).then(|| {
            new.stops.remove(stop);
            new
        })
    }

    #[must_use]
    pub fn flipped(&self) -> Self {
        Self { stops: self.stops.iter().rev().map(|s| Stop { at: 1.0 - s.at, ..*s }).collect() }
    }

    /// The first at the start, the last at the end and the others as far apart.
    #[must_use]
    pub fn spread_evenly(&self) -> Self {
        let last = self.stops.len().saturating_sub(1).max(1) as f64;
        Self { stops: self.stops.iter().enumerate().map(|(i, s)| Stop { at: i as f64 / last, ..*s }).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_stays_between_the_ones_beside_it() {
        let (curves, point) = Curves::straight().with_new_point(1, [0.5, 0.7]);
        assert_eq!((point, curves.points(1).len(), curves.points(0).len()), (1, 3, 2));
        let far = curves.with_point_at(1, 1, [2.0, -1.0]);
        assert_eq!(far.points(1)[1], [1.0 - APART, 0.0]);
        assert_eq!(curves.with_new_point(1, [0.501, 0.0]), (curves.clone(), 1));
    }

    #[test]
    fn two_points_always_stay() {
        let (curves, point) = Curves::straight().with_new_point(0, [0.5, 0.7]);
        let straight = curves.without_point(0, point).unwrap();
        assert!(straight.is_straight() && straight.without_point(0, 0).is_none());
        assert!(!curves.channel_is_straight(0) && curves.with_straight(0).is_straight());
    }

    #[test]
    fn a_stop_can_pass_another_and_is_still_the_same_one() {
        let (three, new) = Gradient::black_to_white().with_new_stop(0.5, Between::Linear);
        assert_eq!((new, three.stops[1].color), (1, [0.5, 0.5, 0.5, 1.0]));
        let red = three.with_stop_color(1, [1.0, 0.0, 0.0, 1.0]);
        let (first, now) = red.with_stop_at(1, -3.0);
        assert_eq!((now, first.stops[now]), (1, Stop { at: 0.0, color: [1.0, 0.0, 0.0, 1.0] }));
        assert_eq!(red.with_stop_at(0, 0.8).1, 1);
        assert_eq!(three.without_stop(0).unwrap().without_stop(0).unwrap().without_stop(0), None);
    }

    #[test]
    fn turned_round_and_spread_out() {
        let (three, _) = Gradient::black_to_white().with_new_stop(0.25, Between::Linear);
        let places = |g: &Gradient| g.stops.iter().map(|s| s.at).collect::<Vec<_>>();
        assert_eq!(places(&three.flipped()), [0.0, 0.75, 1.0]);
        assert_eq!(three.flipped().stops[0].color, [1.0; 4]);
        assert_eq!(places(&three.spread_evenly()), [0.0, 0.5, 1.0]);
    }
}
