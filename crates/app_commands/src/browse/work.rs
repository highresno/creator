//! What he does with files on the disk, and how the open project follows along.

use super::{Browse, Question, without_ending};
use crate::App;
use app_browse::names::{file_name, is_allowed};
use app_browse::{Done, Job, Trouble, Undo, Wake, Worker, below, moved};
use app_media::{files_of, is_in_sequence};
use app_project::Project;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What stands at the bottom of the window after something was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Moved(usize),
    Renamed(String),
    /// Into the bin.
    Deleted(usize),
    /// The name of the file, and why.
    Trouble(String, Trouble),
}

const SAID_FOR: Duration = Duration::from_secs(8);

pub struct Work {
    wake: Wake,
    /// Its thread begins with the first thing he does.
    worker: Option<Worker>,
    said: Option<(Said, Instant)>,
    /// How to put back what he moved last.
    undo: Option<Undo>,
    /// The folder a new one is made in gets its field for the name.
    makes_folder: bool,
    /// What is being moved now.
    held: Vec<PathBuf>,
}

impl Work {
    pub(super) fn new(wake: Wake) -> Self {
        Self { wake, worker: None, said: None, undo: None, makes_folder: false, held: Vec::new() }
    }

    fn ask(&mut self, job: Job) {
        self.forget_said();
        let wake = &self.wake;
        self.worker.get_or_insert_with(|| Worker::start(wake.clone())).ask(job);
    }

    pub fn is_busy(&self) -> bool {
        self.worker.as_ref().is_some_and(Worker::is_busy)
    }

    /// While something goes to another drive.
    pub fn progress(&self) -> Option<f32> {
        self.worker.as_ref().filter(|w| w.is_busy())?.progress()
    }

    /// Nobody may have a file in these open.
    pub fn held(&self) -> &[PathBuf] {
        &self.held
    }

    pub fn stop(&self) {
        self.worker.iter().for_each(Worker::stop);
    }

    /// For a while after it was done.
    pub fn said(&self) -> Option<&Said> {
        self.said.as_ref().filter(|(_, at)| at.elapsed() < SAID_FOR).map(|(said, _)| said)
    }

    pub fn can_undo(&self) -> bool {
        self.undo.is_some() && self.said().is_some() && !self.is_busy()
    }

    pub(super) fn forget_said(&mut self) {
        (self.said, self.undo) = (None, None);
    }
}

impl App {
    /// Each frame. Gives what was moved on the disk since the last time, for the file the project itself is in.
    pub fn look_after_browse(&mut self) -> Vec<(PathBuf, PathBuf)> {
        self.browse.take();
        let mut moves = Vec::new();
        while let Some(done) = self.browse.work.worker.as_mut().and_then(Worker::take) {
            moves.extend(done.moves.iter().cloned());
            self.take_done(done);
        }
        moves
    }

    fn take_done(&mut self, done: Done) {
        if !self.browse.work.is_busy() {
            self.files.release();
            self.browse.work.held.clear();
        }
        self.follow(&done.moves);
        let work = &mut self.browse.work;
        let about = |path: &Path| file_name(path);
        let said = match (&done.trouble, done.moves.as_slice(), done.gone.len()) {
            (Some((path, why)), ..) => Some(Said::Trouble(about(path), *why)),
            (None, [(from, to)], _) if from.parent() == to.parent() => Some(Said::Renamed(about(to))),
            (None, [], 0) => None,
            (None, [], gone) => Some(Said::Deleted(gone)),
            (None, moves, _) => Some(Said::Moved(moves.len())),
        };
        work.said = said.map(|said| (said, Instant::now()));
        work.undo = done.undo();
        let made = done.made.filter(|_| std::mem::take(&mut work.makes_folder));
        if let Some(open) = &mut self.browse.open {
            // What was picked is still picked, under its new name.
            let there = |path: &PathBuf| moved(path, &done.moves).unwrap_or_else(|| path.clone());
            open.picked = open.picked.iter().map(there).collect();
            open.at = open.at.as_ref().map(there);
            if let Some(there) = moved(&open.folder, &done.moves) {
                open.folder = there;
            }
            for folder in open.back.iter_mut().chain(&mut open.forward) {
                *folder = there(folder);
            }
        }
        if let Some(made) = made {
            self.browse.show(&made);
            self.browse.open.iter_mut().for_each(|open| open.rename = Some(made.clone()));
        }
        self.browse.look_again();
    }

    /// Everything that knows where a file is finds it at its new place.
    fn follow(&mut self, moves: &[(PathBuf, PathBuf)]) {
        if moves.is_empty() {
            return;
        }
        self.store.files_moved(|path| place_of_media(path, moves));
        self.library.files_moved(|path| place_of_media(path, moves));
        self.browse.kept.follow(moves);
        let export = &mut self.export;
        let films = export.choice.folder.iter_mut().chain([&mut export.path]);
        for path in films.chain(&mut self.shelf.font_files) {
            if let Some(there) = moved(path, moves) {
                *path = there;
            }
        }
        moves.iter().for_each(|(from, _)| self.files.forget(from));
    }

    /// Closes what is open of these, or Windows would not move them.
    fn let_go_of(&mut self, paths: &[PathBuf]) {
        self.files.hold(paths);
        self.browse.work.held.extend_from_slice(paths);
        let project = self.store.project();
        for item in project.media().filter(|m| paths.iter().any(|p| below(Path::new(&m.path), p))) {
            self.files.forget(Path::new(&item.path));
        }
    }

    /// `false` = a film is being made with some of it, and would break. He is told.
    fn may_touch(&mut self, paths: &[PathBuf]) -> bool {
        let is_made = |app: &Self| {
            let window = app.export.is_working().then(|| app.store.project());
            let films = app.films.all().iter().filter(|f| f.progress.is_working()).map(|f| &f.project);
            films.chain(window).any(|project| used_in(project, paths) > 0)
        };
        let Some(first) = paths.first().filter(|_| is_made(self)) else { return true };
        self.say(Said::Trouble(file_name(first), Trouble::InFilm));
        false
    }

    fn say(&mut self, said: Said) {
        self.browse.work.forget_said();
        self.browse.work.said = Some((said, Instant::now()));
    }

    pub fn new_folder(&mut self) {
        let Some(open) = &self.browse.open else { return };
        let (within, name) = (open.folder().to_path_buf(), app_labels::text("browse.new_folder").to_owned());
        self.browse.work.ask(Job::NewFolder { within, name });
        self.browse.work.makes_folder = true;
    }

    /// `name` without the ending of a file: that stays.
    pub fn rename_file(&mut self, path: &Path, name: &str) {
        let item = self.browse.reader.items.iter().find(|i| i.path == path);
        let ending = item.filter(|i| !i.is_folder).and_then(|_| path.extension()).map(|e| e.to_string_lossy());
        let typed = name.trim();
        let whole = |ending: &str| format!("{}.{ending}", without_ending(typed, ending));
        let name = ending.map_or_else(|| typed.to_owned(), |ending| whole(&ending));
        let there = path.with_file_name(&name);
        if typed.is_empty() || there == path {
            return;
        }
        let is_other = file_name(path).to_lowercase() != name.to_lowercase();
        let trouble = match () {
            () if !is_allowed(&name) => Some(Trouble::BadName),
            () if is_other && self.browse.is_taken(&there) => Some(Trouble::Taken),
            () => None,
        };
        if let Some(why) = trouble {
            return self.say(Said::Trouble(name, why));
        }
        if !self.may_touch(&[path.to_path_buf()]) {
            return;
        }
        self.let_go_of(&[path.to_path_buf()]);
        self.browse.work.ask(Job::Rename { path: path.to_path_buf(), name });
    }

    pub fn move_files_to(&mut self, paths: Vec<PathBuf>, to: PathBuf) {
        if !self.may_touch(&paths) {
            return;
        }
        self.let_go_of(&paths);
        self.browse.work.ask(Job::Move { paths, to });
    }

    pub fn undo_files(&mut self) {
        if let Some(undo) = self.browse.work.undo.take()
            && self.may_touch(&undo.now())
        {
            self.let_go_of(&undo.now());
            self.browse.work.ask(Job::Back(undo));
        }
    }

    /// Into the bin. He is asked first when the open project uses any of it.
    pub fn delete_picked_files(&mut self) {
        let paths: Vec<_> = self.browse.picked().iter().map(|i| i.path.clone()).collect();
        if paths.is_empty() || !self.may_touch(&paths) {
            return;
        }
        let used = used_in(self.store.project(), &paths);
        let is_open = self.browse.project_file.as_ref().is_some_and(|file| paths.iter().any(|p| below(file, p)));
        if used == 0 && !is_open {
            return self.delete_files(paths);
        }
        self.browse.open.iter_mut().for_each(|open| open.asks = Some(Question { paths: paths.clone(), used, is_open }));
    }

    /// He has said yes.
    pub fn delete_files(&mut self, paths: Vec<PathBuf>) {
        self.browse.open.iter_mut().for_each(|open| open.asks = None);
        if !self.may_touch(&paths) {
            return;
        }
        self.let_go_of(&paths);
        self.browse.work.ask(Job::Bin(paths));
    }

    /// Pins folders in the project, or lets go of them. A step he can take back.
    pub fn pin_in_project(&mut self, folders: &[PathBuf], on: bool) -> Result<(), app_project::EditError> {
        let folders: Vec<_> = folders.iter().map(|f| f.display().to_string()).collect();
        let name = if on { "project.pin_folder" } else { "project.unpin_folder" };
        self.store.edit(name, self.place(), |e| {
            e.pin_folders(&folders, on);
            Ok(())
        })
    }

    pub fn pin_everywhere(&mut self, folders: &[PathBuf], on: bool) {
        let pins = &mut self.browse.kept.pins;
        pins.retain(|pin| on || !folders.contains(pin));
        for folder in folders.iter().filter(|_| on) {
            if !pins.contains(folder) {
                pins.push(folder.clone());
            }
        }
    }

    /// Where the window opens when he has not been anywhere for this yet, and what a project without a name is called:
    /// the folder around the one its files are in.
    pub fn home_of_project(&self) -> Option<PathBuf> {
        let first = self.store.project().media().map(|m| PathBuf::from(&m.path)).find(|p| p.is_absolute())?;
        let folder = first.parent()?;
        let around = folder.parent().filter(|f| f.parent().is_some());
        Some(around.unwrap_or(folder).to_path_buf())
    }
}

/// How many files of the project are among these, in folders too.
fn used_in(project: &Project, paths: &[PathBuf]) -> usize {
    let is_used = |media: &Path| paths.iter().any(|p| below(media, p) || is_in_sequence(p, media));
    project.media().filter(|m| is_used(Path::new(&m.path))).count()
}

/// Where a file of the project is now. A row of numbered pictures has gone when all there were have, to one place.
pub(super) fn place_of_media(path: &str, moves: &[(PathBuf, PathBuf)]) -> Option<String> {
    let path = Path::new(path);
    moved(path, moves).or_else(|| place_of_pictures(path, moves)).map(|p| p.display().to_string())
}

fn place_of_pictures(path: &Path, moves: &[(PathBuf, PathBuf)]) -> Option<PathBuf> {
    let gone: HashMap<&Path, &Path> = moves.iter().map(|(from, to)| (from.as_path(), to.as_path())).collect();
    if !moves.iter().any(|(from, _)| is_in_sequence(from, path)) {
        return None;
    }
    let mut folder = None;
    for picture in files_of(path) {
        match gone.get(picture.as_path()) {
            Some(to) if to.file_name() != picture.file_name() || folder.is_some_and(|f| Some(f) != to.parent()) => {
                return None;
            }
            Some(to) => folder = to.parent(),
            // There may be holes in the row, but this one is still where it was.
            None if picture.exists() => return None,
            None => {}
        }
    }
    folder.map(|folder| folder.join(file_name(path)))
}

impl Browse {
    /// What is on its way to another drive is not lost when the app closes, but it does not get there either.
    pub fn is_moving_files(&self) -> bool {
        self.work.is_busy()
    }
}
