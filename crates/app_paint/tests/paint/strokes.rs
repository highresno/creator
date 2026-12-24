//! From what the hand did to what is seen.

use crate::stroke;
use app_geom::Mat3;
use app_geom::draw::Mark as OutlineMark;
use app_paint::{
    Mark, PaintedStroke, Smoother, StrokeShape, StrokeShapes, bounds, dab_opacity, is_painted, on_layer, painted,
};
use app_project::content::{BrushStroke, Drawing};
use kurbo::Shape;
use std::sync::Arc;

fn drawing(strokes: Vec<BrushStroke>) -> Drawing {
    Drawing { strokes: strokes.into_iter().map(Arc::new).collect() }
}

fn line(y: f64) -> BrushStroke {
    stroke(&[[0.0, y, 1.0], [50.0, y, 1.0], [100.0, y, 1.0]])
}

fn show(drawing: &Drawing, from: f64, to: f64) -> Vec<PaintedStroke> {
    painted(drawing, from..to, &mut StrokeShapes::default(), 0.1)
}

/// How far to the right the line of a stroke goes.
fn reach(stroke: &PaintedStroke) -> f64 {
    let Mark::Outline(drawn) = &stroke.mark else { panic!("soft") };
    drawn.outline.bounding_box().x1
}

#[test]
fn the_line_goes_through_the_ends_and_never_leaves_a_gap() {
    let shape = StrokeShape::new(&stroke(&[[0.0, 0.0, 1.0], [100.0, 0.0, 1.0], [100.0, 100.0, 1.0]]));
    let ends = [shape.dabs[0].at, shape.dabs.last().unwrap().at];
    assert_eq!(ends.map(|p| (p.x.round(), p.y.round())), [(0.0, 0.0), (100.0, 100.0)]);
    assert!(shape.dabs.windows(2).all(|w| w[0].at.distance(w[1].at) < 2.1));
    assert!(shape.dabs.iter().all(|d| d.at.distance(kurbo::Point::new(100.0, 0.0)) > 17.0), "the corner is round");
    let dot = StrokeShape::new(&stroke(&[[5.0, 5.0, 1.0]]));
    assert_eq!((dot.dabs.len(), dot.length), (1, 1.0));
}

#[test]
fn an_even_sharp_stroke_is_one_line_and_pressure_makes_it_an_area() {
    let even = show(&drawing(vec![line(0.0)]), 0.0, 1.0);
    let Mark::Outline(drawn) = &even[0].mark else { panic!() };
    assert!(matches!(drawn.mark, OutlineMark::Stroke(pen) if pen.width == 10.0));
    let pressed = drawing(vec![stroke(&[[0.0, 0.0, 0.2], [50.0, 0.0, 0.6], [100.0, 0.0, 1.0]])]);
    let Mark::Outline(drawn) = &show(&pressed, 0.0, 1.0)[0].mark else { panic!() };
    assert_eq!(drawn.mark, OutlineMark::Fill);
    let area = drawn.outline.bounding_box();
    assert!((area.x0 + 1.0).abs() < 0.1 && (area.x1 - 105.0).abs() < 0.1, "{area:?}");
    // No holes, although the circles and what is between them overlap.
    assert!((1..100).all(|x| drawn.outline.winding(kurbo::Point::new(f64::from(x), 0.0)) != 0));
    let single = show(&drawing(vec![stroke(&[[5.0, 5.0, 1.0]])]), 0.0, 1.0);
    assert!(
        matches!(&single[0].mark, Mark::Outline(d) if d.mark == OutlineMark::Fill && d.outline.area().abs() > 75.0)
    );
}

#[test]
fn a_drawing_paints_itself_in_the_order_it_was_painted() {
    let two = drawing(vec![line(0.0), line(50.0)]);
    assert_eq!(show(&two, 0.0, 1.0).len(), 2);
    assert!(show(&two, 0.0, 0.0).is_empty());
    let half = show(&two, 0.0, 0.5);
    assert_eq!((half.len(), reach(&half[0]).round()), (1, 100.0));
    let more = show(&two, 0.0, 0.625);
    assert_eq!((more.len(), (reach(&more[1]) * 10.0).round()), (2, 250.0), "it stops between two dabs");
    assert_eq!(show(&two, 0.625, 0.0), more, "either way round");
    assert_eq!(show(&two, 0.5, 1.0).len(), 1);
}

#[test]
fn soft_dabs_fade_out_and_build_up() {
    assert_eq!([0.0, 0.5, 1.0].map(|s| dab_opacity(0.5, s)), [1.0, 1.0, 0.0]);
    assert!((dab_opacity(0.0, 0.5) - 0.5).abs() < 1e-9);
    assert_eq!(dab_opacity(1.0, 0.99), 1.0);
    let soft = BrushStroke { hardness: 0.3, flow: 0.2, opacity: 0.5, ..line(0.0) };
    let shown = show(&drawing(vec![soft]), 0.0, 0.5);
    let Mark::Dabs { dabs, flow, .. } = &shown[0].mark else { panic!() };
    assert_eq!((*flow, shown[0].opacity), (0.2, 0.5));
    assert!(dabs.iter().all(|d| d.at.x <= 50.0) && dabs.len() > 40);
}

#[test]
fn only_paint_can_be_clicked() {
    let mut shapes = StrokeShapes::default();
    let both = drawing(vec![line(0.0), BrushStroke { erase: true, ..line(300.0) }]);
    let hit = |at, reach| is_painted(&both, at, reach, &mut StrokeShapes::default());
    assert!(hit([50.0, 4.0], 0.0) && !hit([50.0, 8.0], 0.0) && hit([50.0, 8.0], 4.0) && !hit([50.0, 300.0], 0.0));
    assert!(bounds(&both, &mut shapes).unwrap().y1 < 10.0);
    assert_eq!(bounds(&Drawing::default(), &mut shapes), None);
}

#[test]
fn a_stroke_is_worked_out_once() {
    let mut shapes = StrokeShapes::default();
    let one = Arc::new(line(0.0));
    let first = shapes.of(&one);
    assert!(Arc::ptr_eq(&first, &shapes.of(&Arc::clone(&one))));
    for y in 0..2000 {
        shapes.of(&Arc::new(line(f64::from(y)))); // gone at once: must not be mistaken for the next one
        assert_eq!(shapes.of(&Arc::new(line(f64::from(y) + 0.5))).dabs[0].at.y, f64::from(y) + 0.5);
    }
    assert!(Arc::ptr_eq(&first, &shapes.of(&one)));
}

#[test]
fn a_smoothed_hand_lags_but_ends_where_it_let_go() {
    let mut hand = Smoother::new(0.5, 1.0, [0.0, 0.0, 1.0]);
    let at = hand.to([100.0, 0.0, 1.0]).unwrap();
    assert!((at[0] - 53.5).abs() < 1e-9);
    assert_eq!(hand.finish([100.0, 0.0]), Some([100.0, 0.0, 1.0]));
    let mut free = Smoother::new(0.0, 1.0, [0.0, 0.0, 1.0]);
    assert_eq!(free.to([100.0, 0.0, 0.5]), Some([100.0, 0.0, 0.5]));
    assert_eq!(free.to([100.01, 0.0, 0.5]), None);
    assert_eq!(free.finish([100.0, 0.0]), None);
}

#[test]
fn a_stroke_looks_the_same_on_a_scaled_layer() {
    let moved = on_layer(&line(10.0), &Mat3::scaled([0.5, 0.5]));
    assert_eq!((moved.size, moved.points[2]), (5.0, [50.0, 5.0, 1.0]));
}
