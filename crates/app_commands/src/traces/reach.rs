//! Which frames of a film are followed: from where he is to the nearest frame he has vouched for.

use app_project::content::HintWay;
use app_project::content::Trace;
use app_trace::Leg;

/// From the playhead that way. `ends` = the first and last frame that is used of the film. `None` = there is nothing
/// that way.
pub(super) fn onwards(trace: &Trace, now: i64, way: HintWay, ends: [i64; 2]) -> Option<Leg> {
    let from = known_near(trace, now, way)?;
    let [before, after] = beside(trace, from);
    let to = match way {
        HintWay::Back => before.unwrap_or(ends[0]),
        HintWay::Forward => after.unwrap_or(ends[1]),
    };
    let is_there = if way == HintWay::Back { to < from } else { to > from };
    is_there.then_some(Leg { from, to })
}

/// Where something is known, at the playhead or before it on the way he goes. Else the nearest on the other side.
fn known_near(trace: &Trace, now: i64, way: HintWay) -> Option<i64> {
    if trace.known(now).is_some() {
        return Some(now);
    }
    let all = trace.vouched().into_iter().chain(trace.found.keys().copied());
    let (behind, ahead): (Vec<i64>, Vec<i64>) = match way {
        HintWay::Forward => all.partition(|f| *f < now),
        HintWay::Back => all.partition(|f| *f > now),
    };
    let nearest = |of: Vec<i64>| of.into_iter().min_by_key(|f| f.abs_diff(now));
    nearest(behind).or_else(|| nearest(ahead))
}

/// The nearest frame on each side that he has vouched for.
pub(super) fn beside(trace: &Trace, frame: i64) -> [Option<i64>; 2] {
    let all = trace.vouched();
    [all.iter().rev().find(|f| **f < frame).copied(), all.iter().find(|f| **f > frame).copied()]
}

/// Both ways from a frame he has put right. Past all that is known it goes on to the end of what is used.
pub(super) fn around(trace: &Trace, at: i64, ends: [i64; 2]) -> Vec<Leg> {
    let others = Trace {
        anchors: trace.anchors.iter().filter(|(f, _)| **f != at).map(|(f, p)| (*f, *p)).collect(),
        ..trace.clone()
    };
    let [first, last] = others.reach().unwrap_or([at, at]);
    let [before, after] = beside(trace, at);
    let back = before.unwrap_or(if first < at { first } else { ends[0] });
    let ahead = after.unwrap_or(if last > at { last } else { ends[1] });
    [back, ahead].into_iter().filter(|to| *to != at).map(|to| Leg { from: at, to }).collect()
}

/// What an older job had left, without what the new one does anyway.
pub(super) fn left_over(old: &[Leg], new: &[Leg]) -> Vec<Leg> {
    let ends = |leg: &Leg| [leg.from.min(leg.to), leg.from.max(leg.to)];
    let mut all = Vec::new();
    for leg in old {
        let mut leg = *leg;
        for [first, last] in new.iter().map(ends) {
            let is_in = |f: i64| (first..=last).contains(&f);
            match (is_in(leg.from), is_in(leg.to)) {
                (true, true) => leg.from = leg.to,
                (true, false) => leg.from = if leg.to > leg.from { last } else { first },
                (false, true) => leg.to = if leg.to > leg.from { first } else { last },
                (false, false) => {}
            }
        }
        if leg.from != leg.to {
            all.push(leg);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_geom::Mat3;
    use app_project::content::FoundPose;

    fn trace(anchors: &[i64], found: std::ops::Range<i64>) -> Trace {
        let still = Mat3::IDENTITY.into();
        Trace {
            base: Some(10),
            anchors: anchors.iter().map(|f| (*f, still)).collect(),
            found: found.map(|f| (f, FoundPose { at: still, sure: 1.0 })).collect(),
            surface: None,
        }
    }

    #[test]
    fn from_the_playhead_to_the_nearest_he_has_vouched_for() {
        const ENDS: [i64; 2] = [0, 99];
        let run = |t: &Trace, now, way| onwards(t, now, way, ENDS).map(|l| (l.from, l.to));
        let new = trace(&[], 0..0);
        // The first time it begins where he drew, wherever he is.
        assert_eq!(run(&new, 40, HintWay::Forward), Some((10, 99)));
        assert_eq!(run(&new, 40, HintWay::Back), Some((10, 0)));
        assert_eq!(run(&new, 3, HintWay::Forward), Some((10, 99)));
        let half = trace(&[70], 11..50);
        assert_eq!(run(&half, 30, HintWay::Forward), Some((30, 70)));
        assert_eq!(run(&half, 30, HintWay::Back), Some((30, 10)));
        assert_eq!(run(&half, 60, HintWay::Forward), Some((49, 70)));
        assert_eq!(run(&half, 60, HintWay::Back), Some((70, 10)));
        assert_eq!(run(&trace(&[], 11..100), 99, HintWay::Forward), None);
    }

    #[test]
    fn what_he_puts_right_goes_to_the_nearest_on_each_side() {
        let legs = |t: &Trace, at| around(t, at, [0, 99]).iter().map(|l| l.to).collect::<Vec<_>>();
        assert_eq!(legs(&trace(&[40, 70], 11..90), 40), [10, 70]);
        assert_eq!(legs(&trace(&[70], 11..90), 70), [10, 89]);
        // It was lost before this: now it is found again, and goes on.
        assert_eq!(legs(&trace(&[70], 11..50), 70), [10, 99]);
        assert_eq!(legs(&trace(&[4], 11..50), 4), [0, 10]);
    }

    #[test]
    fn what_was_left_goes_on_where_the_new_one_ends() {
        let leg = |from, to| Leg { from, to };
        let new = [leg(20, 0), leg(20, 40)];
        assert_eq!(left_over(&[leg(40, 99)], &new), [leg(40, 99)]);
        assert_eq!(left_over(&[leg(30, 99)], &new), [leg(40, 99)]);
        assert_eq!(left_over(&[leg(10, 30)], &new), []);
    }
}
