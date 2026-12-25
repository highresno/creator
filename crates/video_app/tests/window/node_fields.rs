//! Fields he takes hold of in a node. The board there is moved and zoomed, so a place on it is not one on the screen.

use crate::bench::Bench;
use crate::nodes::{on_screen, panel};
use app_project::content::{Curves, Gradient};
use app_project::{Address, ItemId, Thing, Value};
use app_ui_kit::tokens;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use std::sync::Arc;

/// Notches of the wheel from where the node fills the panel: far away, and near.
const ZOOMS: [f32; 2] = [-4.0, 1.0];
/// Between the square of a curve and its line.
const EDGE: f64 = 7.0;
/// Wide enough for the buttons of all four colours, also when their words are long.
const ROOMY: f64 = 592.0;

struct OnNode {
    bench: Bench,
    node: ItemId,
    /// The left end of the line or the strip on the board, how long it is, and the middle of the numbers under it.
    left: f64,
    wide: f64,
    numbers: f64,
}

impl OnNode {
    /// A graph with this node on it. `label` = what stands before a number under the field. `width` = that
    /// of the node, when not as it comes.
    fn open(kind: &str, (label, edge): (&str, f64), width: Option<f64>, zoom: f32) -> Self {
        let mut bench = Bench::with(&["layer.new_solid", "effect.effect_nodes", "nodes.open_panel"]);
        let room = panel(&mut bench);
        bench.point(room.center().x, room.bottom() - 10.0);
        bench.settle();
        bench.window().desk.run("area.maximize");
        bench.settle();
        bench.point(10.0, 10.0);
        bench.settle();
        bench.window().desk.run(&format!("nodes.add_{kind}"));
        if width.is_some() {
            bench.window().desk.app.set_node_width(width).unwrap();
            bench.settle();
        }
        bench.window().desk.run("nodes.frame_selected");
        bench.settle();
        let app = &bench.window().desk.app;
        let node = app.open_graph().unwrap().nodes().iter().find(|n| n.kind.as_str() == kind).unwrap().id;
        let left = app.open_graph().unwrap().place(node)[0] + f64::from(tokens::SPACE_2) + edge;
        let wide = app.board().unwrap().width(node) - 2.0 * (f64::from(tokens::SPACE_2) + edge);
        bench.point(room.center().x, 450.0);
        bench.wheel(zoom, Modifiers::NONE);
        let words = bench.find(app_labels::text(label)).unwrap();
        bench.point(words.x, words.y);
        bench.settle();
        let numbers = bench.window().desk.app.session.nodes.pointer.unwrap()[1];
        Self { bench, node, left, wide, numbers }
    }

    fn value(&mut self, param: &str) -> Value {
        let at = Address::new(Thing::Item(self.node), param);
        self.bench.window().desk.app.value_now(&at).unwrap()
    }

    fn curves(&mut self) -> Arc<Curves> {
        let Value::Curves(curves) = self.value("curves") else { panic!("no curves") };
        curves
    }

    fn ramp(&mut self) -> Arc<Gradient> {
        let Value::Gradient(ramp) = self.value("ramp") else { panic!("no gradient") };
        ramp
    }

    /// A place on the graph of a curve.
    fn on_curve(&mut self, x: f64, y: f64) -> [f32; 2] {
        let bottom = self.numbers - f64::from(tokens::CONTROL_SMALL / 2.0 + tokens::SPACE_2) - EDGE;
        on_screen(&mut self.bench, [self.left + x * self.wide, bottom - y * self.wide])
    }

    /// A place along a gradient: on the strip, or on the stops under it.
    fn on_ramp(&mut self, x: f64, stops: bool) -> [f32; 2] {
        let stop = self.numbers - f64::from(tokens::CONTROL_SMALL / 2.0 + tokens::SPACE_2 + tokens::STOP / 2.0);
        let strip = stop - f64::from(tokens::STOP / 2.0 + tokens::SPACE_1 + tokens::RAMP / 2.0);
        on_screen(&mut self.bench, [self.left + x * self.wide, if stops { stop } else { strip }])
    }

    /// Down and up before there is a new picture.
    fn press_quickly(&mut self, [x, y]: [f32; 2]) {
        let pos: Pos2 = pos2(x, y);
        self.bench.point(x, y);
        for pressed in [true, false] {
            let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
            self.bench.harness.input_mut().events.push(Event::PointerButton { pos, button, pressed, modifiers });
        }
        self.bench.settle();
    }

    fn undo(&mut self) {
        self.bench.key(Modifiers::CTRL, Key::Z);
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.03
}

#[test]
fn a_press_on_a_curve_in_a_node_makes_a_point_there_and_leaves_the_ends() {
    for zoom in ZOOMS {
        let mut on = OnNode::open("curves", ("curve.out", EDGE), Some(ROOMY), zoom);
        for channel in 0..4 {
            // The buttons for the colours have words that may change, so they are found by them.
            let name = ["curve.all", "curve.red", "curve.green", "curve.blue"][channel];
            on.bench.choose(name);
            let at = on.on_curve(0.3, 0.6);
            if channel == 0 {
                on.press_quickly(at)
            } else {
                on.bench.press(at[0], at[1])
            }
            let _ = on.bench.picture(&format!("node_curve_{zoom}"));
            let points = on.curves().points(channel).to_vec();
            assert!(
                points.len() == 3 && near(points[1][0], 0.3) && near(points[1][1], 0.6),
                "{zoom} {name} {points:?}"
            );
            assert_eq!([points[0], points[2]], [[0.0, 0.0], [1.0, 1.0]]);
            let to = on.on_curve(0.6, 0.2);
            on.bench.drag(at, to);
            let points = on.curves().points(channel).to_vec();
            assert!(points.len() == 3 && near(points[1][0], 0.6) && near(points[1][1], 0.2), "{zoom} {points:?}");
            on.undo();
            on.undo();
            assert!(on.curves().is_straight());
        }
    }
}

#[test]
fn the_end_of_a_curve_in_a_node_is_only_moved_by_a_drag() {
    for zoom in ZOOMS {
        let mut on = OnNode::open("curves", ("curve.out", EDGE), None, zoom);
        let end = on.on_curve(1.0, 1.0);
        on.bench.press(end[0], end[1]);
        assert!(on.curves().is_straight(), "{zoom} {:?}", on.curves().points(0));
        let to = on.on_curve(1.0, 0.7);
        on.bench.drag(end, to);
        let points = on.curves().points(0).to_vec();
        assert!(points.len() == 2 && near(points[1][0], 1.0) && near(points[1][1], 0.7), "{zoom} {points:?}");
    }
}

#[test]
fn a_gradient_in_a_node_gets_stops_that_are_moved_coloured_and_pulled_out() {
    for zoom in ZOOMS {
        let mut on = OnNode::open("gradient_map", ("ramp.place", 0.0), None, zoom);
        let at = on.on_ramp(0.3, false);
        on.press_quickly(at);
        let now = on.ramp();
        assert!(now.stops.len() == 3 && near(now.stops[1].at, 0.3), "{zoom} {now:?}");
        let (from, to) = (on.on_ramp(0.3, true), on.on_ramp(0.6, true));
        on.bench.drag(from, to);
        assert!(near(on.ramp().stops[1].at, 0.6), "{zoom} {:?}", on.ramp());
        // Its colour, from the picker.
        on.bench.press_twice(to[0], to[1]);
        assert!(app_ui_kit::picker::is_open(&on.bench.harness.ctx), "{zoom}");
        let _ = on.bench.picture(&format!("node_ramp_{zoom}"));
        on.bench.key(Modifiers::NONE, Key::Escape);
        // Far under the strip it is let go.
        let far = on.on_ramp(0.6, true);
        on.bench.drag(to, [far[0], far[1] + 200.0]);
        assert_eq!(on.ramp().stops.len(), 2, "{zoom}");
    }
}
