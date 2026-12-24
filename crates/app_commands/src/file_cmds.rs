//! Files into the project, and the file the project itself is in.

use crate::{ActsOn, App, Command, FileRequest, FilesFor, MediaPlace, Need};
use app_project::BinId;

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
}
