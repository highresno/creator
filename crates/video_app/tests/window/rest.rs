//! When nothing happens nothing is drawn: the machine is quiet, and the card is free for what he does next to it.

use crate::bench::Bench;
use egui::{Key, Modifiers};

fn rests(bench: &mut Bench, when: &str) {
    bench.until(when, |bench| {
        // Long enough for all that glides into place.
        for _ in 0..12 {
            bench.harness.step();
        }
        !bench.harness.ctx.has_requested_repaint()
    });
}

#[test]
fn the_window_rests_when_nothing_happens() {
    let mut bench = Bench::open();
    rests(&mut bench, "an empty window");
    for id in ["comp.new", "layer.new_solid", "effect.glow", "text.new", "layer.new_camera", "key.position"] {
        bench.window().desk.run(id);
        if bench.window().desk.app.typing().is_some() {
            // The caret blinks as long as he writes.
            bench.write("Words");
            bench.key(Modifiers::NONE, Key::Escape);
        }
        rests(&mut bench, id);
    }
    bench.point(600.0, 300.0);
    rests(&mut bench, "the pointer over the viewer");
    bench.window().desk.run("layer.new_solid");
    bench.settle();
    bench.key(Modifiers::NONE, Key::G);
    bench.point(700.0, 340.0);
    assert!(bench.window().desk.app.store.is_dragging());
    rests(&mut bench, "a layer held still");
    bench.press(700.0, 340.0);
    rests(&mut bench, "let go");
    bench.key(Modifiers::CTRL, Key::Space);
    rests(&mut bench, "the search");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.window().desk.run("nodes.open_panel");
    rests(&mut bench, "the nodes");
    bench.window().desk.run("time.play");
    bench.harness.step();
    assert!(bench.harness.ctx.has_requested_repaint(), "this would be seen if it did not rest");
}
