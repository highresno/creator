//! The lenses are the ones in the patents, and a reflection behaves as in a photo.

use app_lens::{Change, Coating, Flare, Glass, Lamp, Lens, Pair, Setup};
use std::collections::BTreeMap;

fn flare(glass: Glass, at: [f64; 2]) -> Flare {
    let coating = Coating { amount: 0.4, wave: 0.52 };
    let setup = Setup { glass, is_squeezed: false, stop: 8.0, blades: 9, round: 0.2, coating, reflections: 1.0 };
    Flare { setup, lamp: Lamp { at, radius: 0.24, light: [2600.0; 3] }, changes: BTreeMap::new() }
}

#[test]
fn the_lenses_are_as_long_as_the_patents_say() {
    for (glass, focal) in [(Glass::Gauss, 49.97), (Glass::Sonnar, 46.22), (Glass::Heliar, 50.0)] {
        for squeezed in [false, true] {
            let lens = Lens::of(glass, squeezed);
            assert!((lens.focal - focal).abs() < 0.01, "{glass:?} {}", lens.focal);
            assert!(std::ptr::eq(lens, Lens::of(glass, squeezed)));
        }
    }
}

#[test]
fn the_brightest_reflections_lie_across_the_middle_from_the_lamp() {
    let plan = flare(Glass::Gauss, [-7.5, 5.2]).plan();
    assert!(plan.reflections.len() > 10, "{}", plan.reflections.len());
    // One of the few brightest is the lamp turned round, as in every photo.
    let turned = plan.reflections.iter().take(12).any(|r| {
        let [x, y] = r.middle;
        (x - 7.5).hypot(y + 5.2) < 3.0
    });
    assert!(turned, "{:?}", plan.reflections.iter().take(12).map(|r| r.middle).collect::<Vec<_>>());
    // All of them lie on the line through the lamp and the middle.
    for r in &plan.reflections {
        let [x, y] = r.middle;
        assert!((x * 5.2 + y * 7.5).abs() / 7.5_f64.hypot(5.2) < 0.7, "{:?}", r.middle);
    }
}

#[test]
fn nothing_jumps_when_the_lamp_moves() {
    let places = |step: i32| -> BTreeMap<Pair, [f64; 3]> {
        let plan = flare(Glass::Gauss, [-9.0 + f64::from(step) * 0.01, 4.0]).plan();
        // Where its middle is counts as much as it is widened around it.
        plan.reflections.iter().map(|r| (r.pair, [r.middle[0], r.middle[1], r.widen[0] - 1.0])).collect()
    };
    let all: Vec<_> = (0..200).map(places).collect();
    for (step, three) in all.windows(3).enumerate() {
        for (pair, [x, y, _]) in &three[0] {
            let (Some([bx, by, wider]), Some([cx, cy, _])) = (three[1].get(pair), three[2].get(pair)) else { continue };
            // It goes on as it went.
            let turn = (cx - 2.0 * bx + x).hypot(cy - 2.0 * by + y);
            assert!(turn * wider < 0.05, "{pair:?} at {step}: {turn} times {wider}");
        }
    }
}

#[test]
fn what_is_under_the_pointer_is_found_and_a_hidden_one_last() {
    let mut flare = flare(Glass::Gauss, [-7.5, 5.2]);
    let plan = flare.plan();
    let first =
        plan.reflections.iter().find(|r| r.size[0] < 3.0 && plan.map().under(r.middle).contains(&r.pair)).unwrap();
    let (pair, at) = (first.pair, first.middle);
    let (edge, is_hidden) = plan.outline(pair).unwrap();
    assert!(edge.len() > 10 && !is_hidden);
    flare.changes.insert(pair, Change { is_hidden: true, ..Change::NONE });
    let plan = flare.plan();
    assert_eq!(plan.map().under(at).last(), Some(&pair));
    assert!(plan.outline(pair).unwrap().1);
    assert!(plan.map().under([400.0, 400.0]).is_empty());
}

#[test]
fn a_pair_has_a_number_of_its_own() {
    let all: std::collections::BTreeSet<_> = (1..22).flat_map(|b| (0..b).map(move |a| Pair(a, b).number())).collect();
    assert_eq!((all.len(), all.first(), all.last()), (231, Some(&1), Some(&231)));
}
