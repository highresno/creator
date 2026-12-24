//! What the window remembers from one time to the next. A new panel gets a field here and a line in `view_file.rs`.

use crate::docking::Layouts;
use crate::properties::PartList;
use crate::shell::Shell;
use app_commands::{ExportChoice, Habits, MediaView, Preferences, Shelf, ViewSettings};
use app_project::CompId;
use app_ui_kit::Desk;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kept {
    pub layouts: Layouts,
    pub open_comps: Vec<CompId>,
    /// The one he was in.
    pub comp: Option<CompId>,
    pub preferences: Preferences,
    /// What the Media panel shows, and how.
    pub media: MediaView,
    /// Where the settings window stood.
    pub settings_at: Option<[f32; 2]>,
    /// The colours he keeps.
    pub shelf: Shelf,
    /// What he used last and pinned, for the search.
    pub habits: Habits,
    pub export: ExportChoice,
    pub export_at: Option<[f32; 2]>,
    /// The list in Properties.
    pub part_list: PartList,
    /// Rulers, guides and what else the viewer shows.
    pub view: ViewSettings,
}

impl Kept {
    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(self) -> Self {
        let place = |at: Option<[f32; 2]>| at.filter(|at| at.iter().all(|n| n.is_finite()));
        let (settings_at, export_at) = (place(self.settings_at), place(self.export_at));
        let view = ViewSettings { guide_opacity: self.view.guide_opacity.clamp(0.0, 1.0), ..self.view };
        let part_list = self.part_list.sound();
        Self {
            layouts: self.layouts.sound(),
            view,
            part_list,
            settings_at,
            export_at,
            shelf: self.shelf.sound(),
            ..self
        }
    }
}

impl Shell {
    pub fn kept(&self, desk: &Desk) -> Kept {
        Kept {
            layouts: self.docking.layouts.without_steps(),
            open_comps: desk.app.open_comps(),
            comp: desk.app.session.comp,
            preferences: desk.app.preferences.clone(),
            media: desk.app.session.media.view.clone(),
            settings_at: self.settings.dialog.at.map(Into::into),
            shelf: desk.app.shelf.clone(),
            habits: desk.app.habits.clone(),
            export: desk.app.export.choice.clone(),
            export_at: self.export.dialog.at.map(Into::into),
            part_list: self.properties.list,
            view: ViewSettings { clean: false, picked_guide: None, ..desk.app.session.view.clone() },
        }
    }

    pub fn take_up(&mut self, desk: &mut Desk, kept: Kept) {
        self.docking.layouts = kept.layouts;
        self.settings.dialog.at = kept.settings_at.map(Into::into);
        self.export.dialog.at = kept.export_at.map(Into::into);
        self.properties.list = kept.part_list;
        desk.app.preferences = kept.preferences;
        desk.app.shelf = kept.shelf;
        desk.app.habits = kept.habits;
        desk.app.export.choice = kept.export;
        desk.app.session.view = kept.view;
        desk.app.session.media.view = kept.media;
        desk.app.set_open_comps(kept.open_comps);
        let project = desk.app.store.project();
        let there = kept.comp.filter(|c| project.comp(*c).is_some());
        let first = there.or(desk.app.open_comps().first().copied()).or(project.comps().next().map(|c| c.id));
        if let Some(comp) = first {
            desk.app.open_comp(comp);
        }
    }
}
