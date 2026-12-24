//! Expressions: values worked out by code he writes. JavaScript with the After Effects names.
//!
//! What he types and what is saved are not the same. He sees the names things have now; saved are ids and code names,
//! so a rename never breaks anything (`written`). An expression can not hang or crash the app, can not reach anything
//! outside the project, and gives the same answer for the same frame every time (`engine`, `language.js`).

mod changes;
mod engine;
mod host;
mod names;
mod numbers;
mod parse;
mod tokens;
mod translate;
mod written;

pub use changes::{remove, set, to_keys, turn};
pub use engine::{Scripts, check, words};
pub use numbers::{CodeNumber, numbers, with_number};
pub use written::{address, fault_text, following, shown, written};
