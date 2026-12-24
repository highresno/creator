//! What is picked and searched for in the Media panel.

use app_project::{BinId, SmartBinId, Thing};
use std::collections::BTreeSet;

/// Where in the media he looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaPlace {
    All,
    NoBin,
    Recent,
    Favorites,
    Unused,
    Missing,
    Bin(BinId),
    SmartBin(SmartBinId),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaSession {
    /// Files and comps. May hold some that are gone.
    pub picked: BTreeSet<Thing>,
}

impl MediaSession {
    pub fn pick(&mut self, things: impl IntoIterator<Item = Thing>) {
        self.picked = things.into_iter().collect();
    }
}
