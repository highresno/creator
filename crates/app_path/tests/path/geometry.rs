//! What can be done to an outline, checked against areas and lengths that can be worked out by hand.

use crate::scene::{area, assert_near, line};
use app_geom::draw::{Cap, Join, Pen, Side};
use app_path::{
    Combine, combine, ellipse, grow, outline, polygon, rectangle, rounded, soft_edge, star, stroke_area, trimmed,
};
use app_project::content::{Contour, Path};
use kurbo::{Affine, BezPath, ParamCurveArclen, Shape};
use std::f64::consts::PI;

const TOLERANCE: f64 = 0.01;

fn drawn(contour: Contour) -> BezPath {
    outline(&Path { contours: vec![contour] })
}

fn square(size: f64) -> BezPath {
    drawn(rectangle([size, size]))
}

fn length(path: &BezPath) -> f64 {
    path.segments().map(|s| s.arclen(1e-6)).sum()
}

fn pen(width: f64, side: Side) -> Pen {
    Pen { width, side, join: Join::Miter, cap: Cap::Butt, miter_limit: 10.0, dash: None, dash_shift: 0.0 }
}

#[test]
fn forms_have_the_size_that_was_asked_for() {
    assert_near(area(&drawn(rectangle([40.0, 30.0]))), 1200.0, 1e-9);
    assert_near(area(&drawn(ellipse([200.0, 100.0]))), PI * 100.0 * 50.0, 10.0);
    let hexagon = polygon([100.0, 100.0], 6);
    assert_eq!(hexagon.points.len(), 6);
    assert_near(hexagon.points[0].at[1], -50.0, 1e-9);
    let star = star([100.0, 100.0], 5, 0.4);
    assert_eq!(star.points.len(), 10);
    assert_near(star.points[1].at[0].hypot(star.points[1].at[1]), 20.0, 1e-9);
}

#[test]
fn round_corners_are_parts_of_a_circle() {
    let mut round = BezPath::new();
    rounded(&rectangle([100.0, 100.0]), 20.0, &mut round);
    assert_near(area(&round), 10_000.0 - (4.0 - PI) * 400.0, 0.5);
    assert_near(length(&round), 4.0 * 60.0 + 2.0 * PI * 20.0, 0.1);
    let mut most = BezPath::new();
    rounded(&rectangle([100.0, 100.0]), 5000.0, &mut most);
    assert_near(area(&most), PI * 2500.0, 20.0); // no further than a circle

    // An open line keeps its ends, and only the corner between them is cut.
    let mut open = BezPath::new();
    rounded(&line(false, &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]]).contours[0], 10.0, &mut open);
    assert_near(length(&open), 180.0 + PI * 5.0, 0.05);
    assert_eq!(open.bounding_box(), kurbo::Rect::new(0.0, 0.0, 100.0, 100.0));
}

#[test]
fn areas_are_added_cut_and_shared() {
    let (a, b) = (square(100.0), Affine::translate((50.0, 0.0)) * square(100.0));
    let got = |how| area(&combine(&a, &b, how, TOLERANCE));
    assert_near(got(Combine::Add), 15_000.0, 0.1);
    assert_near(got(Combine::Subtract), 5000.0, 0.1);
    assert_near(got(Combine::Intersect), 5000.0, 0.1);
    assert_near(got(Combine::Exclude), 10_000.0, 0.1);
    // A hole stays a hole, whichever way round the two were drawn.
    let hole = square(50.0);
    for hole in [hole.clone(), hole.reverse_subpaths()] {
        let ring = combine(&a, &hole, Combine::Subtract, TOLERANCE);
        assert_near(area(&ring), 7500.0, 0.1);
        assert_eq!(ring.winding(kurbo::Point::ZERO), 0);
    }
}

#[test]
fn an_offset_grows_shrinks_and_leaves_open_lines_alone() {
    let a = square(100.0);
    assert_near(area(&grow(&a, 10.0, Join::Miter, TOLERANCE)), 14_400.0, 0.5);
    assert_near(area(&grow(&a, 10.0, Join::Round, TOLERANCE)), 14_000.0 + PI * 100.0, 1.0);
    assert_near(area(&grow(&a, 10.0, Join::Bevel, TOLERANCE)), 14_200.0, 0.5);
    assert_near(area(&grow(&a, -10.0, Join::Miter, TOLERANCE)), 6400.0, 0.5);
    assert_near(area(&grow(&a, -60.0, Join::Round, TOLERANCE)), 0.0, 1e-9);
    assert_near(area(&grow(&a.reverse_subpaths(), 10.0, Join::Miter, TOLERANCE)), 14_400.0, 0.5);
    let open = outline(&line(false, &[[0.0, 0.0], [100.0, 0.0]]));
    assert_eq!(grow(&open, 10.0, Join::Round, TOLERANCE), open);
}

#[test]
fn trim_measures_all_lines_together_and_goes_round_the_end() {
    let a = square(100.0);
    assert_near(length(&trimmed(&a, 0.25, 0.75)), 200.0, 1e-3);
    assert_eq!(trimmed(&a, 0.0, 1.0), a);
    assert!(trimmed(&a, 0.4, 0.4).elements().is_empty());
    assert_eq!(trimmed(&a, 0.75, 0.25), trimmed(&a, 0.25, 0.75));
    let across = trimmed(&a, 0.9, 1.1);
    assert_eq!(across.subpaths().count(), 1, "the end and the start are one piece");
    assert_near(length(&across), 80.0, 1e-3);
    assert_near(length(&trimmed(&a, -0.1, 0.1)), 80.0, 1e-3);

    let mut two = square(100.0);
    two.extend((Affine::translate((500.0, 0.0)) * square(100.0)).iter());
    let half = trimmed(&two, 0.0, 0.5);
    assert_near(length(&half), 400.0, 1e-3);
    assert!(half.bounding_box().x1 < 100.0, "the first one is whole before the second one starts");
    // Curves stay curves.
    let curve = trimmed(&drawn(ellipse([100.0, 100.0])), 0.1, 0.4);
    assert!(curve.segments().all(|s| matches!(s, kurbo::PathSeg::Cubic(_))));
    assert_near(length(&curve), PI * 100.0 * 0.3, 0.1);
}

#[test]
fn a_pen_goes_on_inside_or_outside_the_line() {
    let a = square(100.0);
    // Added to nothing, so what the pen covers twice counts once.
    let once = |area: BezPath| combine(&area, &BezPath::new(), Combine::Add, TOLERANCE);
    let got = |side| area(&once(stroke_area(&a, &pen(10.0, side), TOLERANCE)));
    assert_near(got(Side::Center), 110.0 * 110.0 - 90.0 * 90.0, 0.5);
    assert_near(got(Side::Inside), 100.0 * 100.0 - 80.0 * 80.0, 0.5);
    assert_near(got(Side::Outside), 120.0 * 120.0 - 100.0 * 100.0, 0.5);
    let open = outline(&line(false, &[[0.0, 0.0], [100.0, 0.0]]));
    assert_near(area(&stroke_area(&open, &pen(10.0, Side::Inside), TOLERANCE)), 1000.0, 0.5);
}

#[test]
fn a_pen_far_wider_than_the_shape_leaves_no_holes() {
    let circle = drawn(ellipse([40.0, 40.0]));
    for join in [Join::Miter, Join::Round, Join::Bevel] {
        let pen = Pen { join, ..pen(120.0, Side::Center) };
        assert_near(area(&stroke_area(&circle, &pen, TOLERANCE)), PI * 80.0 * 80.0, 60.0);
        let inside = stroke_area(&square(100.0), &pen, TOLERANCE).winding(kurbo::Point::new(1.0, 2.0));
        assert_ne!(inside, 0, "the middle is covered from all sides");
    }
}

#[test]
fn dashes_have_a_length_a_gap_and_a_place() {
    let open = outline(&line(false, &[[0.0, 0.0], [100.0, 0.0]]));
    let dashed = |dash_shift| {
        let pen = Pen { dash: Some([10.0, 15.0]), dash_shift, ..pen(2.0, Side::Center) };
        stroke_area(&open, &pen, TOLERANCE)
    };
    assert_near(area(&dashed(0.0)), 4.0 * 10.0 * 2.0, 0.01);
    assert_near(dashed(5.0).bounding_box().x0, 5.0, 1e-6);
}

#[test]
fn a_soft_edge_points_away_from_the_shape() {
    let mut shape = rectangle([100.0, 100.0]);
    assert_eq!(soft_edge(&shape, Affine::IDENTITY), None);
    shape.points.iter_mut().for_each(|p| p.feather = 10.0);
    for contour in [shape.clone(), Contour { points: shape.points.iter().rev().copied().collect(), ..shape }] {
        let edge = soft_edge(&contour, Affine::scale(2.0)).unwrap();
        assert!(edge.iter().all(|e| (e.at + e.fade).to_vec2().hypot() > e.at.to_vec2().hypot()));
        assert!(edge.iter().all(|e| (e.fade.hypot() - 20.0).abs() < 1e-9), "it grows with the shape");
    }
}
