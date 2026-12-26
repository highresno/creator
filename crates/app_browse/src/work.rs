//! What he does with files on the disk, one thing after the other on a thread of its own. Nothing is ever written over,
//! and what he deletes goes into the bin.

use crate::names::{file_name, free};
use crate::{Trouble, Wake, below, same};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// With this name, or with a number after it when that is taken.
    NewFolder {
        within: PathBuf,
        name: String,
    },
    Rename {
        path: PathBuf,
        name: String,
    },
    Move {
        paths: Vec<PathBuf>,
        to: PathBuf,
    },
    Bin(Vec<PathBuf>),
    Back(Undo),
}

/// What was moved or given a name, to put it back: where each is now, and where it was.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Undo(Vec<(PathBuf, PathBuf)>);

impl Undo {
    /// Where all of it is now.
    pub fn now(&self) -> Vec<PathBuf> {
        self.0.iter().map(|(now, _)| now.clone()).collect()
    }
}

/// What came of it. Some of it may be done although there was trouble.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Done {
    /// From where, to where.
    pub moves: Vec<(PathBuf, PathBuf)>,
    /// The folder that was made.
    pub made: Option<PathBuf>,
    /// These went into the bin.
    pub gone: Vec<PathBuf>,
    /// The first that went wrong, and with what.
    pub trouble: Option<(PathBuf, Trouble)>,
    /// It was putting something back.
    pub is_undo: bool,
}

impl Done {
    /// How to put back what was moved. `None` when nothing was, or when this was putting something back.
    pub fn undo(&self) -> Option<Undo> {
        let back = || Undo(self.moves.iter().rev().map(|(from, to)| (to.clone(), from.clone())).collect());
        (!self.is_undo && !self.moves.is_empty()).then(back)
    }
}

/// While another program lets go of a file.
const PATIENCE: Duration = Duration::from_millis(2500);
const PART: usize = 4 << 20;

/// How far a move to another drive has come.
#[derive(Default)]
struct Going {
    stopped: AtomicBool,
    done: AtomicU64,
    all: AtomicU64,
}

pub struct Worker {
    jobs: Sender<Job>,
    answers: Receiver<Done>,
    going: Arc<Going>,
    /// So many are not done.
    waiting: usize,
}

impl Worker {
    pub fn start(wake: Wake) -> Self {
        let ((jobs, todo), (send, answers)) = (channel(), channel());
        let going = Arc::<Going>::default();
        let own = Arc::clone(&going);
        std::thread::spawn(move || {
            for job in todo {
                let done = own.run(job);
                own.all.store(0, Ordering::Relaxed);
                if send.send(done).is_err() {
                    return;
                }
                wake();
            }
        });
        Self { jobs, answers, going, waiting: 0 }
    }

    pub fn ask(&mut self, job: Job) {
        self.going.stopped.store(false, Ordering::Relaxed);
        if self.jobs.send(job).is_ok() {
            self.waiting += 1;
        }
    }

    pub fn take(&mut self) -> Option<Done> {
        let done = self.answers.try_recv().ok()?;
        self.waiting = self.waiting.saturating_sub(1);
        Some(done)
    }

    pub fn is_busy(&self) -> bool {
        self.waiting > 0
    }

    /// 0 to 1 while something goes to another drive, which takes its time.
    pub fn progress(&self) -> Option<f32> {
        let all = self.going.all.load(Ordering::Relaxed);
        (all > 0).then(|| (self.going.done.load(Ordering::Relaxed) as f64 / all as f64).min(1.0) as f32)
    }

    /// What is on its way to another drive stays where it was.
    pub fn stop(&self) {
        self.going.stopped.store(true, Ordering::Relaxed);
    }
}

impl Going {
    fn run(&self, job: Job) -> Done {
        let mut done = Done::default();
        match job {
            Job::NewFolder { within, name } => {
                let path = free(&within.join(name));
                match fs::create_dir(&path) {
                    Ok(()) => done.made = Some(path),
                    Err(why) => done.trouble = Some((path, Trouble::of(&why))),
                }
            }
            Job::Rename { path, name } => {
                let to = path.with_file_name(name);
                self.one(&mut done, path, to);
            }
            Job::Move { paths, to } => {
                for path in paths.into_iter().filter(|p| p.parent().is_none_or(|within| !same(within, &to))) {
                    let there = to.join(file_name(&path));
                    self.one(&mut done, path, there);
                }
            }
            Job::Back(Undo(moves)) => {
                done.is_undo = true;
                moves.into_iter().for_each(|(from, to)| self.one(&mut done, from, to));
            }
            Job::Bin(paths) => {
                for path in paths {
                    if fs::symlink_metadata(&path).is_err() {
                        done.trouble = done.trouble.or(Some((path, Trouble::Gone)));
                        continue;
                    }
                    let binned = patiently(|| trash::delete(&path).map_err(|why| Trouble::of_bin(&why)));
                    match binned {
                        Ok(()) => done.gone.push(path),
                        Err(why) => done.trouble = done.trouble.or(Some((path, why))),
                    }
                }
            }
        }
        if let Some((path, why)) = &done.trouble {
            log::warn!("{}: {}", path.display(), why.code());
        }
        done
    }

    fn one(&self, done: &mut Done, from: PathBuf, to: PathBuf) {
        if from == to {
            return;
        }
        match self.put(&from, &to) {
            Ok(()) => done.moves.push((from, to)),
            Err(why) => done.trouble = done.trouble.take().or(Some((from, why))),
        }
    }

    fn put(&self, from: &Path, to: &Path) -> Result<(), Trouble> {
        // Only other letters, large instead of small: Windows says that the new name is there already.
        let is_same = same(from, to);
        if below(to, from) && !is_same {
            return Err(Trouble::IntoItself);
        }
        if fs::symlink_metadata(from).is_err() {
            return Err(Trouble::Gone);
        }
        let renamed = patiently(|| {
            // Each time: the system would put it in the place of what came there meanwhile.
            if !is_same && fs::symlink_metadata(to).is_ok() {
                return Err(Trouble::Taken);
            }
            match fs::rename(from, to) {
                Ok(()) => Ok(true),
                Err(why) if why.kind() == std::io::ErrorKind::CrossesDevices => Ok(false),
                Err(why) => Err(Trouble::of(&why)),
            }
        })?;
        if renamed { Ok(()) } else { self.to_other_drive(from, to) }
    }

    /// First a whole copy under another name, then its right name, and only then the old one goes.
    fn to_other_drive(&self, from: &Path, to: &Path) -> Result<(), Trouble> {
        self.done.store(0, Ordering::Relaxed);
        self.all.store(size_of(from).map_err(|why| Trouble::of(&why))?.max(1), Ordering::Relaxed);
        let part = free(&to.with_file_name(format!("{}.part", file_name(to))));
        let copied = self.copy(from, &part).and_then(|()| {
            if fs::symlink_metadata(to).is_ok() {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            // Another program wrote there meanwhile: what is new would be lost.
            if size_of(from)? != self.done.load(Ordering::Relaxed) {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            fs::rename(&part, to)
        });
        if let Err(why) = copied {
            remove(&part).unwrap_or_else(|why| log::error!("{} is left behind: {why}", part.display()));
            return Err(Trouble::of(&why));
        }
        // It is whole at its new place whatever happens now, so that is where it is.
        if let Err(why) = patiently(|| remove(from).map_err(|why| Trouble::of(&why))) {
            log::error!("{} was copied, and could not be taken away: {}", from.display(), why.code());
        }
        Ok(())
    }

    fn copy(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        let about = fs::symlink_metadata(from)?;
        if about.is_symlink() {
            return Err(std::io::ErrorKind::Unsupported.into());
        }
        if about.is_dir() {
            fs::create_dir(to)?;
            for entry in fs::read_dir(from)? {
                let entry = entry?;
                self.copy(&entry.path(), &to.join(entry.file_name()))?;
            }
            return Ok(());
        }
        let (mut source, mut copy) = (File::open(from)?, File::create_new(to)?);
        let (mut room, mut bytes) = (vec![0; PART], 0);
        loop {
            if self.stopped.load(Ordering::Relaxed) {
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            let read = source.read(&mut room)?;
            if read == 0 {
                break;
            }
            copy.write_all(room.get(..read).unwrap_or_default())?;
            bytes += read as u64;
            self.done.fetch_add(read as u64, Ordering::Relaxed);
        }
        if bytes != source.metadata()?.len() {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        if let Ok(changed) = about.modified() {
            copy.set_modified(changed)?;
        }
        copy.sync_all()?;
        fs::set_permissions(to, about.permissions())
    }
}

fn size_of(path: &Path) -> std::io::Result<u64> {
    let about = fs::symlink_metadata(path)?;
    if !about.is_dir() {
        return Ok(about.len());
    }
    fs::read_dir(path)?.map(|entry| size_of(&entry?.path())).sum()
}

fn remove(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(about) if about.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(why) => Err(why),
    }
}

/// Tries again for a while when a program has it open: this one may be about to let go of it.
fn patiently<T>(mut what: impl FnMut() -> Result<T, Trouble>) -> Result<T, Trouble> {
    let began = Instant::now();
    loop {
        match what() {
            // Windows says that he may not, when something in a folder is open.
            Err(Trouble::InUse) if began.elapsed() < PATIENCE => {}
            Err(Trouble::NotAllowed) if cfg!(windows) && began.elapsed() < PATIENCE => {}
            done => return done,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("app_browse_{name}_{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn run(job: Job) -> Done {
        let mut worker = Worker::start(Arc::new(|| {}));
        worker.ask(job);
        loop {
            if let Some(done) = worker.take() {
                assert!(!worker.is_busy());
                return done;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_name_that_is_taken_is_left_alone() {
        let folder = folder("taken");
        for name in ["a.mov", "b.mov"] {
            fs::write(folder.join(name), name).unwrap();
        }
        let done = run(Job::Rename { path: folder.join("a.mov"), name: "b.mov".to_owned() });
        assert_eq!((done.moves.len(), done.trouble), (0, Some((folder.join("a.mov"), Trouble::Taken))));
        assert_eq!(fs::read_to_string(folder.join("b.mov")).unwrap(), "b.mov");
        let done = run(Job::Rename { path: folder.join("a.mov"), name: "A.mov".to_owned() });
        assert_eq!(done.moves, [(folder.join("a.mov"), folder.join("A.mov"))], "large letters instead of small");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn several_are_moved_and_put_back() {
        let folder = folder("moved");
        let to = folder.join("clips");
        fs::create_dir(&to).unwrap();
        let paths = ["a.mov", "b.mov", "c.mov"].map(|n| folder.join(n));
        paths.iter().for_each(|p| fs::write(p, "x").unwrap());
        fs::write(to.join("b.mov"), "another").unwrap();
        let done = run(Job::Move { paths: paths.to_vec(), to: to.clone() });
        assert_eq!(done.moves.len(), 2, "the others go although one name is taken");
        assert_eq!(done.trouble, Some((paths[1].clone(), Trouble::Taken)));
        assert_eq!(fs::read_to_string(to.join("b.mov")).unwrap(), "another");
        let back = run(Job::Back(done.undo().unwrap()));
        assert!(paths.iter().all(|p| p.is_file()) && back.undo().is_none());
        let done = run(Job::Move { paths: vec![to.clone()], to: to.join("deeper") });
        assert_eq!(done.trouble, Some((to, Trouble::IntoItself)));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn to_another_drive_it_is_copied_whole_before_the_old_one_goes() {
        let folder = folder("drive");
        let (from, to) = (folder.join("clips"), folder.join("there"));
        fs::create_dir_all(from.join("day")).unwrap();
        fs::write(from.join("day/a.mov"), vec![7; PART + 5]).unwrap();
        let going = Going::default();
        going.stopped.store(true, Ordering::Relaxed);
        assert_eq!(going.to_other_drive(&from, &to), Err(Trouble::Stopped));
        assert!(from.join("day/a.mov").is_file() && fs::read_dir(&folder).unwrap().count() == 1, "nothing is left");
        going.stopped.store(false, Ordering::Relaxed);
        going.to_other_drive(&from, &to).unwrap();
        assert!(!from.exists() && fs::read(to.join("day/a.mov")).unwrap() == vec![7; PART + 5]);
        assert_eq!(going.done.load(Ordering::Relaxed), going.all.load(Ordering::Relaxed));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_new_folder_gets_the_lowest_free_number_and_goes_into_the_bin() {
        let folder = folder("new");
        let new = || run(Job::NewFolder { within: folder.clone(), name: "New folder".to_owned() }).made.unwrap();
        assert_eq!([new(), new()], [folder.join("New folder"), folder.join("New folder 2")]);
        let done = run(Job::Bin(vec![folder.join("New folder"), folder.join("gone")]));
        assert_eq!(done.gone, [folder.join("New folder")]);
        assert_eq!(done.trouble, Some((folder.join("gone"), Trouble::Gone)));
        assert!(!folder.join("New folder").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn it_waits_for_a_file_that_is_open_for_a_moment() {
        let folder = folder("open");
        let path = folder.join("a.mov");
        fs::write(&path, "x").unwrap();
        let open = File::open(&path).unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            drop(open);
        });
        let done = run(Job::Rename { path, name: "b.mov".to_owned() });
        assert_eq!((done.moves.len(), done.trouble), (1, None));
        fs::remove_dir_all(&folder).unwrap();
    }
}
