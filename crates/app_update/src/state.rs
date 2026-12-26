//! What is remembered about updates, in a file of its own beside the program: a new version reads what the old one wrote.

use crate::Channel;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// An update that was put in place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub commit: String,
    pub channel: Channel,
    /// Seconds since 1970.
    pub at: u64,
    /// What was new in it.
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct State {
    /// `None` = the one this program is from.
    pub channel: Option<Channel>,
    pub automatic: bool,
    /// The newest first.
    pub history: Vec<Entry>,
    /// Commits that did not come up. Never taken by itself again.
    pub bad: Vec<String>,
    /// The last one that could not be built here. Never tried again by itself.
    pub not_built: Option<String>,
    /// The one that was gone back from, until he has been told.
    pub went_back: Option<String>,
    /// The last one could not be put in place. The program is as it was.
    pub not_placed: bool,
    /// What is being put in place, for the history when it has come up.
    pub coming: Option<Entry>,
}

const FILE: &str = "updates.json";
const MOST: usize = 100;

impl State {
    pub fn read(folder: &Path) -> Self {
        let text = fs::read_to_string(folder.join(FILE)).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn write(&self, folder: &Path) {
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        if let Err(why) = app_format::write_whole(&folder.join(FILE), &text) {
            log::error!("what is known about updates could not be saved: {why}");
        }
    }

    pub fn came_up(&mut self) {
        if let Some(entry) = self.coming.take() {
            self.history.insert(0, entry);
            self.history.truncate(MOST);
        }
    }

    pub fn was_not_placed(&mut self) {
        self.coming = None;
        self.not_placed = true;
    }

    pub fn did_not_come_up(&mut self) {
        if let Some(entry) = self.coming.take() {
            self.bad.push(entry.commit.clone());
            self.went_back = Some(entry.commit);
        }
    }
}
