//! Which project he has open and where it is saved. His work is there again when he opens the app, also after a crash.
//!
//! There is no Save: a project that has a file is written to it when he leaves it, as is everything else he does. One
//! without a file is kept in the app's own folder, so New and Open never lose anything and never ask.
//!
//! His file may be changed on another computer. The app remembers a sign of what it last saw there, and never writes over
//! anything else: what he did here then becomes a project of its own beside it.

use crate::beside::found_again;
use crate::kept_files::{self, TRIES, begins, keep_earlier, set_aside};
use app_commands::file_names::{as_file_name, free};
use app_format::{About, Autosave, EXTENSION, FileError, Opened, Work};
use app_project::{Project, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

pub struct WorkFile {
    folder: PathBuf,
    /// The project file, when it has one.
    file: Option<PathBuf>,
    /// Of what was in that file when it was last read or written here.
    sign: Option<String>,
    /// The project as it is in that file. The same = nothing to write.
    written: Arc<Project>,
    /// The project as it was last written down in the app's own folder.
    remembered: Arc<Project>,
    /// Of the last thing written down. See `About::number`.
    number: u64,
    autosave: Option<Autosave>,
    writing: Option<JoinHandle<Result<(), FileError>>>,
    /// When it was last tried to begin an autosave that could not begin.
    tried: Instant,
    /// The last try to write his work down went wrong.
    pub is_failing: bool,
    /// While it stands on the disk, the start is not over: see `trouble`.
    starting: Option<Instant>,
    /// What he should know about how it was opened or left. Labels in `app_labels`. The window takes them away.
    pub news: Vec<&'static str>,
}

/// How long to wait before the autosave is begun again.
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// Running for so long with a project, the app can be opened with it.
const SAFE_AFTER: Duration = Duration::from_secs(20);

/// A project that is about to be opened, and the file it belongs to.
#[derive(Default)]
struct Taken {
    store: Store,
    file: Option<PathBuf>,
    sign: Option<String>,
    /// What is in the file. Nothing = not known, so it is written when he leaves the project.
    written: Arc<Project>,
}

/// Whether his file has what he did.
#[derive(Debug, PartialEq)]
enum InFile {
    Yes,
    /// Someone else has changed it since it was read here. It was left alone.
    ChangedElsewhere,
}

impl WorkFile {
    /// Finds what he was working on, and starts writing down what he does from here.
    pub fn open(folder: &Path) -> (Self, Store) {
        let last = last(folder);
        let mut news = Vec::new();
        if begins(folder) > TRIES {
            log::error!("the app stopped {TRIES} times while this project was opened, so it starts without it");
            let left = Autosave::left_behind(&folder.join("autosave")).into_iter().map(|work| work.file);
            left.chain(last.exists().then(|| last.clone())).for_each(|file| set_aside(folder, &file));
            news.push("message.opened_empty");
        }
        let saved = changed(&last);
        let before = read_last(folder, &last, &mut news);
        let mut number = before.as_ref().map_or(0, |b| b.about.number);
        let (mut crashed, mut aside) = (None, Vec::new());
        for work in Autosave::left_behind(&folder.join("autosave")) {
            match work.project {
                Ok(mut opened) if crashed.is_none() && is_newer(&opened.about, work.changed, number, saved) => {
                    log::warn!("the app did not close the normal way last time: went on from {}", work.file.display());
                    news.push("message.recovered");
                    number = number.max(opened.about.number);
                    opened.about.not_in_file = true;
                    crashed = Some((opened, Some(work.changed)));
                }
                Ok(opened) => {
                    let goes_on = crashed.as_ref().map(|(c, _)| c).or(before.as_ref());
                    if !goes_on.is_some_and(|g| g.store.project().same_content(opened.store.project())) {
                        log::warn!("{} is older than what is opened", work.file.display());
                        news.push("message.work_set_aside");
                    }
                }
                Err(why) => {
                    log::error!("{} can not be opened: {why}", work.file.display());
                    news.push("message.last_unreadable");
                }
            }
            aside.push(work.file);
        }
        let is_crash = crashed.is_some();
        let waits = !is_crash && before.as_ref().is_some_and(|b| b.about.not_in_file);
        let found = crashed.or_else(|| before.map(|b| (b, saved)));
        let taken = found.map(|(work, when)| belongs_to(work, when, &mut news)).unwrap_or_default();
        let Taken { mut store, file, sign, written } = taken;
        if let Some(file) = &file {
            store = found_again(store, file);
        }
        let mut work = Self {
            folder: folder.to_path_buf(),
            file,
            sign,
            written,
            remembered: Arc::default(),
            number,
            autosave: None,
            writing: None,
            tried: Instant::now(),
            is_failing: false,
            starting: Some(Instant::now()),
            news,
        };
        work.tell_repaired(&store);
        if waits && work.file.is_some() && !matches!(work.put_in_file(store.project()), Ok(InFile::Yes)) {
            work.news.push("message.file_not_written");
        }
        // Safe under its new name before the old one is moved: the app may stop again at once.
        match work.remember(store.project()) {
            Ok(()) => aside.iter().for_each(|file| set_aside(folder, file)),
            Err(why) => log::error!("what was found could not be written down, so it stays where it is: {why}"),
        }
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
        if self.starting.is_some_and(|since| since.elapsed() > SAFE_AFTER) {
            self.is_started();
        }
        if self.autosave.is_none() && self.tried.elapsed() > TRY_AGAIN {
            self.start(store);
            // What he did meanwhile is not written yet.
            self.autosave.iter_mut().for_each(Autosave::failed);
        }
        let Some(autosave) = &mut self.autosave else { return true };
        if let Some(done) = self.writing.take_if(|w| w.is_finished()) {
            self.is_failing = !report(done, autosave);
        }
        if self.writing.is_some() {
            return true;
        }
        let about = || {
            self.number += 1;
            let (work_on, file_sign) = (self.file.clone(), self.sign.clone());
            About { work_on, file_sign, not_in_file: true, number: self.number }
        };
        if let Some(work) = autosave.due(store, about, Instant::now()) {
            self.writing = Some(std::thread::spawn(move || Work::write(&work)));
            return true;
        }
        autosave.is_behind(store)
    }

    /// An empty project. The one he had is kept first.
    pub fn start_new(&mut self, project: &Arc<Project>) -> Result<Store, FileError> {
        self.put_down(project)?;
        Ok(self.take_up(Taken::default()))
    }

    /// Another project. The one he had is kept first, but only when the other one can be opened.
    pub fn go_to(&mut self, project: &Arc<Project>, path: &Path) -> Result<Store, FileError> {
        let is_same = self.file.as_deref() == Some(path);
        if is_same {
            self.put_down(project)?;
        }
        let (sign, opened) = (sign_of(path), app_format::open(path)?);
        if !is_same {
            self.put_down(project)?;
        }
        self.tell_repaired(&opened.store);
        let written = Arc::clone(opened.store.project());
        let store = found_again(opened.store, path);
        Ok(self.take_up(Taken { store, file: Some(path.to_path_buf()), sign, written }))
    }

    /// From now on the project is in this file.
    pub fn save_as(&mut self, project: &Arc<Project>, path: &Path) -> Result<(), FileError> {
        let path = if path.extension().is_some_and(|e| e == EXTENSION) {
            path.to_path_buf()
        } else {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".{EXTENSION}"));
            PathBuf::from(name)
        };
        self.write_to(path, project)?;
        self.remember(project)
    }

    /// Everything is on the disk after this: in his file or in the app's folder. The app goes on.
    pub fn save(&mut self, store: &Store) -> Result<(), FileError> {
        // His own file may be on a disk that is gone, or full: the work is then still in the app's folder.
        let in_file = self.put_in_file(store.project());
        if let Err(why) = &in_file {
            log::error!("the project file could not be written: {why}");
        }
        let kept = self.remember(store.project());
        let is_safe = match self.file {
            Some(_) => matches!(in_file, Ok(InFile::Yes)),
            None => store.project().same_content(&Project::default()),
        };
        kept.or_else(|why| {
            log::error!("the work could not be written down in the app's folder: {why}");
            if is_safe || store.project().same_content(&self.remembered) { Ok(()) } else { Err(why) }
        })
    }

    /// The project can be opened, so nothing is wrong with it.
    fn is_started(&mut self) {
        if self.starting.take().is_some() {
            kept_files::is_up(&self.folder);
        }
    }

    /// The app closes. The autosave is only let go of when the work is safe.
    pub fn close(&mut self, store: &Store) {
        self.is_started();
        match self.save(store).and_then(|()| self.stop()) {
            Ok(()) => log::info!("closed, the work is saved"),
            Err(why) => log::error!("could not save on the way out: {why}"),
        }
    }

    /// Before another project comes: this one is safe, or he stays in it.
    fn put_down(&mut self, project: &Arc<Project>) -> Result<(), FileError> {
        if let Some(file) = self.file.clone() {
            match self.put_in_file(project) {
                Ok(InFile::Yes) => return Ok(()),
                Ok(InFile::ChangedElsewhere) => {
                    app_format::save(project, &free(&file))?;
                    self.news.push("message.file_changed_elsewhere");
                    return Ok(());
                }
                Err(why) => log::error!("{} could not be written: {why}", file.display()),
            }
        } else if project.same_content(&Project::default()) {
            return Ok(());
        }
        self.keep_aside(project)?;
        if self.file.is_some() {
            self.news.push("message.kept_in_projects");
        }
        Ok(())
    }

    /// As a project of its own in the app's folder.
    pub fn keep_aside(&self, project: &Arc<Project>) -> Result<(), FileError> {
        let folder = self.folder.join("projects");
        fs::create_dir_all(&folder)?;
        let named = self.file.as_deref().and_then(Path::file_stem).map(|n| n.to_string_lossy().into_owned());
        let name = named.or_else(|| project.comps().next().map(|c| app_labels::name(&c.name, None)));
        let name = as_file_name(&name.unwrap_or_else(|| "project".to_owned()));
        app_format::save(project, &free(&folder.join(format!("{name}.{EXTENSION}"))))
    }

    fn take_up(&mut self, taken: Taken) -> Store {
        let Taken { store, file, sign, written } = taken;
        (self.file, self.sign, self.written) = (file, sign, written);
        if let Err(why) = self.remember(store.project()).and_then(|()| self.stop()) {
            log::error!("the change of project could not be written down: {why}");
        }
        self.start(&store);
        store
    }

    /// What is open the next time the app opens.
    fn remember(&mut self, project: &Arc<Project>) -> Result<(), FileError> {
        let about = About {
            work_on: self.file.clone(),
            file_sign: self.sign.clone(),
            not_in_file: self.file.is_some() && !project.same_content(&self.written),
            number: self.number + 1,
        };
        fs::create_dir_all(&self.folder)?;
        app_format::save_work(project, &about, &last(&self.folder))?;
        (self.number, self.remembered) = (about.number, Arc::clone(project));
        Ok(())
    }

    fn start(&mut self, store: &Store) {
        self.tried = Instant::now();
        match Autosave::start(&self.folder.join("autosave"), store) {
            Ok(autosave) => (self.autosave, self.is_failing) = (Some(autosave), false),
            Err(why) => {
                log::error!("no autosave: {why}");
                self.is_failing = true;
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

    /// What he did goes into his file, when it has one and something is new.
    fn put_in_file(&mut self, project: &Arc<Project>) -> Result<InFile, FileError> {
        let Some(file) = self.file.clone() else { return Ok(InFile::Yes) };
        let there = sign_of(&file);
        if there.is_some() && project.same_content(&self.written) {
            return Ok(InFile::Yes);
        }
        if there.is_some() && self.sign.is_some() && there != self.sign {
            log::warn!("{} was changed by someone else, so it is left alone", file.display());
            return Ok(InFile::ChangedElsewhere);
        }
        self.write_to(file, project)?;
        Ok(InFile::Yes)
    }

    /// The file that was there is kept as it was: without a Save he can not choose that.
    fn write_to(&mut self, path: PathBuf, project: &Arc<Project>) -> Result<(), FileError> {
        if path.exists() {
            keep_earlier(&self.folder.join("earlier"), &path);
        }
        app_format::save(project, &path)?;
        (self.sign, self.written) = (sign_of(&path), Arc::clone(project));
        self.file = Some(path);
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

/// `None` = there is no such file now.
fn sign_of(file: &Path) -> Option<String> {
    let bytes = fs::read(file).ok()?;
    Some(format!("{}-{:08x}", bytes.len(), crc32fast::hash(&bytes)))
}

/// Is this autosave newer than what was written down at last?
fn is_newer(work: &About, when: SystemTime, number: u64, saved: Option<SystemTime>) -> bool {
    if work.number > 0 && number > 0 { work.number > number } else { saved.is_none_or(|s| when > s) }
}

fn read_last(folder: &Path, last: &Path, news: &mut Vec<&'static str>) -> Option<Opened> {
    if !last.exists() {
        return None;
    }
    let opened = app_format::open(last).inspect_err(|why| {
        log::error!("the last project can not be opened: {why}");
        news.push("message.last_unreadable");
        // Never write over something that could not be read.
        set_aside(folder, last);
    });
    opened.ok()
}

/// Is the project file still as it was when the app left it? `when` the work was written, for work without a sign.
fn belongs_to(work: Opened, when: Option<SystemTime>, news: &mut Vec<&'static str>) -> Taken {
    let Opened { store, about, .. } = work;
    let Some(file) = about.work_on else { return Taken { store, ..Taken::default() } };
    let there = sign_of(&file);
    let is_as_it_was = match (&there, &about.file_sign) {
        // Its disk is gone: he goes on, and it is written when the disk is there again.
        (None, _) => return Taken { store, file: Some(file), sign: about.file_sign, written: Arc::default() },
        (Some(now), Some(was)) => now == was,
        (Some(_), None) => changed(&file) <= when,
    };
    if is_as_it_was {
        let is_in_file = !about.not_in_file && about.file_sign.is_some();
        let written = if is_in_file { Arc::clone(store.project()) } else { Arc::default() };
        return Taken { store, file: Some(file), sign: there, written };
    }
    // It was changed on another computer, or put back from a copy.
    match app_format::open(&file) {
        Ok(other) if !about.not_in_file || other.store.project().same_content(store.project()) => {
            let written = Arc::clone(other.store.project());
            Taken { store: other.store, file: Some(file), sign: there, written }
        }
        Ok(_) => {
            news.push("message.file_changed_elsewhere");
            let own = free(&file);
            log::warn!("{} has other work in it: this goes on as {}", file.display(), own.display());
            match app_format::save(store.project(), &own) {
                Ok(()) => {
                    let (sign, written) = (sign_of(&own), Arc::clone(store.project()));
                    Taken { store, file: Some(own), sign, written }
                }
                Err(why) => {
                    log::error!("{} could not be written: {why}", own.display());
                    Taken { store, ..Taken::default() }
                }
            }
        }
        Err(why) => {
            log::error!("{} can not be opened: {why}", file.display());
            news.push("message.file_unreadable");
            Taken { store, ..Taken::default() }
        }
    }
}

/// For a copy of the app's folder: the work in it no longer belongs to his file, so the copy never writes there.
pub fn let_go_of_file(folder: &Path) {
    let last = last(folder);
    if !last.exists() {
        return;
    }
    let done = app_format::open(&last).and_then(|o| app_format::save_work(o.store.project(), &About::default(), &last));
    if let Err(why) = done {
        log::error!("the work in the copy could not be set free: {why}");
        let _ = fs::remove_file(last);
    }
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
        assert!(work.due(&store, About::default, Instant::now()).is_none());
        let later = Instant::now() + std::time::Duration::from_secs(9);
        work.due(&store, About::default, later).unwrap().write().unwrap();
        file.is_started();
        // The lock goes, the file stays: that is a crash.
        drop(file);
        for _ in 0..2 {
            let (file, store) = WorkFile::open(&folder);
            assert_eq!(store.project().comps().count(), 1);
            drop(file);
        }
        // Twice on the way up is enough: it may be the project that stops the app.
        let (mut file, store) = WorkFile::open(&folder);
        assert_eq!((store.project().comps().count(), &file.news[..]), (0, &["message.opened_empty"][..]));
        let kept = fs::read_dir(folder.join("recovered")).unwrap().filter_map(|e| Some(e.ok()?.path()));
        assert!(kept.map(|f| comps(&f)).max() == Some(1), "his work is kept");
        file.close(&store);
        assert!(!folder.join(kept_files::STARTING).exists());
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
        assert!(file.is_failing, "it stands there as long as it is so");
        assert!(file.keep(&store), "it asks to be asked again");
        fs::remove_file(&place).unwrap();
        file.tried = Instant::now().checked_sub(TRY_AGAIN * 2).unwrap();
        assert!(file.keep(&store));
        assert!(!file.is_failing);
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
        work.save_as(store.project(), &folder.join("film")).unwrap();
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
        work.save_as(store.project(), &folder.join("film")).unwrap();
        let film = folder.join("film.create");
        assert_eq!((work.file(), comps(&film)), (Some(film.as_path()), 1));
        add_comp(&mut store);
        let store = work.start_new(store.project()).unwrap();
        assert_eq!((work.file(), store.project().comps().count(), comps(&film)), (None, 0, 2));
        let earlier: Vec<_> = fs::read_dir(folder.join("earlier")).unwrap().collect();
        assert_eq!(comps(&earlier[0].as_ref().unwrap().path()), 1, "the file as it was before is kept");
        let mut store = work.go_to(store.project(), &film).unwrap();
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
        let mut store = work.start_new(store.project()).unwrap();
        assert!(!folder.join("projects").exists(), "an empty one is nothing to keep");
        add_comp(&mut store);
        work.start_new(store.project()).unwrap();
        let mut store = work.start_new(store.project()).unwrap();
        let kept: Vec<_> = fs::read_dir(folder.join("projects")).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(kept.iter().map(|p| comps(p)).collect::<Vec<_>>(), [1, 1]);
        add_comp(&mut store);
        let broken = folder.join("broken.create");
        fs::write(&broken, "half a proj").unwrap();
        assert!(work.go_to(store.project(), &broken).is_err());
        assert_eq!((work.file(), fs::read_to_string(&broken).unwrap().as_str()), (None, "half a proj"));
    }

    #[test]
    fn the_newest_of_the_file_and_the_work_is_what_opens() {
        let folder = folder("newest");
        let (mut work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        let film = folder.join("film.create");
        work.save_as(store.project(), &film).unwrap();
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
        assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 2), "its disk is gone");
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

    /// Someone else opens the file, adds a comp and saves it. The clock of that computer may say anything.
    fn changed_elsewhere(film: &Path, when: SystemTime) {
        let mut store = app_format::open(film).unwrap().store;
        add_comp(&mut store);
        add_comp(&mut store);
        app_format::save(store.project(), film).unwrap();
        fs::File::options().append(true).open(film).unwrap().set_modified(when).unwrap();
    }

    /// The app dies with its work written down.
    fn crash(mut work: WorkFile, store: &Store) {
        work.autosave.as_mut().unwrap().failed();
        let later = Instant::now() + Duration::from_secs(60);
        let about = || {
            let (work_on, file_sign, number) = (work.file.clone(), work.sign.clone(), work.number + 1);
            About { work_on, file_sign, not_in_file: true, number }
        };
        let autosave = work.autosave.as_mut().unwrap();
        assert!(autosave.due(store, about, Instant::now()).is_none());
        autosave.due(store, about, later).unwrap().write().unwrap();
    }

    fn named(name: &str) -> (PathBuf, PathBuf, WorkFile, Store) {
        let folder = folder(name);
        let (mut work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        let film = folder.join("film.create");
        work.save_as(store.project(), &film).unwrap();
        (folder, film, work, store)
    }

    #[test]
    fn a_file_changed_elsewhere_is_never_written_over_after_a_crash() {
        let (folder, film, work, mut store) = named("crash_other");
        add_comp(&mut store);
        crash(work, &store);
        changed_elsewhere(&film, SystemTime::now());
        let (mut work, store) = WorkFile::open(&folder);
        let own = folder.join("film 2.create");
        assert_eq!((work.file(), store.project().comps().count()), (Some(own.as_path()), 2));
        assert_eq!(work.news, ["message.recovered", "message.file_changed_elsewhere"]);
        work.start_new(store.project()).unwrap();
        assert_eq!((comps(&film), comps(&own)), (3, 2));
    }

    #[test]
    fn a_file_changed_elsewhere_while_the_app_was_open_is_what_opens() {
        let (folder, film, mut work, store) = named("open_other");
        let hour = Duration::from_secs(3600);
        changed_elsewhere(&film, SystemTime::now() - hour);
        work.close(&store);
        let (mut work, mut store) = WorkFile::open(&folder);
        assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 3));
        // Now both have done something.
        add_comp(&mut store);
        changed_elsewhere(&film, SystemTime::now() - hour);
        let store = work.start_new(store.project()).unwrap();
        assert_eq!(work.news, ["message.file_changed_elsewhere"]);
        assert_eq!((comps(&film), comps(&folder.join("film 2.create"))), (5, 4));
        let mut store = work.go_to(store.project(), &film).unwrap();
        add_comp(&mut store);
        changed_elsewhere(&film, SystemTime::now() - hour);
        work.close(&store);
        assert_eq!(comps(&film), 7);
        let (work, store) = WorkFile::open(&folder);
        let own = folder.join("film 3.create");
        assert_eq!((work.file(), store.project().comps().count()), (Some(own.as_path()), 6));
    }

    #[test]
    fn work_from_a_crash_is_found_also_when_the_clock_went_back() {
        let folder = folder("clock");
        let (work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        crash(work, &store);
        let later = SystemTime::now() + Duration::from_secs(3600);
        fs::File::options().append(true).open(last(&folder)).unwrap().set_modified(later).unwrap();
        let (work, store) = WorkFile::open(&folder);
        assert_eq!((store.project().comps().count(), work.news.as_slice()), (1, ["message.recovered"].as_slice()));
    }

    #[test]
    fn he_is_told_when_work_is_put_aside() {
        let (folder, _, work, store) = named("aside");
        let mut other = Store::default();
        add_comp(&mut other);
        add_comp(&mut other);
        drop(work);
        let old = folder.join("autosave").join(format!("work-1.{EXTENSION}"));
        app_format::save_work(other.project(), &About { number: 1, ..About::default() }, &old).unwrap();
        let (work, opened) = WorkFile::open(&folder);
        assert!(opened.project().same_content(store.project()));
        assert_eq!(work.news, ["message.work_set_aside"]);
    }

    #[test]
    fn his_file_is_written_when_the_folder_of_the_app_takes_no_more() {
        let (folder, film, mut work, mut store) = named("full");
        add_comp(&mut store);
        // A file where a folder should be: nothing can be written there, as on a full disk.
        _ = fs::remove_dir_all(folder.join("earlier"));
        fs::write(folder.join("earlier"), "").unwrap();
        fs::remove_file(last(&folder)).unwrap();
        fs::create_dir_all(last(&folder).join("in the way")).unwrap();
        work.save(&store).unwrap();
        assert_eq!((comps(&film), comps(&folder.join("film.earlier.create"))), (2, 1));
        // Without a file of his own there is nowhere left.
        let mut store = work.start_new(store.project()).unwrap();
        work.save(&store).unwrap();
        add_comp(&mut store);
        add_comp(&mut store);
        assert!(work.save(&store).is_err(), "he must be asked before the app closes");
    }

    #[test]
    fn the_folder_of_the_app_is_made_again() {
        let folder = folder("taken_away");
        let (mut work, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        fs::remove_dir_all(&folder).unwrap();
        work.close(&store);
        assert_eq!(WorkFile::open(&folder).1.project().comps().count(), 1);
    }

    #[test]
    fn he_can_go_on_with_something_else_when_the_disk_of_his_file_is_gone() {
        let (folder, _, mut work, mut store) = named("gone");
        let away = folder.join("stick");
        fs::create_dir_all(&away).unwrap();
        work.save_as(store.project(), &away.join("film")).unwrap();
        add_comp(&mut store);
        fs::remove_dir_all(&away).unwrap();
        work.close(&store);
        let (mut work, store) = WorkFile::open(&folder);
        assert_eq!(work.news, ["message.file_not_written"]);
        let new = work.start_new(store.project()).unwrap();
        assert_eq!((new.project().comps().count(), work.file()), (0, None));
        assert_eq!(work.news.last(), Some(&"message.kept_in_projects"));
        assert_eq!(comps(&folder.join("projects").join("film.create")), 2);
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
