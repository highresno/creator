//! What he uses in each panel: the last commands he found in the search, and those he pinned there. His own, not a part
//! of any project.

use crate::keys::Panel;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const RECENT: usize = 3;
const PINNED: usize = 5;

/// By the code of the panel, `none` outside all of them. Commands by id; one that is gone is passed over by the search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habits {
    recent: BTreeMap<String, Vec<String>>,
    pinned: BTreeMap<String, Vec<String>>,
}

impl Default for Habits {
    fn default() -> Self {
        let first: [(Panel, &[&str]); 8] = [
            (Panel::Viewer, &["view.frame_selected", "km.mute", "layer.solo", "view.rulers", "view.clean"]),
            (Panel::Timeline, &["layer.solo", "km.mute", "km.marker", "km.solo_end", "app.keys"]),
            (Panel::Properties, &["part.mute", "part.solo", "km.solo_end", "layer.remove_all_effects", "app.keys"]),
            (Panel::Nodes, &["nodes.add_blend", "nodes.add_gaussian_blur", "nodes.mute", "nodes.solo", "km.solo_end"]),
            (Panel::Media, &["media.new_bin", "file.import", "media.list", "media.new_comp", "app.keys"]),
            (Panel::Render, &["render.start_all", "render.add_comp", "nodes.add_resize", "nodes.mute"]),
            (Panel::Assets, &["asset.insert", "asset.new_folder", "asset.edit"]),
            (Panel::Easing, &["ease.copy", "ease.paste", "ease.reverse", "ease.pick", "key.hold"]),
        ];
        let pinned = first.map(|(panel, ids)| (panel.code().to_owned(), ids.iter().map(|i| (*i).to_owned()).collect()));
        Self { recent: BTreeMap::new(), pinned: pinned.into() }
    }
}

impl Habits {
    /// Newest first.
    pub fn recent(&self, panel: Option<Panel>) -> &[String] {
        self.recent.get(code(panel)).map_or(&[], Vec::as_slice)
    }

    pub fn pinned(&self, panel: Option<Panel>) -> &[String] {
        self.pinned.get(code(panel)).map_or(&[], Vec::as_slice)
    }

    pub fn used(&mut self, panel: Option<Panel>, command: &str) {
        let list = self.recent.entry(code(panel).to_owned()).or_default();
        list.retain(|c| c != command);
        list.insert(0, command.to_owned());
        list.truncate(RECENT);
    }

    /// The oldest makes room when there are too many.
    pub fn pin_or_unpin(&mut self, panel: Option<Panel>, command: &str) {
        let list = self.pinned.entry(code(panel).to_owned()).or_default();
        if let Some(i) = list.iter().position(|c| c == command) {
            list.remove(i);
        } else {
            list.insert(0, command.to_owned());
            list.truncate(PINNED);
        }
    }
}

fn code(panel: Option<Panel>) -> &'static str {
    panel.map_or("none", Panel::code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_three_are_kept_for_each_panel_and_a_sixth_pin_pushes_out_the_oldest() {
        let mut habits = Habits::default();
        for id in ["a", "b", "a", "c", "d"] {
            habits.used(None, id);
        }
        assert_eq!(habits.recent(None), ["d", "c", "a"]);
        assert!(habits.recent(Some(Panel::Media)).is_empty());
        let viewer = Some(Panel::Viewer);
        habits.pin_or_unpin(viewer, "a");
        assert_eq!(habits.pinned(viewer), ["a", "view.frame_selected", "km.mute", "layer.solo", "view.rulers"]);
        habits.pin_or_unpin(viewer, "a");
        assert_eq!(habits.pinned(viewer).len(), 4);
    }
}
