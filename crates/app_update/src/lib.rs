//! The app keeps itself new. Every change that passes the tests becomes a build on GitHub; this fetches it, checks it,
//! puts it in the place of the old one, and goes back by itself when the new one does not come up. Why it is done this
//! way: `docs/decisions/0014-updates.md`. No window here: `Updates::look` says what to show.

mod builds;
mod fetch;
mod place;
mod state;
mod updates;

pub use builds::{Build, Channel, Note, own_build, quick_build};
pub use place::{finish, is_up};
pub use state::Entry;
pub use updates::{Fault, Look, Step, Updates};
