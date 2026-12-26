//! The app keeps itself new. Every change that passes the tests becomes a build on GitHub; this fetches it, checks it,
//! puts it in the place of the old one, and goes back by itself when the new one does not come up. With the project beside
//! the program, Experimental is built here instead. Why it is done this way: `docs/decisions/0014-updates.md` and
//! `docs/decisions/0021-built-on-his-pc.md`. No window here: `Updates::look` says what to show.

mod before;
mod builds;
mod fetch;
mod local;
mod place;
mod state;
mod updates;

pub use builds::{Build, Channel, Note};
pub use fetch::{FetchFault, file as fetch_file, quiet, sha256};
pub use place::{finish, is_up};
pub use state::Entry;
pub use updates::{Fault, Look, Step, Updates};
