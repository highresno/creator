//! What light does inside a camera lens: where a lamp is thrown back and forth between the glass and lands as reflections
//! on the picture. Numbers only; the engine draws them, and the viewer finds the one he points at.
//!
//! Lengths are in millimetres. The picture is 36 mm along its longest side, with the middle at 0 and y going up.

mod design;
mod net;
mod plan;
mod trace;

pub use design::{Glass, Lens, Surface};
pub use net::Net;
pub use plan::{Change, Flare, Lamp, Map, Pair, Plan, Plans, Reflection, Setup, TURN, WAVES};
pub use trace::Coating;

/// How long the longest side of the picture is.
pub const FILM: f64 = 36.0;

/// Always the same for the same number, 0 to 1, with nothing to see between one and the next.
pub fn scattered(n: usize) -> f64 {
    let x = (n as f64 * 127.1 + 11.7).sin() * 43_758.545_3;
    x - x.floor()
}
