//! Which key runs which command, per panel. Only keys in `approved-keys.tsv`, a list only Magnus adds to.
//! One key per action. A plain key means the same verb in every panel; the panel under the pointer decides.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Viewer,
    Timeline,
    Properties,
    Nodes,
    Media,
}

impl Panel {
    pub const ALL: [Self; 5] = [Self::Viewer, Self::Timeline, Self::Properties, Self::Nodes, Self::Media];

    pub fn code(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Timeline => "timeline",
            Self::Properties => "properties",
            Self::Nodes => "nodes",
            Self::Media => "media",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBinding {
    /// As it is written in the approved list: `Ctrl+Shift+Z`, `←`.
    pub key: &'static str,
    /// Empty = in every panel.
    pub panels: &'static [Panel],
    pub command: &'static str,
}

const fn all(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: &[], command }
}

const fn timeline(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: &[Panel::Timeline], command }
}

const fn viewer(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: &[Panel::Viewer], command }
}

/// In Nodes Tab goes into a group first.
const MAXIMIZED: &[Panel] = &[Panel::Viewer, Panel::Timeline, Panel::Properties, Panel::Media];
const fn media(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: &[Panel::Media], command }
}

/// Pressed twice within this many seconds: `F F`.
pub const TWICE: f64 = 0.35;

/// All but Media, where a letter is typed into its search.
const TOOL_PANELS: &[Panel] = &[Panel::Viewer, Panel::Timeline, Panel::Properties, Panel::Nodes];

const fn nodes(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: &[Panel::Nodes], command }
}

const LAYER_PANELS: &[Panel] = &[Panel::Viewer, Panel::Timeline];

pub const BINDINGS: &[KeyBinding] = &[
    all("Ctrl+Z", "edit.undo"),
    all("Ctrl+Shift+Z", "edit.redo"),
    all("Ctrl+Space", "app.search"),
    all("Space", "time.play"),
    all("Alt+1", "comp.tab_1"),
    all("Alt+2", "comp.tab_2"),
    all("Alt+3", "comp.tab_3"),
    all("Alt+4", "comp.tab_4"),
    all("Alt+5", "comp.tab_5"),
    all("Alt+6", "comp.tab_6"),
    all("Alt+7", "comp.tab_7"),
    all("Alt+8", "comp.tab_8"),
    all("Alt+9", "comp.tab_9"),
    KeyBinding { key: "Tab", panels: MAXIMIZED, command: "area.maximize" },
    all("Esc", "edit.deselect"),
    KeyBinding { key: "M", panels: LAYER_PANELS, command: "km.mute" },
    KeyBinding { key: "X", panels: LAYER_PANELS, command: "layer.delete" },
    // The only action with two keys (Magnus 2026-12-21).
    KeyBinding { key: "Delete", panels: LAYER_PANELS, command: "layer.delete" },
    KeyBinding { key: "V", panels: TOOL_PANELS, command: "tool.select" },
    viewer("A", "tool.direct"),
    viewer("P", "tool.pen"),
    viewer("B", "paint.brush"),
    viewer("E", "paint.eraser"),
    KeyBinding { key: "T", panels: LAYER_PANELS, command: "text.tool" },
    KeyBinding { key: "X", panels: &[Panel::Properties], command: "part.delete" },
    KeyBinding { key: "Delete", panels: &[Panel::Properties], command: "part.delete" },
    KeyBinding { key: "N", panels: &[Panel::Properties], command: "properties.toggle_list" },
    viewer("G", "layer.move"),
    viewer("S", "layer.scale"),
    viewer("R", "layer.rotate"),
    viewer("Alt+G", "layer.reset_position"),
    viewer("Alt+S", "layer.reset_scale"),
    viewer("Alt+R", "layer.reset_rotation"),
    viewer("I", "key.menu"),
    viewer("N", "view.clean"),
    viewer("F", "view.frame_selected"),
    viewer("F F", "view.frame_comp"),
    viewer("Ctrl+R", "view.rulers"),
    viewer("Num 1", "view.actual_pixels"),
    viewer("Num 2", "view.zoom_200"),
    viewer("Num 4", "view.zoom_400"),
    viewer("Num 8", "view.zoom_800"),
    viewer("Ctrl+Num 2", "view.zoom_50"),
    viewer("Ctrl+Num 4", "view.zoom_25"),
    viewer("Ctrl+Num 8", "view.zoom_12"),
    KeyBinding { key: "Q", panels: LAYER_PANELS, command: "tool.menu" },
    timeline("Ctrl+A", "layer.select_all"),
    timeline("Alt+←", "layer.nudge_left"),
    timeline("Alt+→", "layer.nudge_right"),
    timeline("Alt+Shift+←", "layer.nudge_left_10"),
    timeline("Alt+Shift+→", "layer.nudge_right_10"),
    timeline("←", "time.prev_frame"),
    timeline("→", "time.next_frame"),
    timeline("Shift+←", "time.back_10"),
    timeline("Shift+→", "time.forward_10"),
    timeline("Home", "time.start"),
    timeline("End", "time.end"),
    media("X", "media.delete"),
    media("Delete", "media.delete"),
    media("N", "media.sides"),
    media("F2", "media.rename"),
    nodes("Shift+A", "nodes.palette"),
    nodes("Shift+S", "nodes.swap"),
    nodes("Ctrl+G", "nodes.group"),
    nodes("Ctrl+Alt+G", "nodes.ungroup"),
    nodes("Tab", "nodes.enter"),
    nodes("Ctrl+J", "nodes.add_frame"),
    nodes("Ctrl+H", "nodes.hide_unused"),
    nodes("H", "nodes.fold"),
    nodes("Ctrl+A", "nodes.select_all"),
    nodes("Ctrl+C", "nodes.copy"),
    nodes("Ctrl+X", "nodes.cut"),
    nodes("Ctrl+V", "nodes.paste"),
    nodes("Shift+D", "nodes.duplicate"),
    nodes("G", "nodes.move"),
    nodes("M", "nodes.mute"),
    nodes("Num /", "nodes.solo"),
    nodes("X", "nodes.delete"),
    nodes("Delete", "nodes.delete"),
    nodes("F", "nodes.frame_selected"),
    nodes("F F", "nodes.frame_all"),
    nodes("N", "nodes.toggle_side"),
];

/// The command for a key in a panel.
pub fn command_for(key: &str, panel: Panel) -> Option<&'static str> {
    BINDINGS.iter().find(|b| b.key == key && (b.panels.is_empty() || b.panels.contains(&panel))).map(|b| b.command)
}

/// The key to show beside a command.
pub fn key_of(command: &str) -> Option<&'static str> {
    BINDINGS.iter().find(|b| b.command == command).map(|b| b.key)
}

#[cfg(test)]
mod tests {
    use super::{BINDINGS, Panel};
    use crate::Registry;

    #[test]
    fn only_keys_magnus_approved() {
        let approved: Vec<(&str, &str)> = include_str!("../approved-keys.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split('\t').next().zip(l.split('\t').nth(1)))
            .collect();
        // "Zoom 200 / 400 / 800% (Ctrl = 1/n)" approves the same key with Ctrl too.
        let with_ctrl = |panel: &Panel, key: &str| {
            let plain = key.strip_prefix("Ctrl+").map(|k| format!("{}\t{k}\t", panel.code()));
            let lines = include_str!("../approved-keys.tsv").lines();
            plain.is_some_and(|p| lines.into_iter().any(|l| l.starts_with(&p) && l.contains("(Ctrl = ")))
        };
        for b in BINDINGS {
            let everywhere = approved.contains(&("*", b.key));
            let here = !b.panels.is_empty()
                && b.panels.iter().all(|p| approved.contains(&(p.code(), b.key)) || with_ctrl(p, b.key));
            assert!(everywhere || here, "{} for {} is not in approved-keys.tsv: ask Magnus first", b.key, b.command);
        }
    }

    #[test]
    fn a_key_does_one_thing_and_an_action_has_one_key() {
        let registry = Registry::default();
        for b in BINDINGS {
            assert!(registry.get(b.command).is_some(), "{} is not a command", b.command);
            for panel in Panel::ALL {
                let here = |o: &&super::KeyBinding| o.panels.is_empty() || o.panels.contains(&panel);
                let same_key = BINDINGS.iter().filter(here).filter(|o| o.key == b.key).count();
                assert!(same_key <= 1, "{} does two things in {}", b.key, panel.code());
            }
            let keys = BINDINGS.iter().filter(|o| o.command == b.command).count();
            assert!(keys == 1 || b.command.ends_with(".delete"), "{} has {keys} keys", b.command);
        }
    }
}
