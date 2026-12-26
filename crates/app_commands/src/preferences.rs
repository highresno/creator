//! What he has chosen in the settings window, and the commands that open it. Kept by the window, never in a project.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// How light the greys of the window are, from 0 to 10.
    pub brightness: u8,
    /// The clip of a file or a comp that has no label shows the main colour of its picture, or the one of its kind.
    pub auto_layer_colors: bool,
    /// The rows in the media panel are tinted by kind.
    pub media_row_colors: bool,
    /// A new layer starts at the playhead and lasts a few seconds, else it is as long as the comp.
    pub new_layers_at_playhead: bool,
    /// An AI he has connected can work in the app.
    pub ai_may_work: bool,
    /// Where his library is, when he has chosen a place for it.
    pub library: Option<PathBuf>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            brightness: 5,
            auto_layer_colors: true,
            media_row_colors: true,
            new_layers_at_playhead: false,
            ai_may_work: false,
            library: None,
        }
    }
}

/// The pages of the settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsPage {
    #[default]
    Appearance,
    Files,
    Keys,
    Ai,
}

impl SettingsPage {
    pub const ALL: [Self; 4] = [Self::Appearance, Self::Files, Self::Keys, Self::Ai];

    pub fn code(self) -> &'static str {
        match self {
            Self::Appearance => "appearance",
            Self::Files => "files",
            Self::Keys => "keys",
            Self::Ai => "ai",
        }
    }
}

pub fn commands() -> Vec<Command> {
    let updates = Command::new("app.updates", Need::Check(updates_itself), ActsOn::NotLayers, |app| {
        app.requests.push(ViewRequest::OpenUpdates);
        Ok(())
    });
    vec![open("app.settings", None), open("app.keys", Some(SettingsPage::Keys)), updates]
}

fn updates_itself(app: &App) -> Result<(), Reason> {
    when(app.updates.look().installed.is_some(), "not_a_build")
}

/// `None` = the page he was on.
fn open(id: &str, page: Option<SettingsPage>) -> Command {
    Command::new(id, Need::Always, ActsOn::NotLayers, move |app| {
        app.requests.push(ViewRequest::OpenSettings(page));
        Ok(())
    })
}
