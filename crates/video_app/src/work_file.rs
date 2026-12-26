//! Which project he has open and where it is saved. His work is there again when he opens the app, also after a crash.
//!
//! There is no Save: a project that has a file is written to it every few minutes and when he leaves it. One
//! without a file is kept in the app's own folder, so New and Open never lose anything. He is asked first: see `going`.
//!
//! His file may be changed on another computer. The app remembers a sign of what it last saw there, and never writes over
//! anything else: what he did here then becomes a project of its own beside it.

use crate::along::Along;
use crate::beside::found_again;
use crate::his_file::{InFile, Taken, ToFile, belongs_to, changed, sign_of};
use crate::kept_files::{self, TRIES, begins, keep_earlier, set_aside};
use app_commands::file_names::{as_file_name, free};
use app_format::{About, Autosave, EXTENSION, FileError, Opened};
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
    writing: Option<JoinHandle<Kept>>,
    /// On its way into his own file. The autosave goes on meanwhile: his disk may take its time.
    filing: Option<Filing>,
    /// The sign his file gets when that is done, so a crash in the middle is not taken for someone else's work.
    coming: Option<String>,
    /// When it was last seen to that his own file has what he did.
    filed: Instant,
    /// When it was last tried to begin an autosave that could not begin.
    tried: Instant,
    /// The last try to write his work down went wrong.
    pub is_failing: bool,
    /// While it stands on the disk, the start is not over: see `trouble`.
    starting: Option<Instant>,
    /// What he should know about how it was opened or left. Labels in `app_labels`. The window takes them away.
    pub news: Vec<&'static str>,
    /// What he opens is a copy, and his own file is never written to. For quick builds, which nobody has tested.
    pub only_copies: bool,
    along: Along,
    /// What goes along in the file he had open is taken out of it since the app began.
    taking: Option<JoinHandle<()>>,
    /// How many frames of what goes along were made since the app began. The window counts.
    pub made: u64,
    /// As many as that there were when his file was last seen to.
    made_in_file: u64,
}

/// How long to wait before the autosave is begun again.
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// His own file is never further behind what he does than this.
const FILE_EVERY: Duration = Duration::from_secs(5 * 60);

/// When to look again while something waits to be written.
const SOON: Duration = Duration::from_secs(1);

/// What is on its way into his own file, and who writes it.
type Filing = (Arc<Project>, PathBuf, JoinHandle<Result<InFile, FileError>>);

/// What came of an autosave, and what goes into his own file after it, with the sign that will have.
struct Kept {
    autosave: Result<(), FileError>,
    then: Option<(ToFile, Option<String>)>,
}

/// Running for so long with a project, the app can be opened with it.
const SAFE_AFTER: Duration = Duration::from_secs(20);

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
        let along = Along::of(folder);
        let taken = found.map(|(work, when)| belongs_to(work, when, &along, &mut news)).unwrap_or_default();
        let Taken { mut store, file, sign, written } = taken;
        if let Some(file) = &file {
            store = found_again(store, file);
        }
        // It may be much, and the window is not up yet.
        let taking = file.clone().map(|file| {
            let along = along.clone();
            std::thread::spawn(move || along.take_in(&file))
        });
        let mut work = Self {
            folder: folder.to_path_buf(),
            file,
            sign,
            written,
            remembered: Arc::default(),
            number,
            autosave: None,
            writing: None,
            filing: None,
            coming: None,
            filed: Instant::now(),
            tried: Instant::now(),
            is_failing: false,
            starting: Some(Instant::now()),
            news,
            only_copies: false,
            along,
            taking,
            made: 0,
            made_in_file: 0,
        };
        work.tell_repaired(&store);
        if waits && work.file.is_some() && !matches!(work.put_in_file(store.project()), Ok(InFile::Yes(_))) {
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

    /// What came along in his file is where it is looked for.
    pub fn is_taken_in(&self) -> bool {
        self.taking.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// There is something in the project that stands in no file of his. In a quick build: that he did not open it with.
    pub fn is_unsaved(&self, project: &Project) -> bool {
        self.file.is_none() && !project.same_content(&Project::default()) && !project.same_content(&self.written)
    }

    /// The app's own folder.
    pub fn own_folder(&self) -> &Path {
        &self.folder
    }

    /// He has given files another place on the disk. When his own is among them, it is there it is written from now on.
    pub fn follow(&mut self, moves: &[(PathBuf, PathBuf)], project: &Arc<Project>) {
        let Some(there) = self.file.as_deref().and_then(|file| app_browse::moved(file, moves)) else { return };
        self.file = Some(there);
        // Also when the app falls over before he does anything more.
        if let Err(why) = self.remember(project) {
            log::error!("where the project file is now could not be written down: {why}");
        }
    }

    /// Where projects are saved.
    pub fn projects_folder(&self) -> PathBuf {
        let beside = self.file.as_deref().and_then(Path::parent);
        beside.map_or_else(|| self.unsaved(), Path::to_path_buf)
    }

    /// Where projects without a file go when he leaves them.
    fn unsaved(&self) -> PathBuf {
        self.folder.join("projects")
    }

    /// The same, made so that he can always go there.
    pub fn place_for_unsaved(&self) -> Option<PathBuf> {
        let folder = self.unsaved();
        fs::create_dir_all(&folder).inspect_err(|why| log::error!("no folder for unsaved projects: {why}")).ok()?;
        Some(folder)
    }

    /// Every frame. Writing happens on other threads, so the window never waits for the disk. Gives how long it may take
    /// before it is asked again, when something waits to be written.
    pub fn keep(&mut self, store: &Store) -> Option<Duration> {
        if self.starting.is_some_and(|since| since.elapsed() > SAFE_AFTER) {
            self.is_started();
        }
        if self.filing.as_ref().is_some_and(|(_, _, worker)| worker.is_finished()) {
            self.finish_filing();
        }
        if self.autosave.is_none() && self.tried.elapsed() > TRY_AGAIN {
            self.start(store);
            // What he did meanwhile is not written yet.
            self.autosave.iter_mut().for_each(Autosave::failed);
        }
        let Some(autosave) = &mut self.autosave else { return Some(SOON) };
        if let Some(done) = self.writing.take_if(|w| w.is_finished()) {
            let then;
            (self.is_failing, then) = report(done, autosave);
            if let Some((to, coming)) = then {
                self.coming = coming;
                self.filing = Some((Arc::clone(&to.project), to.file.clone(), std::thread::spawn(move || to.write())));
            }
        }
        if self.writing.is_some() {
            return Some(SOON);
        }
        let to = self.due_in_file(store);
        let Some(autosave) = &mut self.autosave else { return Some(SOON) };
        let about = || {
            self.number += 1;
            let (work_on, file_sign, coming_sign) = (self.file.clone(), self.sign.clone(), self.coming.clone());
            About { work_on, file_sign, coming_sign, not_in_file: true, number: self.number }
        };
        if let Some(to) = to {
            let mut work = autosave.now(store, about);
            self.writing = Some(std::thread::spawn(move || {
                let coming = to.coming_sign().ok();
                work.about.coming_sign.clone_from(&coming);
                Kept { autosave: work.write(), then: Some((to, coming)) }
            }));
            return Some(SOON);
        }
        if let Some(work) = autosave.due(store, about, Instant::now()) {
            self.writing = Some(std::thread::spawn(move || Kept { autosave: work.write(), then: None }));
            return Some(SOON);
        }
        if autosave.is_behind(store) || self.filing.is_some() {
            return Some(SOON);
        }
        let is_new = !Arc::ptr_eq(store.project(), &self.written) || self.made != self.made_in_file;
        let is_waiting = self.file.is_some() && is_new;
        is_waiting.then(|| FILE_EVERY.saturating_sub(self.filed.elapsed()).max(SOON))
    }

    /// What should go into his own file now. Never half a drag: he may open the file on another computer.
    fn due_in_file(&mut self, store: &Store) -> Option<ToFile> {
        let file = self.file.clone()?;
        let is_time = self.filed.elapsed() >= FILE_EVERY && self.filing.is_none() && !store.is_dragging();
        let is_more = self.made != self.made_in_file;
        if !is_time || Arc::ptr_eq(store.project(), &self.written) && !is_more {
            return None;
        }
        (self.filed, self.made_in_file) = (Instant::now(), self.made);
        if store.project().same_content(&self.written) && !is_more {
            self.written = Arc::clone(store.project());
            return None;
        }
        Some(self.on_its_way(file, store.project()))
    }

    fn on_its_way(&self, file: PathBuf, project: &Arc<Project>) -> ToFile {
        let (sign, written) = (self.sign.clone(), Arc::clone(&self.written));
        let (project, along) = (Arc::clone(project), self.along.clone());
        ToFile { file, sign, written, project, earlier: self.earlier(), along }
    }

    fn earlier(&self) -> PathBuf {
        self.folder.join("earlier")
    }

    /// Waits when it is not done yet.
    fn finish_filing(&mut self) {
        let Some((project, file, worker)) = self.filing.take() else { return };
        self.coming = None;
        match worker.join() {
            // It was moved meanwhile, and may have been written before or after that.
            Ok(Ok(InFile::Yes(sign))) if self.file.as_ref() != Some(&file) && self.sign_now() != sign => {}
            Ok(Ok(InFile::Yes(sign))) => (self.sign, self.written) = (sign, project),
            // He is told when he leaves the project, and gets a file of his own then.
            Ok(Ok(InFile::ChangedElsewhere)) => {}
            Ok(Err(why)) => log::error!("the project file could not be written: {why}"),
            Err(_) => log::error!("writing the project file stopped in the middle"),
        }
    }

    fn sign_now(&self) -> Option<String> {
        self.file.as_deref().and_then(sign_of)
    }

    /// Nothing is on its way to the disk after this.
    fn finish_writing(&mut self) {
        if let (Some(writing), Some(autosave)) = (self.writing.take(), &mut self.autosave) {
            // What should have gone into his file after it is written by the one who asks.
            (self.is_failing, _) = report(writing, autosave);
        }
        self.finish_filing();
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
        self.along.take_in(path);
        if self.only_copies {
            let written = Arc::clone(store.project());
            return Ok(self.take_up(Taken { store, written, ..Taken::default() }));
        }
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
        self.finish_writing();
        self.write_to(path, project)?;
        self.remember(project)
    }

    /// Everything is on the disk after this: in his file or in the app's folder. The app goes on.
    pub fn save(&mut self, store: &Store) -> Result<(), FileError> {
        self.finish_writing();
        // His own file may be on a disk that is gone, or full: the work is then still in the app's folder.
        let in_file = self.put_in_file(store.project());
        if let Err(why) = &in_file {
            log::error!("the project file could not be written: {why}");
        }
        let kept = self.remember(store.project());
        let is_safe = match self.file {
            Some(_) => matches!(in_file, Ok(InFile::Yes(_))),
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
        self.finish_writing();
        if let Some(file) = self.file.clone() {
            match self.put_in_file(project) {
                Ok(InFile::Yes(_)) => return Ok(()),
                Ok(InFile::ChangedElsewhere) => {
                    self.along.save(project, Some(&file), &free(&file))?;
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
        let folder = self.unsaved();
        fs::create_dir_all(&folder)?;
        let named = self.file.as_deref().and_then(Path::file_stem).map(|n| n.to_string_lossy().into_owned());
        let name = named.or_else(|| project.comps().next().map(|c| app_labels::name(&c.name, None)));
        let name = as_file_name(&name.unwrap_or_else(|| "project".to_owned()));
        let file = free(&folder.join(format!("{name}.{EXTENSION}")));
        self.along.save(project, self.file.as_deref(), &file)
    }

    fn take_up(&mut self, taken: Taken) -> Store {
        let Taken { store, file, sign, written } = taken;
        (self.file, self.sign, self.written, self.filed) = (file, sign, written, Instant::now());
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
            coming_sign: None,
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
        // Else it could write the file again after it was taken away.
        self.finish_writing();
        self.autosave.take().map_or(Ok(()), Autosave::finish)
    }

    /// What he did goes into his file, when it has one and something is new.
    fn put_in_file(&mut self, project: &Arc<Project>) -> Result<InFile, FileError> {
        let Some(file) = self.file.clone() else { return Ok(InFile::Yes(None)) };
        let done = self.on_its_way(file, project).write()?;
        if let InFile::Yes(sign) = &done {
            (self.sign, self.written, self.filed) = (sign.clone(), Arc::clone(project), Instant::now());
        }
        Ok(done)
    }

    fn write_to(&mut self, path: PathBuf, project: &Arc<Project>) -> Result<(), FileError> {
        // The file that was there is kept as it was: without a Save he can not choose that.
        keep_earlier(&self.earlier(), &path);
        self.along.save(project, self.file.as_deref(), &path)?;
        self.sign = sign_of(&path);
        (self.file, self.written, self.filed) = (Some(path), Arc::clone(project), Instant::now());
        Ok(())
    }
}

/// Whether it is not on the disk, and will be tried again. With what should be written after it.
fn report(writing: JoinHandle<Kept>, autosave: &mut Autosave) -> (bool, Option<(ToFile, Option<String>)>) {
    let Ok(Kept { autosave: kept, then }) = writing.join() else {
        log::error!("autosave stopped in the middle");
        autosave.failed();
        return (true, None);
    };
    if let Err(why) = &kept {
        log::error!("autosave failed: {why}");
        autosave.failed();
    }
    (kept.is_err(), then)
}

fn last(folder: &Path) -> PathBuf {
    folder.join(format!("last.{EXTENSION}"))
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

/// For a copy of the app's folder: the newest of his work goes along, also what another app has open now. It does not
/// belong to his file any more, so the copy never writes there.
pub fn take_work_along(from: &Path, to: &Path) {
    let last = last(to);
    let Some(work) = newest(&last, &from.join("autosave")) else {
        let _ = fs::remove_file(last);
        return;
    };
    if let Err(why) = app_format::save_work(work.store.project(), &About::default(), &last) {
        log::error!("the work in the copy could not be set free: {why}");
        let _ = fs::remove_file(last);
    }
}

/// The work in an app's folder, also when it has not been closed. Nothing there is touched.
pub fn newest_work(folder: &Path) -> Option<Opened> {
    newest(&last(folder), &folder.join("autosave"))
}

fn newest(last: &Path, autosaves: &Path) -> Option<Opened> {
    let open = |file: PathBuf| match app_format::open(&file) {
        Ok(work) => Some(work),
        Err(why) => {
            log::error!("{} does not come along: {why}", file.display());
            None
        }
    };
    let begun = fs::read_dir(autosaves).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
    let begun = begun.filter(|file| file.extension().is_some_and(|e| e == EXTENSION));
    let works = last.exists().then(|| last.to_path_buf()).into_iter().chain(begun).filter_map(open);
    works.max_by_key(|w| w.about.number)
}

#[cfg(test)]
mod tests;
