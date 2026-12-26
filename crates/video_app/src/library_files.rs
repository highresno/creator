//! The graphs he keeps for all his projects: a folder with one project file for each. Read when the app opens, written
//! when one of them changes.

use crate::kept_files::set_aside;
use app_commands::file_names::file_name;
use app_commands::nodes::Library;
use app_format::{EXTENSION, FileError};
use app_project::Project;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type Graphs = BTreeMap<Arc<str>, Arc<Project>>;

/// What is on the disk when it has gone well, else why not.
type Writing = JoinHandle<Result<Graphs, FileError>>;

/// How long to wait before it is tried again.
const TRY_AGAIN: Duration = Duration::from_secs(5);

pub struct LibraryFiles {
    /// Of the app. The files are in one of its own in there.
    folder: PathBuf,
    /// As they are on the disk.
    written: Graphs,
    writing: Option<Writing>,
    /// The last try went wrong, then.
    failed: Option<Instant>,
}

fn file(folder: &Path, number: &str) -> PathBuf {
    // It comes out of a file, which may say anything.
    let safe: String = number.chars().filter(char::is_ascii_alphanumeric).collect();
    folder.join("library").join(format!("{safe}.{EXTENSION}"))
}

impl LibraryFiles {
    /// Also the names of what could not be opened, when there are any.
    pub fn open(folder: &Path) -> (Self, Library, Option<String>) {
        let all = fs::read_dir(folder.join("library")).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
        let mut files: Vec<_> = all.filter(|p| p.extension().is_some_and(|e| e == EXTENSION)).collect();
        files.sort();
        let mut unread = Vec::new();
        let read = |path: PathBuf| match app_format::open(&path) {
            Ok(opened) => Some(Arc::clone(opened.store.project())),
            Err(why) => {
                // It stays where it is: a newer version of the app may have written it.
                log::error!("{} can not be opened: {why}", path.display());
                unread.push(file_name(&path));
                None
            }
        };
        let library = Library::new(files.into_iter().filter_map(read));
        let written = graphs(&library);
        let names = (!unread.is_empty()).then(|| unread.join(", "));
        (Self { folder: folder.to_path_buf(), written, writing: None, failed: None }, library, names)
    }

    /// Every frame. Writing happens on another thread. `false` = the last ones could not be written.
    pub fn keep(&mut self, library: &Library) -> bool {
        if self.writing.as_ref().is_some_and(|w| !w.is_finished()) {
            return true;
        }
        let was_failing = self.failed.is_some();
        // He is told once, not at every try.
        let is_fine = self.finish() || was_failing;
        if self.failed.is_some_and(|f| f.elapsed() < TRY_AGAIN) {
            return is_fine;
        }
        let is_same = |(number, kept): (&Arc<str>, &app_commands::nodes::library::Kept)| {
            self.written.get(number).is_some_and(|w| Arc::ptr_eq(w, &kept.project))
        };
        if library.iter().count() == self.written.len() && library.iter().all(is_same) {
            return is_fine;
        }
        let (now, before, folder) = (graphs(library), self.written.clone(), self.folder.clone());
        self.writing = Some(std::thread::spawn(move || write(&folder, &before, &now).map(|()| now)));
        is_fine
    }

    /// What he has just kept is on the disk after this.
    pub fn close(&mut self, library: &Library) {
        self.finish();
        self.failed = None;
        self.keep(library);
        self.finish();
    }

    fn finish(&mut self) -> bool {
        let Some(writing) = self.writing.take() else { return true };
        match writing.join() {
            Ok(Ok(written)) => (self.written, self.failed) = (written, None),
            Ok(Err(why)) => {
                log::error!("the library could not be written: {why}");
                self.failed = Some(Instant::now());
            }
            Err(_) => {
                log::error!("the library stopped in the middle");
                self.failed = Some(Instant::now());
            }
        }
        self.failed.is_none()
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
        let (mut files, library, _) = LibraryFiles::open(&folder);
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

    #[test]
    fn what_could_not_be_written_is_tried_again_and_told_once() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("app");
        let (mut files, ..) = LibraryFiles::open(&place);
        let mut app = App::default();
        let commands = app_commands::Registry::default();
        ["nodes.new_graph", "nodes.library_save"].iter().for_each(|c| commands.run(c, &mut app).unwrap());
        // A file where the folder should be.
        let _ = fs::remove_dir_all(&place);
        fs::write(&place, "in the way").unwrap();
        let mut told = 0;
        let goes_on = |files: &mut LibraryFiles, told: &mut i32| {
            for _ in 0..20 {
                *told += i32::from(!files.keep(&app.library));
                // However slow the disk is.
                while files.writing.as_ref().is_some_and(|w| !w.is_finished()) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        goes_on(&mut files, &mut told);
        assert_eq!(told, 1);
        fs::remove_file(&place).unwrap();
        files.failed = Instant::now().checked_sub(TRY_AGAIN);
        goes_on(&mut files, &mut told);
        assert_eq!((told, kept(&place).len()), (1, 1));
    }
}
