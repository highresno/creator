//! The graphs he keeps for all his projects: a folder with one project file for each. Read when the app opens, written
//! when one of them changes.

use crate::kept_files::set_aside;
use app_commands::nodes::Library;
use app_format::{EXTENSION, FileError};
use app_project::Project;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

type Graphs = BTreeMap<Arc<str>, Arc<Project>>;

pub struct LibraryFiles {
    /// Of the app. The files are in one of its own in there.
    folder: PathBuf,
    /// As they are on the disk.
    written: Graphs,
    writing: Option<JoinHandle<Result<(), FileError>>>,
}

fn file(folder: &Path, number: &str) -> PathBuf {
    // It comes out of a file, which may say anything.
    let safe: String = number.chars().filter(char::is_ascii_alphanumeric).collect();
    folder.join("library").join(format!("{safe}.{EXTENSION}"))
}

impl LibraryFiles {
    pub fn open(folder: &Path) -> (Self, Library) {
        let all = fs::read_dir(folder.join("library")).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
        let mut files: Vec<_> = all.filter(|p| p.extension().is_some_and(|e| e == EXTENSION)).collect();
        files.sort();
        let read = |path: PathBuf| match app_format::open(&path) {
            Ok(opened) => Some(Arc::clone(opened.store.project())),
            Err(why) => {
                // It stays where it is: a newer version of the app may have written it.
                log::error!("{} can not be opened: {why}", path.display());
                None
            }
        };
        let library = Library::new(files.into_iter().filter_map(read));
        let written = graphs(&library);
        (Self { folder: folder.to_path_buf(), written, writing: None }, library)
    }

    /// Every frame. Writing happens on another thread. `false` = the last ones could not be written.
    pub fn keep(&mut self, library: &Library) -> bool {
        if self.writing.as_ref().is_some_and(|w| !w.is_finished()) {
            return true;
        }
        let is_fine = self.finish();
        let is_same = |(number, kept): (&Arc<str>, &app_commands::nodes::library::Kept)| {
            self.written.get(number).is_some_and(|w| Arc::ptr_eq(w, &kept.project))
        };
        if library.iter().count() == self.written.len() && library.iter().all(is_same) {
            return is_fine;
        }
        let (now, before) = (graphs(library), std::mem::take(&mut self.written));
        self.written.clone_from(&now);
        let folder = self.folder.clone();
        self.writing = Some(std::thread::spawn(move || write(&folder, &before, &now)));
        is_fine
    }

    /// What he has just kept is on the disk after this.
    pub fn close(&mut self, library: &Library) {
        self.finish();
        self.keep(library);
        self.finish();
    }

    fn finish(&mut self) -> bool {
        let Some(writing) = self.writing.take() else { return true };
        let done = writing.join().unwrap_or(Ok(()));
        if let Err(why) = &done {
            log::error!("the library could not be written: {why}");
        }
        done.is_ok()
    }
}

fn graphs(library: &Library) -> Graphs {
    library.iter().map(|(number, kept)| (Arc::clone(number), Arc::clone(&kept.project))).collect()
}

fn write(folder: &Path, before: &Graphs, now: &Graphs) -> Result<(), FileError> {
    fs::create_dir_all(folder.join("library"))?;
    // What he takes out can be put back by hand: nothing else can undo it.
    let gone = before.keys().filter(|number| !now.contains_key(*number)).map(|n| file(folder, n));
    gone.filter(|f| f.exists()).for_each(|f| set_aside(folder, &f));
    let is_new =
        |(number, project): &(&Arc<str>, &Arc<Project>)| !before.get(*number).is_some_and(|b| Arc::ptr_eq(b, project));
    now.iter().filter(is_new).try_for_each(|(number, project)| app_format::save(project, &file(folder, number)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::App;

    fn kept(folder: &Path) -> Vec<String> {
        LibraryFiles::open(folder).1.iter().map(|(_, k)| k.name()).collect()
    }

    #[test]
    fn what_he_keeps_is_there_in_every_project_until_he_takes_it_out() {
        let folder = std::env::temp_dir().join(format!("video_app_library_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let (mut files, library) = LibraryFiles::open(&folder);
        let mut app = App::default();
        app.library = library;
        let commands = app_commands::Registry::default();
        commands.run("nodes.new_graph", &mut app).unwrap();
        commands.run("nodes.library_save", &mut app).unwrap();
        files.close(&app.library);
        assert_eq!(kept(&folder).len(), 1);
        let number = app.library.iter().next().map(|(n, _)| Arc::clone(n)).unwrap();
        app.library.remove(&number);
        files.close(&app.library);
        assert!(kept(&folder).is_empty());
        assert_eq!(fs::read_dir(folder.join("recovered")).unwrap().count(), 1, "the file is not lost");
    }
}
