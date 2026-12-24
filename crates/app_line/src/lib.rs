//! How another program on this computer reaches the app: the 3D program, and the bridge an AI uses. Only this computer
//! can call, and only who knows the word that is new each time the app starts.
//!
//! What is said is JSON with its length in front. What it means belongs to those who use this.

mod door;
pub mod for_ai;
mod message;
mod quiet;

pub use door::Door;
pub use message::{receive, send};
pub use quiet::without_a_window;
