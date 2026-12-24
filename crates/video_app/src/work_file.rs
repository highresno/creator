//! Which project he has open and where it is saved. His work is there again when he opens the app, also after a crash.
//!
//! There is no Save: a project that has a file is written to it when he leaves it, as is everything else he does. One
//! without a file is kept in the app's own folder, so New and Open never lose anything and never ask.

use app_commands::file_names::{as_file_name, free};
use app_format::{Autosave, EXTENSION, FileError, Work};
use app_project::{Project, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct WorkFile {
    folder: PathBuf,
    /// The project file, when it has one.
    file: Option<PathBuf>,
    /// The project as it is in that file. The same = nothing to write.
    written: Arc<Project>,
    autosave: Option<Autosave>,
    writing: Option<JoinHandle<Result<(), FileError>>>,
    /// When it was last tried to begin an autosave that could not begin.
    tried: Instant,
    /// What he should know: about how it was opened, or that it can not be saved. Labels in `app_labels`. The window
    /// takes them away.
    pub news: Vec<&'static str>,
}

/// How long to wait before the autosave is begun again.
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// How many files that were written over are kept as they were.
const EARLIER: usize = 100;

impl WorkFile {
    /// Finds what he was working on, and starts writing down what he does from here.
    pub fn open(folder: &Path) -> (Self, Store) {
        let (last, left) = (last(folder), folder.join("autosave"));
        let saved = changed(&last);
        let mut found = None;
        let mut news = Vec::new();
        for work in Autosave::left_behind(&left) {
            match work.project {
                Ok(opened) if found.is_none() && saved.is_none_or(|s| work.changed > s) => {
                    log::warn!("the app did not close the normal way last time: went on from {}", work.file.display());
                    news.push("message.recovered");
                    // Safe under its new name before the old one is moved: the app may stop again at once.
                    let kept = app_format::save_work(opened.store.project(), opened.work_on.as_deref(), &last);
                    found = Some((opened.store, opened.work_on));
                    if let Err(why) = kept {
                        log::error!("what was found could not be written down, so it stays where it is: {why}");
                        continue;
                    }
                }
                Ok(_) => {}
                Err(why) => {
                    log::error!("{} can not be opened: {why}", work.file.display());
                    news.push("message.last_unreadable");
                }
            }
            set_aside(folder, &work.file);
        }
        let (store, file) = found.or_else(|| open_last(folder, &last, &mut news)).unwrap_or_default();
        // The file may be older than this work, so the first time it is always written.
        let written = Arc::default();
        let (folder, tried) = (folder.to_path_buf(), Instant::now());
        let mut work = Self { folder, file, written, autosave: None, writing: None, tried, news };
        work.tell_repaired(&store);
        work.start(&store);
        (work, store)
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// Where dialogs for projects open.
    pub fn projects_folder(&self) -> PathBuf {
        let beside = self.file.as_deref().and_then(Path::parent);
        beside.map_or_else(|| self.folder.join("projects"), Path::to_path_buf)
    }

    /// Every frame. Writing happens on another thread, so the window never waits for the disk. `true` = something waits
    /// to be written, so ask again soon.
    pub fn keep(&mut self, store: &Store) -> bool {
        if self.autosave.is_none() && self.tried.elapsed() > TRY_AGAIN {
            self.start(store);
            // What he did meanwhile is not written yet.
            self.autosave.iter_mut().for_each(Autosave::failed);
        }
        let Some(autosave) = &mut self.autosave else { return true };
        if let Some(done) = self.writing.take_if(|w| w.is_finished())
            && !report(done, autosave)
        {
            self.news.push("message.work_not_saved");
        }
        if self.writing.is_some() {
            return true;
        }
        if let Some(work) = autosave.due(store, self.file.as_deref(), Instant::now()) {
            self.writing = Some(std::thread::spawn(move || Work::write(&work)));
            return true;
        }
        autosave.is_behind(store)
    }

    /// An empty project. What was open is saved first.
    pub fn start_new(&mut self, store: &Store) -> Result<Store, FileError> {
        self.put_down(store)?;
        Ok(self.take_up(Store::default(), None))
    }

    /// Another project. What was open is saved first, and stays open when the other can not be read.
    pub fn go_to(&mut self, store: &Store, path: &Path) -> Result<Store, FileError> {
        self.put_down(store)?;
        let opened = app_format::open(path)?;
        self.tell_repaired(&opened.store);
        Ok(self.take_up(opened.store, Some(path.to_path_buf())))
    }

    /// From now on the project is in this file.
    pub fn save_as(&mut self, store: &Store, path: &Path) -> Result<(), FileError> {
        let path = if path.extension().is_some_and(|e| e == EXTENSION) {
            path.to_path_buf()
        } else {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".{EXTENSION}"));
            PathBuf::from(name)
        };
        self.write_to(&path, store.project())?;
        self.file = Some(path);
        self.remember(store)
    }

    /// Everything is on the disk after this. The app goes on.
    pub fn save(&mut self, store: &Store) -> Result<(), FileError> {
        // His own file may be on a disk that is gone: the work is then still in the app's folder.
        let in_file = match self.file.clone() {
            Some(file) => self.write_to(&file, store.project()),
            None => Ok(()),
        };
        if let Err(why) = in_file {
            log::error!("the project file could not be written: {why}");
        }
        self.remember(store)
    }

    /// The app closes. The autosave is only let go of when the work is safe.
    pub fn close(&mut self, store: &Store) {
        match self.save(store).and_then(|()| self.stop()) {
            Ok(()) => log::info!("closed, the work is saved"),
            Err(why) => log::error!("could not save on the way out: {why}"),
        }
    }

    /// Before another project comes: this one is safe, or he stays in it.
    fn put_down(&mut self, store: &Store) -> Result<(), FileError> {
        let project = store.project();
        match self.file.clone() {
            Some(file) => self.write_to(&file, project),
            None if project.same_content(&Project::default()) => Ok(()),
            None => {
                let folder = self.folder.join("projects");
                fs::create_dir_all(&folder)?;
                let name = project.comps().next().map(|c| app_labels::name(&c.name, None));
                let name = as_file_name(&name.unwrap_or_else(|| "project".to_owned()));
                app_format::save(project, &free(&folder.join(format!("{name}.{EXTENSION}"))))
            }
        }
    }

    fn take_up(&mut self, store: Store, file: Option<PathBuf>) -> Store {
        (self.file, self.written) = (file, Arc::clone(store.project()));
        if let Err(why) = self.remember(&store).and_then(|()| self.stop()) {
            log::error!("the change of project could not be written down: {why}");
        }
        self.start(&store);
        store
    }

    /// What is open the next time the app opens.
    fn remember(&self, store: &Store) -> Result<(), FileError> {
        app_format::save_work(store.project(), self.file.as_deref(), &last(&self.folder))
    }

    fn start(&mut self, store: &Store) {
        self.tried = Instant::now();
        match Autosave::start(&self.folder.join("autosave"), store) {
            Ok(autosave) => self.autosave = Some(autosave),
            Err(why) => {
                log::error!("no autosave: {why}");
                self.news.push("message.work_not_saved");
            }
        }
    }

    /// Values this version does not know were given others. The file as it was is kept when it is written over.
    fn tell_repaired(&mut self, store: &Store) {
        if !store.repaired().is_empty() {
            log::warn!("values that were not known here are as new: {}", store.repaired().join(", "));
            self.news.push("message.values_repaired");
        }
    }

    fn stop(&mut self) -> Result<(), FileError> {
        let Some(mut autosave) = self.autosave.take() else { return Ok(()) };
        // Else it could write the file again after it was taken away.
        if let Some(writing) = self.writing.take() {
            report(writing, &mut autosave);
        }
        autosave.finish()
    }

    /// Only when something is new. The file that was there is kept as it was: without a Save he can not choose that.
    fn write_to(&mut self, path: &Path, project: &Arc<Project>) -> Result<(), FileError> {
        let same_file = self.file.as_deref() == Some(path) && path.exists();
        if same_file && project.same_content(&self.written) {
            return Ok(());
        }
        if path.exists() {
            keep_earlier(&self.folder.join("earlier"), path)?;
        }
        app_format::save(project, path)?;
        self.written = Arc::clone(project);
        Ok(())
    }
}

/// `false` = it is not on the disk, and will be tried again.
fn report(writing: JoinHandle<Result<(), FileError>>, autosave: &mut Autosave) -> bool {
    match writing.join() {
        Ok(Ok(())) => return true,
        Ok(Err(why)) => log::error!("autosave failed: {why}"),
        Err(_) => log::error!("autosave stopped in the middle"),
    }
    autosave.failed();
    false
}

fn last(folder: &Path) -> PathBuf {
    folder.join(format!("last.{EXTENSION}"))
}

fn changed(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|m| m.modified()).ok()
}

fn open_last(folder: &Path, last: &Path, news: &mut Vec<&'static str>) -> Option<(Store, Option<PathBuf>)> {
    if !last.exists() {
        return None;
    }
    let opened = match app_format::open(last) {
        Ok(opened) => opened,
        Err(why) => {
            log::error!("the last project can not be opened: {why}");
            news.push("message.last_unreadable");
            // Never write over something that could not be read.
            set_aside(folder, last);
            return None;
        }
    };
    let Some(file) = opened.work_on else { return Some((opened.store, None)) };
    // Newer than what the app left: it was changed on another computer, or put back from a copy.
    if changed(&file) <= changed(last) {
        return Some((opened.store, Some(file)));
    }
    match app_format::open(&file) {
        Ok(newer) => Some((newer.store, Some(file))),
        Err(why) => {
            log::error!("{} can not be opened: {why}", file.display());
            news.push("message.file_unreadable");
            Some((opened.store, None))
        }
    }
}

/// For a copy of the app's folder: the work in it no longer belongs to his file, so the copy never writes there.
pub fn let_go_of_file(folder: &Path) {
    let last = last(folder);
    if !last.exists() {
        return;
    }
    let done = app_format::open(&last).and_then(|o| app_format::save_work(o.store.project(), None, &last));
    if let Err(why) = done {
        log::error!("the work in the copy could not be set free: {why}");
        let _ = fs::remove_file(last);
    }
}

fn stamp() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis())
}

fn stamped(file: &Path) -> String {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{}-{name}", stamp())
}

/// Moved, never removed: it can be opened again if the wrong one was chosen.
pub(crate) fn set_aside(folder: &Path, file: &Path) {
    let kept = folder.join("recovered");
    let moved = fs::create_dir_all(&kept).and_then(|()| fs::rename(file, kept.join(stamped(file))));
    if let Err(why) = moved {
        log::error!("{} could not be set aside: {why}", file.display());
    }
}

fn keep_earlier(folder: &Path, file: &Path) -> Result<(), FileError> {
    fs::create_dir_all(folder)?;
    fs::copy(file, folder.join(stamped(file)))?;
    let mut kept: Vec<_> = fs::read_dir(folder)?.filter_map(|e| Some(e.ok()?.path())).collect();
    kept.sort();
    let too_many = kept.len().saturating_sub(EARLIER);
    kept.iter().take(too_many).try_for_each(fs::remove_file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::{Name, Place};
    use app_time::{Fps, Frame};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("video_app_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn add_comp(store: &mut Store) {
        let name = Name::Word("test".into());
        store.edit("test", Place::default(), |e| Ok(e.add_comp(name, [10, 10], Fps::FPS_25, Frame(5)))).unwrap();
    }

    #[test]
    fn work_is_there_again_the_next_time() {
        let folder = folder("again");
        let (mut file, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        file.close(&store);
        let (_, store) = WorkFile::open(&folder);
        assert_eq!(store.project().comps().count(), 1);
    }

    #[test]
    fn work_found_after_a_crash_survives_another_one() {
        let folder = folder("two_crashes");
        let (mut file, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        let work = file.autosave.as_mut().unwrap();
        assert!(work.due(&store, None, Instant::now()).is_none());
        let later = Instant::now() + std::time::Duration::from_secs(9);
        work.due(&store, None, later).unwrap().write().unwrap();
        // The lock goes, the file stays: that is a crash.
        drop(file);
        for _ in 0..2 {
            let (file, store) = WorkFile::open(&folder);
            assert_eq!(store.project().comps().count(), 1);
            drop(file);
        }
    }

    #[test]
    fn a_saved_project_is_still_looked_after() {
        let folder = folder("stay");
        let (mut file, mut store) = WorkFile::open(&folder);
        file.save(&store).unwrap();
        assert!(!file.keep(&store));
        add_comp(&mut store);
        assert!(file.keep(&store), "it asks to be asked again");
    }

    #[test]
    fn he_is_told_when_his_work_can_not_be_saved_and_it_is_tried_again() {
        let folder = folder("full");
        let (mut file, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        // A file where the folder should be: nothing can be written there, as on a full disk.
        file.stop().unwrap();
        let place = folder.join("autosave");
        fs::remove_dir_all(&place).unwrap();
        fs::write(&place, "").unwrap();
        file.start(&store);
        assert_eq!(file.news, ["message.work_not_saved"]);
        assert!(file.keep(&store), "it asks to be asked again");
        fs::remove_file(&place).unwrap();
        file.tried = Instant::now().checked_sub(TRY_AGAIN * 2).unwrap();
        assert!(file.keep(&store));
        assert!(file.autosave.as_ref().unwrap().is_behind(&store), "what he did meanwhile is written too");
    }

    #[test]
    fn he_is_told_when_the_work_of_a_crash_can_not_be_read() {
        let folder = folder("crash_unreadable");
        fs::create_dir_all(folder.join("autosave")).unwrap();
        fs::write(folder.join("autosave").join(format!("work-1.{EXTENSION}")), "half a proj").unwrap();
        let (file, _) = WorkFile::open(&folder);
        assert_eq!(file.news, ["message.last_unreadable"]);
        assert_eq!(fs::read_dir(folder.join("recovered")).unwrap().count(), 1);
    }

    #[test]
    fn a_copy_of_the_folder_never_writes_in_his_file() {
        let folder = folder("copy");
        let (mut work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        work.save_as(&store, &folder.join("film")).unwrap();
        work.close(&store);
        let_go_of_file(&folder);
        let (work, store) = WorkFile::open(&folder);
        assert_eq!((work.file(), store.project().comps().count()), (None, 1));
    }

    fn comps(path: &Path) -> usize {
        app_format::open(path).unwrap().store.project().comps().count()
    }

    #[test]
    fn a_project_with_a_file_is_written_to_it_when_he_leaves_it() {
        let folder = folder("named");
        let (mut work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        work.save_as(&store, &folder.join("film")).unwrap();
        let film = folder.join("film.create");
        assert_eq!((work.file(), comps(&film)), (Some(film.as_path()), 1));
        add_comp(&mut store);
        let store = work.start_new(&store).unwrap();
        assert_eq!((work.file(), store.project().comps().count(), comps(&film)), (None, 0, 2));
        let earlier: Vec<_> = fs::read_dir(folder.join("earlier")).unwrap().collect();
        assert_eq!(comps(&earlier[0].as_ref().unwrap().path()), 1, "the file as it was before is kept");
        let mut store = work.go_to(&store, &film).unwrap();
        add_comp(&mut store);
        work.close(&store);
        assert_eq!(comps(&film), 3);
        let (work, store) = WorkFile::open(&folder);
        assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 3));
    }

    #[test]
    fn a_project_without_a_file_is_not_lost_when_another_is_opened() {
        let folder = folder("unnamed");
        let (mut work, store) = WorkFile::open(&folder);
        let mut store = work.start_new(&store).unwrap();
        assert!(!folder.join("projects").exists(), "an empty one is nothing to keep");
        add_comp(&mut store);
        work.start_new(&store).unwrap();
        let mut store = work.start_new(&store).unwrap();
        let kept: Vec<_> = fs::read_dir(folder.join("projects")).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(kept.iter().map(|p| comps(p)).collect::<Vec<_>>(), [1, 1]);
        add_comp(&mut store);
        let broken = folder.join("broken.create");
        fs::write(&broken, "half a proj").unwrap();
        assert!(work.go_to(&store, &broken).is_err());
        assert_eq!((work.file(), fs::read_to_string(&broken).unwrap().as_str()), (None, "half a proj"));
    }

    #[test]
    fn the_newest_of_the_file_and_the_work_is_what_opens() {
        let folder = folder("newest");
        let (mut work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        let film = folder.join("film.create");
        work.save_as(&store, &film).unwrap();
        work.close(&store);
        // Changed on another computer.
        add_comp(&mut store);
        app_format::save(store.project(), &film).unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        fs::File::options().append(true).open(&film).unwrap().set_modified(later).unwrap();
        let (work, store) = WorkFile::open(&folder);
        assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 2));
        drop(work);
        fs::remove_file(&film).unwrap();
        let (work, store) = WorkFile::open(&folder);
        assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 1), "its disk is gone");
    }

    #[test]
    fn a_file_that_can_not_be_read_is_kept() {
        let folder = folder("broken");
        fs::create_dir_all(&folder).unwrap();
        fs::write(last(&folder), "half a proj").unwrap();
        let (mut file, store) = WorkFile::open(&folder);
        file.close(&store);
        let kept: Vec<_> = fs::read_dir(folder.join("recovered")).unwrap().collect();
        let kept = fs::read_to_string(kept[0].as_ref().unwrap().path()).unwrap();
        assert_eq!(kept, "half a proj");
    }

    #[test]
    fn work_from_a_crash_is_what_opens() {
        let folder = folder("crash");
        let (_, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        // The file a crashed app leaves: written, and nobody holds its lock.
        let text = app_format::write(store.project()).unwrap();
        fs::write(folder.join("autosave").join(format!("work-1.{EXTENSION}")), text).unwrap();
        let (_, store) = WorkFile::open(&folder);
        assert_eq!(store.project().comps().count(), 1);
    }
}
