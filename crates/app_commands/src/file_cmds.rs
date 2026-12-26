//! Files into the project, and the file the project itself is in.

use crate::{ActsOn, App, Command, FileRequest, FilesFor, MediaPlace, Need};
use app_project::{BinId, Store};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub fn commands() -> Vec<Command> {
    vec![
        ask("file.import", |app| FileRequest::Choose(FilesFor::Import(app.bin_for_new()))),
        ask("file.new_project", |_| FileRequest::NewProject),
        ask("file.open_project", |_| FileRequest::OpenProject),
        ask("file.save_project_as", |_| FileRequest::SaveProjectAs),
    ]
}

fn ask(id: &'static str, request: fn(&App) -> FileRequest) -> Command {
    Command::new(id, Need::Always, ActsOn::NotLayers, move |app| {
        let request = request(app);
        app.file_requests.push(request);
        Ok(())
    })
}

impl App {
    /// The bin that new files go into: the one he looks in.
    pub fn bin_for_new(&self) -> Option<BinId> {
        match self.media_places().as_slice() {
            [MediaPlace::Bin(bin)] => Some(*bin),
            _ => None,
        }
    }

    /// Another project takes the place of this one. How he has set the panels and his tools stays.
    pub fn take_project(&mut self, store: Store) {
        let old = std::mem::take(&mut self.session);
        self.session.mode = old.mode;
        self.session.auto_key = old.auto_key;
        self.session.timeline.values_height = old.timeline.values_height;
        self.session.view_tool = old.view_tool;
        self.session.media.view = old.media.view;
        self.session.view = old.view;
        self.session.view.picked_guide = None;
        self.requests.clear();
        self.films.leave_project();
        self.store = store;
        self.files.drop_asked();
        self.relinking.clear();
        let paths: BTreeSet<_> = self.store.project().media().map(|m| PathBuf::from(&m.path)).collect();
        self.files.keep_only(|path| paths.contains(path));
        self.scenes.forget();
        let first = self.store.project().comps().next().map(|c| c.id);
        if let Some(comp) = first {
            self.open_comp(comp);
        }
    }
}
