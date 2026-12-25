//! New, Open and Save as: reading and writing whole projects may take a while on a slow disk, so another thread does it.
//! Until it is done he can press nothing. It is over before he notices, and nothing he does can end up in the wrong
//! project.

use crate::Window;
use crate::work_file::WorkFile;
use app_commands::file_names::file_name;
use app_format::FileError;
use app_project::{Project, Store};
use eframe::egui::{Event, RawInput};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;

pub(crate) enum Move {
    New,
    Open(PathBuf),
    SaveAs(PathBuf),
}

/// The project that is there after it. `None`: the same as before.
type Moved = Result<Option<Store>, FileError>;

/// It is under way, and who does it has the file.
pub(crate) struct Moving {
    worker: JoinHandle<(WorkFile, Moved)>,
    from: Arc<Project>,
    /// The name of the file.
    about: String,
}

impl Move {
    fn about(&self) -> String {
        match self {
            Self::New => String::new(),
            Self::Open(file) | Self::SaveAs(file) => file_name(file),
        }
    }

    fn done(self, work: &mut WorkFile, project: &Arc<Project>) -> Moved {
        match self {
            Self::New => work.start_new(project).map(Some),
            Self::Open(file) => work.go_to(project, &file).map(Some),
            Self::SaveAs(file) => work.save_as(project, &file).map(|()| None),
        }
    }
}

impl Window {
    pub(crate) fn move_project(&mut self, to: Move) {
        self.wait_for_move();
        let (from, about) = (self.desk.app.store.without_held(), to.about());
        let Some(mut work) = self.work.take() else {
            let moved = match to {
                Move::New => Ok(Some(Store::default())),
                Move::Open(file) => app_format::open(&file).map(|o| Some(o.store)),
                Move::SaveAs(file) => app_format::save(&from, &file).map(|()| None),
            };
            return self.take_moved(moved, &about);
        };
        let (project, wake) = (Arc::clone(&from), self.ctx.clone());
        let worker = std::thread::spawn(move || {
            // Whatever happens, the file comes back: without it nothing he does would be written down.
            let moved = catch_unwind(AssertUnwindSafe(|| to.done(&mut work, &project)));
            wake.request_repaint();
            (work, moved.unwrap_or_else(|_| Err(FileError::Unreadable(app_labels::text("error.broke").into()))))
        });
        self.moving = Some(Moving { worker, from, about });
    }

    /// A project is on its way in or out.
    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    /// Every frame, before anything else.
    pub(crate) fn look_after_move(&mut self) {
        if self.moving.as_ref().is_some_and(|m| m.worker.is_finished()) {
            self.wait_for_move();
        }
    }

    /// Only the app that closes has to wait.
    pub(crate) fn wait_for_move(&mut self) {
        let Some(Moving { worker, from, about }) = self.moving.take() else { return };
        let Ok((work, moved)) = worker.join() else {
            return log::error!("the project file was lost on the way");
        };
        let now = self.desk.app.store.project();
        if matches!(moved, Ok(Some(_))) && !now.same_content(&from) {
            // Nobody could press anything, but if something changed all the same it is not thrown away.
            log::warn!("the project changed while he left it");
            if let Err(why) = work.keep_aside(now) {
                log::error!("what changed could not be kept: {why}");
            }
        }
        self.work = Some(work);
        self.take_moved(moved, &about);
    }

    fn take_moved(&mut self, moved: Moved, about: &str) {
        // They were let go together with this project, and have nothing to do in another one.
        let media = std::mem::take(&mut self.come_along);
        if let Some(Some(store)) = self.say_what_went_wrong(moved, about) {
            self.desk.app.take_project(store);
            self.import(media);
        }
    }

    /// What he presses while a project is on its way is for neither of them. That he lets go counts.
    pub(crate) fn hold_back(&self, input: &mut RawInput) {
        if self.is_moving() {
            input.events.retain(|event| {
                matches!(
                    event,
                    Event::PointerMoved(_)
                        | Event::PointerGone
                        | Event::WindowFocused(_)
                        | Event::PointerButton { pressed: false, .. }
                        | Event::Key { pressed: false, .. }
                )
            });
            input.dropped_files.clear();
        }
    }
}
