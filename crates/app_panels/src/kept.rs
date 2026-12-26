//! What the window remembers from one time to the next. A new panel gets a field here and a line in `view_file.rs`.

use crate::docking::Layouts;
use crate::properties::PartList;
use crate::shell::Shell;
use app_commands::assets::AssetsView;
use app_commands::browse::BrowseKept;
use app_commands::value_search::SavedSearch;
use app_commands::{ExportChoice, Habits, MediaView, Mode, Preferences, Shelf, SideTab, TraceSettings, ViewSettings};
use app_project::CompId;
use app_ui_kit::{Desk, tokens};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kept {
    /// Edit or Composite.
    pub mode: Mode,
    pub layouts: Layouts,
    pub open_comps: Vec<CompId>,
    /// The one he was in.
    pub comp: Option<CompId>,
    pub preferences: Preferences,
    /// What the Media panel shows, and how.
    pub media: MediaView,
    /// The same for Assets, and how he takes what is there.
    pub assets: AssetsView,
    /// Where the settings window stood.
    pub settings_at: Option<[f32; 2]>,
    /// The colours he keeps.
    pub shelf: Shelf,
    /// What he used last and pinned, for the search.
    pub habits: Habits,
    pub export: ExportChoice,
    pub export_at: Option<[f32; 2]>,
    pub scenes_at: Option<[f32; 2]>,
    /// The window for files.
    pub browse: BrowseKept,
    /// The list in Properties.
    pub part_list: PartList,
    /// Rulers, guides and what else the viewer shows.
    pub view: ViewSettings,
    pub timeline: KeptTimeline,
}

/// How he has the timeline, in every project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimeline {
    pub searches: Vec<SavedSearch>,
    pub names_width: f32,
    pub groups_width: f32,
    pub show_groups: bool,
    /// How high the rows with values are.
    pub values_height: Option<f32>,
    /// Which page of it he saw last.
    pub side: SideTab,
    /// Solo leaves the viewer alone.
    pub solo_only_timeline: bool,
}

impl Default for KeptTimeline {
    fn default() -> Self {
        Self {
            searches: Vec::new(),
            names_width: tokens::NAMES_WIDTH,
            groups_width: tokens::SIDE_WIDTH,
            show_groups: false,
            values_height: None,
            side: SideTab::default(),
            solo_only_timeline: false,
        }
    }
}

impl KeptTimeline {
    fn sound(self) -> Self {
        let wide = |width: f32, least: f32, new: f32| if width.is_finite() { width.max(least) } else { new };
        Self {
            names_width: wide(self.names_width, tokens::NAMES_LEAST, tokens::NAMES_WIDTH),
            values_height: self
                .values_height
                .filter(|h| h.is_finite())
                .map(|h| h.clamp(tokens::SUB_ROW, tokens::VALUES_ROW_MOST)),
            groups_width: wide(self.groups_width, tokens::SIDE_LEAST, tokens::SIDE_WIDTH),
            ..self
        }
    }
}

impl Kept {
    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(self) -> Self {
        let place = |at: Option<[f32; 2]>| at.filter(|at| at.iter().all(|n| n.is_finite()));
        let (settings_at, export_at) = (place(self.settings_at), place(self.export_at));
        let scenes_at = place(self.scenes_at);
        let camera_picture = self.view.camera_picture.sound();
        let guide_opacity = self.view.guide_opacity.clamp(0.0, 1.0);
        let trace = TraceSettings { reference: self.view.trace.reference.sound(), ..self.view.trace };
        let view = ViewSettings { guide_opacity, camera_picture, trace, ..self.view };
        let part_list = self.part_list.sound();
        Self {
            layouts: self.layouts.sound(),
            view,
            part_list,
            settings_at,
            export_at,
            scenes_at,
            browse: self.browse.sound(),
            shelf: self.shelf.sound(),
            timeline: self.timeline.sound(),
            ..self
        }
    }
}

impl Shell {
    pub fn kept(&self, desk: &Desk) -> Kept {
        Kept {
            mode: desk.app.mode(),
            layouts: self.docking.layouts.without_steps(),
            open_comps: desk.app.open_comps(),
            comp: desk.app.session.comp,
            preferences: desk.app.preferences.clone(),
            media: desk.app.session.media.view.clone(),
            assets: desk.app.session.assets.view.clone(),
            settings_at: self.settings.dialog.at.map(Into::into),
            shelf: desk.app.shelf.clone(),
            habits: desk.app.habits.clone(),
            export: desk.app.export.choice.clone(),
            export_at: self.export.0.dialog.at.map(Into::into),
            scenes_at: self.scenes.0.dialog.at.map(Into::into),
            browse: desk.app.browse.kept.in_window(self.files.dialog.at.map(Into::into)),
            part_list: self.properties.list,
            view: ViewSettings { clean: false, picked_guide: None, ..desk.app.session.view.clone() },
            timeline: KeptTimeline {
                searches: desk.app.searches.clone(),
                names_width: self.timeline.names_width,
                groups_width: self.timeline.side.width,
                show_groups: desk.app.session.timeline.show_groups,
                values_height: desk.app.session.timeline.values_height,
                side: desk.app.session.timeline.side,
                solo_only_timeline: desk.app.session.timeline.solo.only_timeline,
            },
        }
    }

    pub fn take_up(&mut self, desk: &mut Desk, kept: Kept) {
        desk.app.set_mode(kept.mode);
        self.docking.layouts = kept.layouts;
        self.settings.dialog.at = kept.settings_at.map(Into::into);
        self.export.0.dialog.at = kept.export_at.map(Into::into);
        self.scenes.0.dialog.at = kept.scenes_at.map(Into::into);
        self.files.dialog.at = kept.browse.window_at.map(Into::into);
        desk.app.browse.kept = kept.browse;
        self.properties.list = kept.part_list;
        desk.app.preferences = kept.preferences;
        desk.app.shelf = kept.shelf;
        desk.app.habits = kept.habits;
        desk.app.export.choice = kept.export;
        desk.app.session.view = kept.view;
        desk.app.session.media.view = kept.media;
        desk.app.session.assets.view = kept.assets;
        desk.app.searches = kept.timeline.searches;
        self.timeline.names_width = kept.timeline.names_width;
        self.timeline.side.width = kept.timeline.groups_width;
        desk.app.session.timeline.show_groups = kept.timeline.show_groups;
        desk.app.session.timeline.values_height = kept.timeline.values_height;
        desk.app.session.timeline.side = kept.timeline.side;
        desk.app.session.timeline.solo.only_timeline = kept.timeline.solo_only_timeline;
        desk.app.set_open_comps(kept.open_comps);
        let project = desk.app.store.project();
        let there = kept.comp.filter(|c| project.comp(*c).is_some());
        let first = there.or(desk.app.open_comps().first().copied()).or(project.comps().next().map(|c| c.id));
        if let Some(comp) = first {
            desk.app.open_comp(comp);
        }
    }
}
