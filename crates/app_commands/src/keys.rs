//! Which key runs which command, per panel. Only keys in `approved-keys.tsv`, a list only Magnus adds to.
//! One key per action. A plain key means the same verb in every panel; the panel under the pointer decides.

use crate::time_cmds::can_replay;
use crate::timeline::Over;
use crate::{App, Mode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Viewer,
    Timeline,
    Properties,
    Nodes,
    Media,
    /// The same canvas as Nodes: comps go in, files come out.
    Render,
    /// How the picked keyframes go from one to the next.
    Easing,
    /// What he keeps for all his projects.
    Assets,
}

impl Panel {
    pub const ALL: [Self; 8] = [
        Self::Viewer,
        Self::Timeline,
        Self::Properties,
        Self::Nodes,
        Self::Media,
        Self::Render,
        Self::Easing,
        Self::Assets,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Timeline => "timeline",
            Self::Properties => "properties",
            Self::Nodes => "nodes",
            Self::Media => "media",
            Self::Render => "render",
            Self::Easing => "easing",
            Self::Assets => "assets",
        }
    }

    /// The reason that what is only seen there is grey.
    pub(crate) fn not_open(self) -> &'static str {
        match self {
            Self::Viewer => "no_viewer",
            Self::Timeline => "no_timeline",
            Self::Properties => "no_properties",
            Self::Nodes => "no_nodes",
            Self::Media => "no_media_panel",
            Self::Render => "no_render",
            Self::Easing => "no_easing",
            Self::Assets => "no_assets_panel",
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

const fn media(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: &[Panel::Media], command }
}

/// Pressed twice within this many seconds: `F F`. The first press has done its own work by then.
pub const TWICE: f64 = 0.35;

/// All but Media, where a letter is typed into its search.
const TOOL_PANELS: &[Panel] = &[Panel::Viewer, Panel::Timeline, Panel::Properties, Panel::Nodes, Panel::Render];

/// Two panels, one canvas: what a key does with a node it does in both.
const NODE_PANELS: &[Panel] = &[Panel::Nodes, Panel::Render];

const fn nodes(key: &'static str, command: &'static str) -> KeyBinding {
    KeyBinding { key, panels: NODE_PANELS, command }
}

/// F2 there is about layers; media have a name of their own to change.
const NAMED: &[Panel] = &[Panel::Viewer, Panel::Timeline, Panel::Properties];
/// In Nodes and Render Tab goes into a group first.
const MAXIMIZED: &[Panel] = &[Panel::Viewer, Panel::Timeline, Panel::Properties, Panel::Media];
const LAYER_PANELS: &[Panel] = &[Panel::Viewer, Panel::Timeline];

pub const BINDINGS: &[KeyBinding] = &[
    all("Ctrl+Z", "edit.undo"),
    all("Ctrl+Shift+Z", "edit.redo"),
    all("Ctrl+Space", "app.search"),
    all("Ctrl+O", "file.open_project"),
    all("Ctrl+Shift+S", "file.save_project_as"),
    all("Ctrl+I", "file.import"),
    all("Space", "time.play"),
    all("Space Space", "time.replay"),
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
    KeyBinding { key: "Num /", panels: LAYER_PANELS, command: "layer.solo" },
    KeyBinding { key: "Shift+M", panels: LAYER_PANELS, command: "km.marker" },
    KeyBinding { key: "M", panels: LAYER_PANELS, command: "km.mute" },
    KeyBinding { key: "X", panels: LAYER_PANELS, command: "layer.delete" },
    // The only action with two keys (Magnus 2026-12-21).
    KeyBinding { key: "Delete", panels: LAYER_PANELS, command: "layer.delete" },
    KeyBinding { key: "Shift+X", panels: LAYER_PANELS, command: "layer.ripple_delete" },
    KeyBinding { key: "V", panels: TOOL_PANELS, command: "tool.select" },
    viewer("A", "tool.direct"),
    viewer("P", "tool.pen"),
    viewer("B", "paint.brush"),
    viewer("E", "paint.eraser"),
    KeyBinding { key: "T", panels: LAYER_PANELS, command: "text.tool" },
    KeyBinding { key: "X", panels: &[Panel::Properties], command: "part.delete" },
    KeyBinding { key: "Delete", panels: &[Panel::Properties], command: "part.delete" },
    KeyBinding { key: "N", panels: &[Panel::Properties], command: "properties.toggle_list" },
    KeyBinding { key: "M", panels: &[Panel::Properties], command: "part.mute" },
    KeyBinding { key: "Num /", panels: &[Panel::Properties], command: "part.solo" },
    KeyBinding { key: "F", panels: &[Panel::Properties], command: "properties.frame_selected" },
    KeyBinding { key: "F F", panels: &[Panel::Properties], command: "properties.frame_all" },
    KeyBinding { key: "Ctrl+G", panels: LAYER_PANELS, command: "layer.precompose" },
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
    viewer("Num 5", "view.free_3d"),
    viewer("Num 0", "view.camera"),
    viewer("Ctrl+Alt+Num 0", "view.camera_here"),
    viewer("Num 1", "view.actual_pixels"),
    viewer("Num 3", "view.right"),
    viewer("Num 7", "view.top"),
    viewer("Num 9", "view.opposite"),
    viewer("Num 2", "view.zoom_200"),
    viewer("Num 4", "view.zoom_400"),
    viewer("Num 8", "view.zoom_800"),
    viewer("Ctrl+Num 2", "view.zoom_50"),
    viewer("Ctrl+Num 4", "view.zoom_25"),
    viewer("Ctrl+Num 8", "view.zoom_12"),
    KeyBinding { key: "Q", panels: LAYER_PANELS, command: "tool.menu" },
    timeline("Ctrl+A", "layer.select_all"),
    timeline("A", "tool.track"),
    timeline("B", "tool.ripple"),
    timeline("Shift+B", "tool.roll"),
    timeline("C", "tool.razor"),
    timeline("Y", "tool.slip"),
    timeline("Shift+Y", "tool.slide"),
    timeline("Ctrl+K", "layer.split"),
    timeline("Ctrl+Shift+K", "layer.split_all"),
    timeline("W", "layer.ripple_start"),
    timeline("E", "layer.ripple_end"),
    timeline("Shift+W", "layer.trim_start"),
    timeline("Shift+E", "layer.trim_end"),
    timeline("Ctrl+C", "layer.copy"),
    timeline("Ctrl+X", "layer.cut"),
    timeline("Ctrl+V", "layer.paste"),
    timeline("Shift+D", "km.duplicate_move"),
    timeline("D", "layer.select_at_playhead"),
    timeline("G", "timeline.move"),
    timeline("S", "key.scale_selected"),
    timeline("F", "timeline.frame_selected"),
    timeline("F F", "timeline.frame_all"),
    KeyBinding { key: "F2", panels: NAMED, command: "layer.rename" },
    timeline("N", "timeline.groups"),
    timeline("U", "km.show_keyed"),
    // S alone is among INSTEAD: picked keyframes come first.
    timeline("P", "timeline.show_position"),
    timeline("Shift+P", "timeline.add_position"),
    timeline("Shift+S", "timeline.add_scale"),
    timeline("R", "timeline.show_rotation"),
    timeline("Shift+R", "timeline.add_rotation"),
    timeline("O", "timeline.show_opacity"),
    timeline("Shift+O", "timeline.add_opacity"),
    timeline("Shift+A", "timeline.search_values"),
    timeline("Alt+↑", "layer.track_up"),
    timeline("Alt+↓", "layer.track_down"),
    timeline("↑", "time.prev_edge"),
    timeline("↓", "time.next_edge"),
    timeline("Ctrl+Home", "time.set_start"),
    timeline("Ctrl+End", "time.set_end"),
    timeline("Alt+←", "layer.nudge_left"),
    timeline("Alt+→", "layer.nudge_right"),
    timeline("Alt+Shift+←", "layer.nudge_left_10"),
    timeline("Alt+Shift+→", "layer.nudge_right_10"),
    timeline("←", "time.prev_frame"),
    timeline("→", "time.next_frame"),
    // Beside the arrows (Magnus 2026-12-26), so that he can go on in time while those move a point.
    KeyBinding { key: "PageUp", panels: LAYER_PANELS, command: "time.prev_frame" },
    KeyBinding { key: "PageDown", panels: LAYER_PANELS, command: "time.next_frame" },
    viewer("←", "nudge.left"),
    viewer("Shift+←", "nudge.left_10"),
    viewer("Ctrl+←", "nudge.left_fine"),
    viewer("→", "nudge.right"),
    viewer("Shift+→", "nudge.right_10"),
    viewer("Ctrl+→", "nudge.right_fine"),
    viewer("↑", "nudge.up"),
    viewer("Shift+↑", "nudge.up_10"),
    viewer("Ctrl+↑", "nudge.up_fine"),
    viewer("↓", "nudge.down"),
    viewer("Shift+↓", "nudge.down_10"),
    viewer("Ctrl+↓", "nudge.down_fine"),
    timeline("Shift+←", "time.back_10"),
    timeline("Shift+→", "time.forward_10"),
    timeline("Home", "time.start"),
    timeline("End", "time.end"),
    media("Ctrl+A", "media.select_all"),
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

/// A key that is no command: the field, the name or the movement it is about reads it itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherKey {
    pub key: &'static str,
    pub panels: &'static [Panel],
    /// What it does, in `app_labels`.
    pub words: &'static str,
}

pub const OTHER_KEYS: &[OtherKey] = &[
    OtherKey { key: "Ctrl+Space Space", panels: &[Panel::Media], words: "key_does.search_media" },
    OtherKey { key: "Ctrl+Space Space", panels: &[Panel::Properties], words: "key_does.search_values" },
    OtherKey {
        key: "Ctrl+Space Space",
        panels: &[Panel::Viewer, Panel::Timeline, Panel::Nodes, Panel::Render],
        words: "key_does.search_all",
    },
    OtherKey { key: "Shift+Enter", panels: &[Panel::Timeline], words: "key_does.keep_open" },
    OtherKey { key: "Backspace", panels: &[Panel::Viewer, Panel::Media], words: "key_does.reset_name" },
    OtherKey {
        key: "Backspace",
        panels: &[Panel::Timeline, Panel::Properties, Panel::Nodes, Panel::Render],
        words: "key_does.reset",
    },
    OtherKey { key: "I", panels: &[Panel::Timeline, Panel::Properties], words: "key_does.key_here" },
    OtherKey { key: "Z", panels: &[Panel::Viewer], words: "key_does.along_z" },
    OtherKey { key: "S", panels: &[Panel::Timeline], words: "key_does.show_scale" },
    OtherKey { key: "Num 1", panels: &[Panel::Viewer], words: "key_does.front" },
];

/// What a key does in the window for files. Letters are not among them: they are what he searches for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKey {
    Back,
    Forward,
    Up,
    /// He writes where to go.
    Path,
    Search,
    PickAll,
    Rename,
    NewFolder,
    Delete,
    /// The file as large as the window.
    Look,
    /// To another file: so many to the side and so many down.
    Walk(i8, i8),
    Open,
    Close,
}

/// Under `files` in the approved list. The words say what it does, in `app_labels`.
pub const FILE_KEYS: &[(&str, FileKey, &str)] = &[
    ("Alt+\u{2190}", FileKey::Back, "browse.back"),
    ("Alt+\u{2192}", FileKey::Forward, "browse.forward"),
    ("Backspace", FileKey::Up, "browse.up"),
    ("Ctrl+L", FileKey::Path, "browse.path"),
    ("Ctrl+F", FileKey::Search, "browse.search"),
    ("Ctrl+A", FileKey::PickAll, "browse.pick_all"),
    ("F2", FileKey::Rename, "menu.rename"),
    ("Ctrl+Shift+N", FileKey::NewFolder, "browse.new_folder"),
    ("Delete", FileKey::Delete, "browse.delete"),
    ("Space", FileKey::Look, "browse.look"),
    ("\u{2191}", FileKey::Walk(0, -1), "browse.walk"),
    ("\u{2193}", FileKey::Walk(0, 1), "browse.walk"),
    ("\u{2190}", FileKey::Walk(-1, 0), "browse.walk"),
    ("\u{2192}", FileKey::Walk(1, 0), "browse.walk"),
    ("Enter", FileKey::Open, "browse.open"),
    ("Esc", FileKey::Close, "browse.cancel"),
];

/// The key to show beside what it does in the window for files.
pub fn key_in_files(does: FileKey) -> Option<&'static str> {
    FILE_KEYS.iter().find(|(_, key, _)| *key == does).map(|(key, ..)| *key)
}

/// Every key there is in a panel with what it does, as the name of a command or as words of its own.
pub fn keys_in(panel: Panel) -> impl Iterator<Item = (&'static str, Result<&'static str, &'static str>)> {
    let bound = BINDINGS.iter().filter(move |b| b.panels.is_empty() || b.panels.contains(&panel));
    let other = OTHER_KEYS.iter().filter(move |k| k.panels.contains(&panel));
    bound.map(|b| (b.key, Ok(b.command))).chain(other.map(|k| (k.key, Err(k.words))))
}

/// In a panel the same key works on what he has picked, points at or looks at. A key that stands for `command` there runs
/// `instead` when that is what he has. The first that fits wins.
struct Instead {
    panel: Panel,
    command: &'static str,
    instead: &'static str,
    when: fn(&App) -> bool,
}

const INSTEAD: &[Instead] = &[
    Instead { panel: Panel::Viewer, command: "view.actual_pixels", instead: "view.front", when: App::has_space },
    Instead {
        panel: Panel::Timeline,
        command: "key.scale_selected",
        instead: "timeline.show_scale",
        when: |a| a.mode() == Mode::Composite && a.picked_keys().is_empty(),
    },
    Instead { panel: Panel::Timeline, command: "layer.delete", instead: "layer.group_delete", when: over_groups },
    Instead {
        panel: Panel::Viewer,
        command: "layer.delete",
        instead: "survey.delete_points",
        when: |app| !app.surveys_picked().is_empty() && !app.room_points_with_own().is_empty(),
    },
    Instead {
        panel: Panel::Timeline,
        command: "layer.delete",
        instead: "marker.delete",
        when: |a| !a.picked_markers().is_empty(),
    },
    Instead {
        panel: Panel::Timeline,
        command: "layer.delete",
        instead: "key.delete_selected",
        when: |a| !a.picked_keys().is_empty(),
    },
    Instead {
        panel: Panel::Timeline,
        command: "layer.delete",
        instead: "speed.delete",
        when: |a| !a.picked_times().is_empty(),
    },
    Instead {
        panel: Panel::Timeline,
        command: "layer.delete",
        instead: "layer.close_gap",
        when: |a| !a.picked_gaps().is_empty(),
    },
    Instead {
        panel: Panel::Timeline,
        command: "layer.copy",
        instead: "key.copy",
        when: |a| !a.picked_keys().is_empty(),
    },
    Instead { panel: Panel::Timeline, command: "layer.paste", instead: "key.paste", when: App::has_copied_keys },
    Instead { panel: Panel::Timeline, command: "layer.rename", instead: "layer.group_rename", when: over_groups },
    Instead {
        panel: Panel::Timeline,
        command: "layer.rename",
        instead: "marker.rename",
        when: |a| !a.picked_markers().is_empty(),
    },
];

fn over_groups(app: &App) -> bool {
    app.session.timeline.aim.is_some_and(|a| a.over == Over::Groups)
}

/// What the approved list has for a key in a panel, whatever is picked now.
pub fn listed_for(key: &str, panel: Panel) -> Option<&'static str> {
    let here = |b: &&KeyBinding| b.key == key && (b.panels.is_empty() || b.panels.contains(&panel));
    BINDINGS.iter().find(here).map(|b| b.command)
}

/// The command for a key in a panel now.
pub fn command_for(key: &str, panel: Panel, app: &App) -> Option<&'static str> {
    let command = listed_for(key, panel)?;
    // When it stood still the first press began it, so the second one is a press of its own and stops it.
    if command == "time.replay" && (app.session.playing || can_replay(app).is_err()) {
        return None;
    }
    let other = INSTEAD.iter().find(|i| panel == i.panel && i.command == command && (i.when)(app));
    Some(other.map_or(command, |i| i.instead))
}

/// The key to show beside a command.
pub fn key_of(command: &str) -> Option<&'static str> {
    let base = INSTEAD.iter().find(|i| i.instead == command).map_or(command, |i| i.command);
    BINDINGS.iter().find(|b| b.command == base).map(|b| b.key)
}

#[cfg(test)]
mod tests {
    use super::{BINDINGS, INSTEAD, Panel, command_for, key_of};
    use crate::timeline::{Aim, Over};
    use crate::{App, Mode, Registry};
    use app_time::Frame;

    #[test]
    fn delete_takes_what_he_has_picked_or_points_at() {
        let (mut app, registry) = (App::default(), Registry::default());
        registry.run("layer.new_solid", &mut app).unwrap();
        let now = |app: &App| command_for("X", Panel::Timeline, app);
        assert_eq!(now(&app), Some("layer.delete"));
        registry.run("key.position", &mut app).unwrap();
        let at = &app.target_values("position")[0];
        app.session.keys = app.store.project().prop(at).unwrap().keys.iter().map(|k| k.id).collect();
        assert_eq!(now(&app), Some("key.delete_selected"));
        registry.run("km.marker", &mut app).unwrap();
        assert_eq!(now(&app), Some("marker.delete"));
        assert_eq!(command_for("X", Panel::Viewer, &app), Some("layer.delete"), "only over the timeline");
        app.session.timeline.aim = Some(Aim { over: Over::Groups, track: None, frame: Frame(0) });
        assert_eq!(now(&app), Some("layer.group_delete"));
        for i in INSTEAD {
            assert!(registry.get(i.instead).is_some() && key_of(i.instead) == key_of(i.command));
        }
    }

    #[test]
    fn s_scales_picked_keyframes_and_else_shows_scale_in_composite() {
        let (mut app, registry) = (App::default(), Registry::default());
        registry.run("layer.new_solid", &mut app).unwrap();
        registry.run("key.position", &mut app).unwrap();
        let now = |app: &App| command_for("S", Panel::Timeline, app);
        app.set_mode(Mode::Composite);
        assert_eq!(now(&app), Some("timeline.show_scale"));
        let at = &app.target_values("position")[0];
        app.session.keys = app.store.project().prop(at).unwrap().keys.iter().map(|k| k.id).collect();
        assert_eq!(now(&app), Some("key.scale_selected"));
        assert_eq!(command_for("Shift+S", Panel::Timeline, &app), Some("timeline.add_scale"));
        app.session.keys.clear();
        app.set_mode(Mode::Edit);
        assert_eq!(now(&app), Some("key.scale_selected"));
        assert_eq!(command_for("S", Panel::Viewer, &app), Some("layer.scale"));
    }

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
        // Render is the canvas of Nodes with the same commands, so what he approved for Nodes counts there. A key that is
        // only for Render needs a line of its own.
        let code = |p: &Panel| if *p == Panel::Render { Panel::Nodes.code() } else { p.code() };
        for b in BINDINGS {
            assert!(b.panels != [Panel::Render], "{} is only for Render: ask Magnus first", b.key);
            let everywhere = approved.contains(&("*", b.key));
            let here = !b.panels.is_empty()
                && b.panels.iter().all(|p| approved.contains(&(code(p), b.key)) || with_ctrl(p, b.key));
            assert!(everywhere || here, "{} for {} is not in approved-keys.tsv: ask Magnus first", b.key, b.command);
        }
        for (key, ..) in super::FILE_KEYS {
            assert!(approved.contains(&("files", key)), "{key} is not approved for the window for files");
        }
    }

    #[test]
    fn every_key_magnus_approved_does_something() {
        let lines = include_str!("../approved-keys.tsv").lines().filter(|l| !l.starts_with('#'));
        let missing: Vec<_> = lines
            .filter(|line| {
                let mut parts = line.split('\t');
                let (panel, key) = (parts.next().unwrap(), parts.next().unwrap());
                if panel == "files" {
                    return super::FILE_KEYS.iter().all(|(k, ..)| *k != key);
                }
                let there = |p: &Panel| panel == "*" || p.code() == panel;
                !Panel::ALL.iter().filter(|p| there(p)).any(|p| super::keys_in(*p).any(|(k, _)| k == key))
            })
            .collect();
        assert!(missing.is_empty(), "nothing happens on these: {missing:#?}");
        let words = super::OTHER_KEYS.iter().map(|k| k.words).chain(super::FILE_KEYS.iter().map(|(.., w)| *w));
        for words in words {
            assert!(app_labels::get(words).is_some(), "{words} has no words");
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
            // He has asked for two keys on these.
            let has_two = b.command.ends_with(".delete") || matches!(b.command, "time.prev_frame" | "time.next_frame");
            assert!(keys == 1 || has_two, "{} has {keys} keys", b.command);
        }
    }
}
