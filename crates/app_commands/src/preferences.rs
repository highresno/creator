//! What he has chosen in the settings window, and the commands that open it. Kept by the window, never in a project.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// A new layer gets the main colour of its picture, or the one of its kind.
    pub auto_layer_colors: bool,
    /// The rows in the media panel are tinted by kind.
    pub media_row_colors: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { auto_layer_colors: true, media_row_colors: true }
    }
}

/// The pages of the settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsPage {
    #[default]
    Files,
    Keys,
}

impl SettingsPage {
    pub const ALL: [Self; 2] = [Self::Files, Self::Keys];

    pub fn code(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Keys => "keys",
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
