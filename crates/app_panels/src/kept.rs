//! What the window remembers from one time to the next. A new panel gets a field here and a line in `view_file.rs`.

use crate::docking::Layouts;
use crate::shell::Shell;
use app_project::CompId;
use app_ui_kit::Desk;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kept {
    pub layouts: Layouts,
    pub open_comps: Vec<CompId>,
    /// The one he was in.
    pub comp: Option<CompId>,
}

impl Kept {
    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(self) -> Self {
        Self { layouts: self.layouts.sound(), ..self }
    }
}

impl Shell {
    pub fn kept(&self, desk: &Desk) -> Kept {
        Kept {
            layouts: self.docking.layouts.without_steps(),
            open_comps: desk.app.open_comps(),
            comp: desk.app.session.comp,
        }
    }

    pub fn take_up(&mut self, desk: &mut Desk, kept: Kept) {
        self.docking.layouts = kept.layouts;
        desk.app.set_open_comps(kept.open_comps);
        let project = desk.app.store.project();
        let there = kept.comp.filter(|c| project.comp(*c).is_some());
        let first = there.or(desk.app.open_comps().first().copied()).or(project.comps().next().map(|c| c.id));
        if let Some(comp) = first {
            desk.app.open_comp(comp);
        }
    }
}
