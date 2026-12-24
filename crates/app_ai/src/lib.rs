//! An AI he has asked works in the app: what it can read, change, run, look at and export. It has hands of its own, so
//! nothing he looks at moves, and all it does for one request is one step for him to take back.
//!
//! No window and no graphics card here: whoever has them hands the calls on ([`Helper::call`]), and makes the pictures
//! that are asked for ([`Reply::Pictures`]).

mod change;
mod export;
mod find;
mod look;
mod read;
mod refs;
mod requests;
mod run;
mod tools;
mod values;

pub use look::{Pictures, Wanted};
pub use requests::{Helper, Reply};
pub use tools::{INSTRUCTIONS, tools};

/// Why something was not done, in words the AI can act on.
type Refusal = String;
