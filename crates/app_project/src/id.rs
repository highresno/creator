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
    /// A track in a comp's timeline.
    TrackId,
    /// A layer in a comp.
    LayerId,
    /// An effect, a shape, a node or another part in a list.
    ItemId,
    /// A mask, shared by everything in its comp.
    MaskId,
    /// A node graph, shared by the whole project.
    GraphId,
    /// A file in the Media panel.
    MediaId,
    /// A bin in the Media panel.
    BinId,
    /// A saved search in the Media panel.
    SmartBinId,
    /// A line pulled out of a ruler, in a comp.
    RulerGuideId,
    /// A keyframe. It keeps its id when it moves in time.
    KeyId,
    /// A marker on a comp or a layer.
    MarkerId,
    /// A saved choice of layers.
    GroupId,
);
