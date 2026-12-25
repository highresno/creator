//! Where the panels are. The window has the layouts; here are the names of what can be done with them.

use crate::keys::Panel;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};

/// What the window says about its layout, so that commands know when they are grey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutFacts {
    pub can_undo: bool,
    pub can_redo: bool,
    /// Not as he saved it.
    pub changed: bool,
    pub others: bool,
    pub areas: usize,
    /// The panels he does not see now, as in [`Panel::ALL`].
    pub away: [bool; Panel::ALL.len()],
}

impl LayoutFacts {
    /// It is in front now, so there is nothing to open.
    pub fn is_seen(&self, panel: Panel) -> bool {
        self.areas > 0 && !self.is_away(panel)
    }

    pub fn is_away(&self, panel: Panel) -> bool {
        Panel::ALL.iter().zip(self.away).any(|(p, away)| *p == panel && away)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutRequest {
    Undo,
    Redo,
    Save,
    Revert,
    SaveAsNew,
    Delete,
    /// The panel under the pointer over all others, or back.
    Maximize,
    /// This panel is in front, in the area that has it, or in one more.
    Show(Panel),
}

pub fn commands() -> Vec<Command> {
    vec![
        ask("area.maximize", |a| when(a.layout.areas > 1, "only_panel"), LayoutRequest::Maximize),
        ask("layout.undo", |a| when(a.layout.can_undo, "nothing_to_undo"), LayoutRequest::Undo),
        ask("layout.redo", |a| when(a.layout.can_redo, "nothing_to_redo"), LayoutRequest::Redo),
        ask("layout.save", |a| when(a.layout.changed, "not_changed"), LayoutRequest::Save),
        ask("layout.revert", |a| when(a.layout.changed, "not_changed"), LayoutRequest::Revert),
        ask("layout.save_as_new", |_| Ok(()), LayoutRequest::SaveAsNew),
        ask("layout.delete", |a| when(a.layout.others, "only_layout"), LayoutRequest::Delete),
    ]
}

fn ask(id: &str, need: fn(&App) -> Result<(), Reason>, request: LayoutRequest) -> Command {
    Command::new(id, Need::Check(need), ActsOn::NotLayers, move |app| {
        app.requests.push(ViewRequest::Layout(request));
        Ok(())
    })
}
