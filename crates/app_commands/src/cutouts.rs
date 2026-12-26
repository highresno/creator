//! What is cut out of films with a brush: the way to the helper that finds and follows it, and how far it is.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Notice, Reason};
use app_cutout::{CutoutLink, CutoutState};
use app_project::content::HintWay;
use app_project::{CompId, EditError, ItemId, Project};
use app_time::Frame;
use std::sync::Arc;

/// The default has no way, as on a computer where it could not be made: cutouts that are in a project stay there.
#[derive(Default)]
pub struct Cutouts {
    link: Option<Arc<CutoutLink>>,
    told: Option<Told>,
    /// How many times he has asked for another try. What comes of it is seen later.
    asked: u64,
}

/// What the link was told last.
struct Told {
    project: Arc<Project>,
    at: Option<(CompId, Frame)>,
    hold: bool,
    round: u64,
}

impl Cutouts {
    pub fn start(&mut self, link: Arc<CutoutLink>) {
        self.link = Some(link);
    }

    pub fn link(&self) -> Option<&Arc<CutoutLink>> {
        self.link.as_ref()
    }

    pub fn asked(&self) -> u64 {
        self.asked
    }

    /// `None` = nothing is painted on it yet, or it can not be made here.
    pub fn state(&self, part: ItemId) -> Option<CutoutState> {
        self.link.as_ref()?.state(part)
    }
}

pub fn commands() -> Vec<Command> {
    use HintWay::{Back, Forward};
    let on_all =
        |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
            Command::new(id, Need::Check(need), ActsOn::AllSelected, run)
        };
    vec![
        on_all("cutout.render_back", |app| app.can_run_cutouts(Back), |app| app.run_cutouts(Back)),
        on_all("cutout.render_forward", |app| app.can_run_cutouts(Forward), |app| app.run_cutouts(Forward)),
        on_all("cutout.lock", |app| app.can_lock_cutouts(true), |app| app.lock_cutouts(true)),
        on_all(UNLOCK, |app| app.can_lock_cutouts(false), |app| app.lock_cutouts(false)),
        Command::looks("cutout.previous_mark", Need::Check(|app| app.can_go_to_mark(Back)), |app| app.go_to_mark(Back)),
        Command::looks("cutout.next_mark", Need::Check(|app| app.can_go_to_mark(Forward)), |app| {
            app.go_to_mark(Forward);
        }),
        Command::new("cutout.retry", Need::Check(some_failed), ActsOn::NotLayers, |app| {
            app.cutouts.asked += 1;
            app.cutouts.link.iter().for_each(|link| link.retry());
            Ok(())
        }),
    ]
}

/// The command behind the button when he paints on a locked one.
pub(crate) const UNLOCK: &str = "cutout.unlock";

fn some_failed(app: &App) -> Result<(), Reason> {
    when(app.cutouts.link.as_ref().is_some_and(|link| link.has_failed()), "no_failed_cutout")
}

impl App {
    /// Once for each frame of the window. While he drags the project is not what it will be.
    pub(crate) fn look_after_cutouts(&mut self) {
        let Some(link) = &self.cutouts.link else { return };
        let news = [("shape.cutout", link.take_news()), ("effect.clean_matte", link.mattes().take_news())];
        for (whose, faults) in news {
            self.notices.extend(faults.iter().map(|fault| Notice::new(fault.code(), app_labels::text(whose))));
        }
        if self.store.is_dragging() {
            return;
        }
        let (project, round) = (self.store.project(), self.files.round());
        let at = self.session.comp.map(|comp| (comp, self.session.frame));
        // What plays needs the card more.
        let hold = self.session.playing;
        // Where he is only counts when he stands still.
        let is_known = |told: &Told| {
            Arc::ptr_eq(&told.project, project) && (told.hold, told.round) == (hold, round) && (hold || told.at == at)
        };
        if self.cutouts.told.as_ref().is_some_and(is_known) {
            return;
        }
        link.follow(project, at, hold, round);
        self.cutouts.told = Some(Told { project: project.clone(), at, hold, round });
    }
}
