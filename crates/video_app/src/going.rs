//! Before another project takes the place of one that has no file: he is asked whether to save it. One question for New,
//! Open, and projects let go over the window or opened from outside. Without a yes from him, or when the saving does not
//! work, he stays where he is.

use crate::Window;
use crate::moving::Move;
use app_commands::Unsaved;
use app_commands::browse::ChooseFor;
use std::path::PathBuf;

/// Where he is going once this project is safe.
pub(crate) struct Going {
    to: Move,
    /// Let go together with the project he goes to.
    media: Vec<PathBuf>,
    /// He is choosing a place for this one, or it is being written there.
    is_saving: bool,
}

impl Window {
    /// To another project, or first the question.
    pub(crate) fn leave_for(&mut self, to: Move) {
        self.wait_for_move();
        if self.is_unsaved() {
            // Whatever he was choosing was for something else.
            self.desk.app.browse.close();
            self.going = Some(Going { to, media: std::mem::take(&mut self.come_along), is_saving: false });
            self.desk.app.asks_to_save = true;
        } else {
            self.stay();
            self.move_project(to);
        }
    }

    /// There is something in the project, and he has not given it a place.
    fn is_unsaved(&self) -> bool {
        self.work.as_ref().is_some_and(|w| w.is_unsaved(&self.desk.app.store.without_held()))
    }

    pub fn answer_unsaved(&mut self, answer: Unsaved) {
        self.desk.app.asks_to_save = false;
        match (answer, &mut self.going) {
            (Unsaved::Save, Some(going)) => {
                going.is_saving = true;
                self.choose(ChooseFor::SaveProjectAs);
            }
            (Unsaved::LetGo, Some(_)) => self.go(),
            (Unsaved::Stay, _) | (_, None) => self.stay(),
        }
    }

    /// Every frame when no project is on its way: has he saved it, or changed his mind?
    pub(crate) fn look_after_going(&mut self) {
        let is_busy = self.desk.app.browse.open.is_some() || self.is_moving();
        if is_busy || !self.going.as_ref().is_some_and(|g| g.is_saving) {
            return;
        }
        // Never later, when he has gone on with something else. What is being moved belongs to this project.
        if self.is_unsaved() || self.is_moving_files() { self.stay() } else { self.go() }
    }

    fn go(&mut self) {
        if let Some(Going { to, media, .. }) = self.going.take() {
            self.come_along = media;
            self.move_project(to);
        }
    }

    fn stay(&mut self) {
        self.going = None;
        self.desk.app.asks_to_save = false;
    }
}
