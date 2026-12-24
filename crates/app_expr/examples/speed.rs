//! `cargo run --release -p app_expr --example speed`: what an expression costs on this machine.

use app_expr::Scripts;
use app_project::{Address, EditError, Eval, LayerKind, Name, Place, Span, Store};
use app_time::{Fps, Frame};
use std::time::Instant;

fn main() -> Result<(), EditError> {
    let codes = [
        "time * 50",
        "value + [10, 0]",
        "wiggle(2, 30)",
        "thisComp.layer(\"A\").transform.position",
        "loopOut()",
        "let s = 0; for (let i = 0; i < 1000; i++) s += Math.sin(i * time); s",
    ];
    for code in codes {
        let mut store = Store::default();
        let at = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250));
            let track = e.comp(comp)?.tracks.first().map(|t| t.id).ok_or(EditError::Missing("track"))?;
            let span = |s| Span { start: Frame(s), end: Frame(s + 250) };
            e.add_layer(comp, track, span(0), LayerKind::Solid, Name::own("A"))?;
            let layer = e.add_layer(comp, track, span(250), LayerKind::Solid, Name::own("B"))?;
            let at = Address::layer(layer, "position");
            app_expr::set(e, &at, code, None)?;
            Ok(at)
        })?;
        let project = store.project();
        let once = Instant::now();
        let _ = Eval::new(project).with_expressions(&Scripts).on_frame(&at, Frame(1));
        let first = once.elapsed();
        let began = Instant::now();
        for frame in 0..5000 {
            let _ = Eval::new(project).with_expressions(&Scripts).on_frame(&at, Frame(frame));
        }
        println!("{:>9.1?} each, first {first:>7.1?}: {code}", began.elapsed() / 5000);
    }
    Ok(())
}
