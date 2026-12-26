//! Which frames the answer is built on. Two frames that are nearly the same say nothing about distances.

use crate::{Seen, Sight, middle};
use std::collections::BTreeMap;

/// Never so far apart that the points between them are few.
const LONGEST: usize = 20;

pub fn picks(sight: &Sight) -> Vec<usize> {
    let enough = sight.size[0] * 0.012;
    let mut out: Vec<usize> = Vec::new();
    let mut last: BTreeMap<u32, [f64; 2]> = BTreeMap::new();
    for (frame, seen) in sight.frames.iter().enumerate().filter(|(_, s)| s.len() >= 12) {
        let Some(before) = out.last() else {
            out.push(frame);
            last = places(seen);
            continue;
        };
        let moved: Vec<f64> = shared(&last, seen).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).collect();
        let few = moved.len() * 10 < last.len() * 7;
        if few || frame - before >= LONGEST || middle(moved.into_iter()) > enough {
            out.push(frame);
            last = places(seen);
        }
    }
    let end = sight.frames.iter().rposition(|s| s.len() >= 12);
    if let Some(end) = end
        && out.last() != Some(&end)
    {
        out.push(end);
    }
    out
}

pub fn places(seen: &[Seen]) -> BTreeMap<u32, [f64; 2]> {
    seen.iter().map(|s| (s.point, s.at)).collect()
}

/// Points in both, from the first to the second.
pub fn shared<'a>(
    first: &'a BTreeMap<u32, [f64; 2]>,
    second: &'a [Seen],
) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + 'a {
    second.iter().filter_map(|s| Some((*first.get(&s.point)?, s.at)))
}
