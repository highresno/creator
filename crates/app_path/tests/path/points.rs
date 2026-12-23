//! Finding and changing points. Masks and vector layers use the same functions.

use crate::scene::{area, assert_near, line};
use app_geom::Mat3;
use app_path::{
    Part, PointAt, bend, ellipse, flip, insert, is_corner, is_smooth, make_smooth, move_points, nearest, outline,
    point_at, remove, reverse, segment, set_closed, set_handle,
};
use app_project::content::Path;
use kurbo::{Affine, ParamCurve};
use std::collections::BTreeSet;

const FIRST: PointAt = PointAt { contour: 0, point: 0 };

fn at(point: usize) -> PointAt {
    PointAt { point, ..FIRST }
}

fn oval() -> Path {
    Path { contours: vec![ellipse([200.0, 100.0])] }
}

#[test]
fn a_new_point_leaves_the_curve_as_it_was() {
    let more = insert(&oval(), at(3), 0.3); // the side that closes it
    assert_eq!(more.contours[0].points.len(), 5);
    assert_near(area(&outline(&more)), area(&outline(&oval())), 1e-6);
    assert!(is_smooth(&more.contours[0].points[4]));
    assert_eq!(insert(&oval(), at(9), 0.5), oval());
}

#[test]
fn points_are_taken_away_and_an_empty_line_goes() {
    let three = remove(&oval(), &BTreeSet::from([at(1)]));
    assert!(three.contours[0].closed && three.contours[0].points.len() == 3);
    let two = remove(&oval(), &BTreeSet::from([at(1), at(2)]));
    assert!(!two.contours[0].closed);
    assert!(remove(&oval(), &BTreeSet::from([at(0), at(1), at(2)])).contours.is_empty());
}

#[test]
fn a_corner_becomes_smooth_and_back() {
    let square = line(true, &[[0.0, 0.0], [90.0, 0.0], [90.0, 90.0], [0.0, 90.0]]);
    let smooth = flip(&square, at(1));
    assert!(is_smooth(&smooth.contours[0].points[1]));
    assert!(is_corner(&flip(&smooth, at(1)).contours[0].points[1]));
    let open = make_smooth(&set_closed(&square, false), FIRST);
    assert_eq!(open.contours[0].points[0].before, [0.0, 0.0], "an open end has nothing before it");
}

#[test]
fn a_handle_takes_the_other_one_along_when_asked() {
    let moved = set_handle(&oval(), FIRST, Part::After, [0.0, 80.0], true);
    let point = moved.contours[0].points[0];
    assert_eq!(point.after, [0.0, 80.0]);
    assert_near(point.before[1], -100.0 * 0.552_284_749_8, 1e-9);
    let free = set_handle(&oval(), FIRST, Part::Before, [5.0, 5.0], false);
    assert_eq!(free.contours[0].points[0].after, oval().contours[0].points[0].after);
}

#[test]
fn a_bent_curve_follows_the_pointer_and_a_straight_side_moves() {
    for t in [0.1, 0.4, 0.5, 0.7, 0.95] {
        let before = segment(&oval().contours[0], 3).unwrap().eval(t);
        let after = segment(&bend(&oval(), at(3), t, [7.0, -9.0]).contours[0], 3).unwrap().eval(t);
        assert_near(after.x - before.x, 7.0, 1e-9);
        assert_near(after.y - before.y, -9.0, 1e-9);
    }
    let square = line(true, &[[0.0, 0.0], [90.0, 0.0], [90.0, 90.0], [0.0, 90.0]]);
    let moved = bend(&square, at(3), 0.5, [-10.0, 0.0]);
    let points = moved.contours[0].points.iter().map(|p| p.at).collect::<Vec<_>>();
    assert_eq!(points, [[-10.0, 0.0], [90.0, 0.0], [90.0, 90.0], [-10.0, 90.0]]);
}

#[test]
fn picked_points_turn_and_grow_together() {
    let moved = move_points(&oval(), &BTreeSet::from([at(1)]), &Affine::scale(2.0));
    let (point, was) = (moved.contours[0].points[1], oval().contours[0].points[1]);
    assert_eq!((point.at, point.after), (was.at.map(|n| n * 2.0), was.after.map(|n| n * 2.0)));
    assert_eq!(moved.contours[0].points[0], oval().contours[0].points[0]);
}

#[test]
fn reversed_twice_is_the_same() {
    assert_ne!(reverse(&oval()), oval());
    assert_eq!(reverse(&reverse(&oval())), oval());
    assert_near(area(&outline(&reverse(&oval()))), area(&outline(&oval())), 1e-9);
}

#[test]
fn the_pointer_reaches_handles_of_picked_points_then_points() {
    let zoom = Mat3::scaled([2.0, 2.0]);
    let hit = |picked: &[PointAt], pointer| {
        point_at(&oval(), &picked.iter().copied().collect(), &zoom, pointer, 8.0).map(|h| (h.at.point, h.part))
    };
    assert_eq!(hit(&[], [203.0, 3.0]), Some((1, Part::Point)));
    assert_eq!(hit(&[], [210.0, 3.0]), None);
    let handle = [2.0 * 100.0 * 0.552, -100.0];
    assert_eq!(hit(&[], handle), None);
    assert_eq!(hit(&[at(0)], handle), Some((0, Part::After)));
}

#[test]
fn the_nearest_spot_is_found_as_seen_on_screen() {
    let near = nearest(&oval(), &Mat3::scaled([2.0, 2.0]), [0.0, 130.0]).unwrap();
    assert_near(near.distance, 30.0, 1e-3);
    assert_near(near.at[0], 0.0, 0.1);
    assert_near(near.at[1], 50.0, 1e-3);
    assert_eq!(nearest(&Path::default(), &Mat3::IDENTITY, [0.0; 2]), None);
}
