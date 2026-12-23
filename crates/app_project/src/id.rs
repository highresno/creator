//! Ids. Every thing in a project has a number that is never used again, also not after undo.
//! Point at things with an id, never with a name or a place in a list.

use serde::{Deserialize, Serialize};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
            #[serde(transparent)]
            pub struct $name(u64);

            impl AnyId for $name {
                fn from_number(number: u64) -> Self {
                    Self(number)
                }
                fn number(self) -> u64 {
                    self.0
                }
            }
        )+
    };
}

/// What all ids have in common.
pub trait AnyId: Copy {
    /// For reading files and for tests. A new thing gets its id from `Edit::new_id`.
    fn from_number(number: u64) -> Self;
    fn number(self) -> u64;
}

ids!(
    /// A comp.
    CompId,
    /// A layer in a comp.
    LayerId,
    /// An effect on a layer.
    EffectId,
    /// A track in a comp's timeline.
    TrackId,
    /// A file or a comp in the Media panel.
    MediaId,
);
