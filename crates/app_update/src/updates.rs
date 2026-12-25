use crate::builds::{Build, Channel, Note};
use crate::fetch::{self, FetchFault};
use crate::state::{Entry, State};
use crate::{own_build, place};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where the builds are: a folder for each channel, with `build.json` and the program.
const BUILDS: &str = "https://github.com/highresno/creator/releases/download";
const EVERY_EXPERIMENTAL: Duration = Duration::from_secs(60);
const EVERY_STABLE: Duration = Duration::from_secs(6 * 3600);

/// What the app is doing about an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Idle,
    Downloading {
        done: u64,
        all: u64,
    },
    Verifying,
    /// Ready: the window saves everything, calls [`Updates::hand_over`] and closes.
    Restarting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    Offline,
    /// The file that came is not the one that was built.
    Damaged,
    /// It could not be written beside the program.
    Disk,
    /// This one did not come up, so the old one is back.
    WentBack(String),
}

/// All there is to show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Look {
    /// `None` = a program that was not built to be handed out. It does not update itself.
    pub installed: Option<(Channel, String)>,
    /// The channel he looks at.
    pub channel: Channel,
    pub automatic: bool,
    pub checking: bool,
    /// Seconds since 1970, when the net last answered.
    pub checked: Option<u64>,
    /// The newest build of `channel`, when it is known.
    pub newest: Option<Build>,
    pub step: Step,
    pub fault: Option<Fault>,
    pub history: Vec<Entry>,
    pub bad: Vec<String>,
    /// This is the first time this version runs.
    pub is_first_time: bool,
}

impl Look {
    /// What can be put in place now: a newer build, or the other channel.
    pub fn next(&self) -> Option<&Build> {
        let (_, commit) = self.installed.as_ref()?;
        self.newest.as_ref().filter(|b| b.commit != *commit)
    }

    pub fn is_switch(&self) -> bool {
        self.installed.as_ref().is_some_and(|(channel, _)| *channel != self.channel)
    }

    /// The changes in [`Look::next`], the newest first.
    pub fn new_notes(&self) -> &[Note] {
        let Some((_, commit)) = &self.installed else { return &[] };
        self.next().map_or(&[], |b| b.since(commit))
    }

    /// It is taken without asking, when he has said so: never another channel, never one that has crashed.
    pub fn may_come_by_itself(&self) -> bool {
        self.automatic && !self.is_switch() && self.next().is_some_and(|b| !self.bad.contains(&b.commit))
    }
}

enum Ask {
    Check,
    Channel(Channel),
    Automatic(bool),
    Update,
    Dismiss,
}

/// The one updater of the app. Everything slow happens on a thread of its own.
#[derive(Default)]
pub struct Updates {
    look: Arc<Mutex<Look>>,
    canceled: Arc<AtomicBool>,
    asks: Option<Sender<Ask>>,
    program: PathBuf,
}

type Wake = Box<dyn Fn() + Send>;

/// Nobody writes to a download that has stood still for so long.
const PART_IS_OLD: Duration = Duration::from_secs(3600);

impl Updates {
    /// `wake` = something new can be seen.
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let (Some((channel, commit)), Ok(program)) = (own_build(), std::env::current_exe()) else {
            return Self::default();
        };
        Self::start_with(BUILDS, (channel, commit), program, Box::new(wake))
    }

    fn start_with(builds: &str, installed: (Channel, &str), program: PathBuf, wake: Wake) -> Self {
        let folder = place::folder_of(&program);
        if let Err(why) = std::fs::create_dir_all(&folder) {
            log::error!("no room for updates beside the program: {why}");
        }
        remove_old_parts(&folder);
        let mut state = State::read(&folder);
        let look = Look {
            installed: Some((installed.0, installed.1.to_owned())),
            channel: state.channel.unwrap_or(installed.0),
            automatic: state.automatic,
            fault: std::mem::take(&mut state.not_placed)
                .then_some(Fault::Disk)
                .or(state.went_back.take().map(Fault::WentBack)),
            history: state.history.clone(),
            bad: state.bad.clone(),
            is_first_time: state.coming.as_ref().is_some_and(|c| c.commit == installed.1),
            ..Look::default()
        };
        state.write(&folder);
        let (asks, asked) = channel();
        let updates = Self { look: Arc::new(Mutex::new(look)), asks: Some(asks), program, ..Self::default() };
        let worker = Worker {
            look: updates.look.clone(),
            canceled: updates.canceled.clone(),
            builds: builds.to_owned(),
            folder,
            wake,
        };
        std::thread::spawn(move || worker.run(&asked));
        updates
    }

    /// Shows this and does nothing, to look at in tests.
    pub fn only_showing(look: Look) -> Self {
        Self { look: Arc::new(Mutex::new(look)), ..Self::default() }
    }

    /// What to show now.
    pub fn look(&self) -> Look {
        lock(&self.look).clone()
    }

    fn ask(&self, ask: Ask) {
        if let Some(asks) = &self.asks {
            let _ = asks.send(ask);
        }
    }

    pub fn check(&self) {
        self.ask(Ask::Check);
    }

    /// Only what he looks at. Nothing changes before he says so.
    pub fn choose(&self, channel: Channel) {
        self.ask(Ask::Channel(channel));
    }

    pub fn set_automatic(&self, on: bool) {
        self.ask(Ask::Automatic(on));
    }

    pub fn update(&self) {
        self.canceled.store(false, Ordering::Relaxed);
        self.ask(Ask::Update);
    }

    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Relaxed);
    }

    pub fn dismiss(&self) {
        self.ask(Ask::Dismiss);
    }

    /// When the step is `Restarting` but the work could not be saved: everything goes on as before.
    pub fn stay(&self) {
        let mut look = lock(&self.look);
        (look.step, look.fault) = (Step::Idle, Some(Fault::Disk));
    }

    /// When the step is `Restarting` and all is saved. The app closes when this is `true`.
    pub fn hand_over(&self) -> bool {
        let done = place::hand_over(&self.program);
        if let Err(why) = &done {
            log::error!("the update could not be put in place: {why}");
            self.stay();
        }
        done.is_ok()
    }
}

fn lock(look: &Mutex<Look>) -> MutexGuard<'_, Look> {
    look.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Worker {
    look: Arc<Mutex<Look>>,
    canceled: Arc<AtomicBool>,
    builds: String,
    folder: PathBuf,
    wake: Wake,
}

impl Worker {
    fn run(&self, asks: &Receiver<Ask>) {
        self.check();
        loop {
            let every = match lock(&self.look).channel {
                Channel::Experimental => EVERY_EXPERIMENTAL,
                Channel::Stable => EVERY_STABLE,
            };
            match asks.recv_timeout(every) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => _ = self.check(),
                Ok(Ask::Check) => {
                    if !self.check() {
                        self.change(|l| l.fault = Some(Fault::Offline));
                    }
                }
                Ok(Ask::Channel(channel)) => {
                    self.change(|l| (l.channel, l.newest, l.checked) = (channel, None, None));
                    self.keep();
                    self.check();
                }
                Ok(Ask::Automatic(on)) => {
                    self.change(|l| l.automatic = on);
                    self.keep();
                }
                Ok(Ask::Dismiss) => self.change(|l| l.fault = None),
                // He pressed twice: the one that has come must not be written over.
                Ok(Ask::Update) if lock(&self.look).step != Step::Idle => {}
                Ok(Ask::Update) => {
                    let fault = match self.fetch() {
                        Ok(()) | Err(None) => None,
                        Err(fault) => fault,
                    };
                    self.change(|l| {
                        if l.step != Step::Restarting {
                            l.step = Step::Idle;
                        }
                        l.fault = fault;
                    });
                }
            }
        }
    }

    fn change(&self, how: impl FnOnce(&mut Look)) {
        how(&mut lock(&self.look));
        (self.wake)();
    }

    fn keep(&self) {
        let (channel, automatic) = {
            let look = lock(&self.look);
            (look.channel, look.automatic)
        };
        State { channel: Some(channel), automatic, ..State::read(&self.folder) }.write(&self.folder);
    }

    fn url(&self, channel: Channel, file: &str) -> String {
        format!("{}/build-{}/{file}", self.builds, channel.code())
    }

    /// `false` = the net did not answer.
    fn check(&self) -> bool {
        let channel = lock(&self.look).channel;
        self.change(|l| l.checking = true);
        let found = match fetch::text(&self.url(channel, "build.json")) {
            Ok(text) => Some(Build::read(&text)),
            Err(FetchFault::NotThere) => Some(None),
            Err(_) => None,
        };
        let answered = found.is_some();
        self.change(|l| {
            l.checking = false;
            if let Some(build) = found {
                (l.newest, l.checked) = (build, Some(now()));
            }
        });
        answered
    }

    /// The program beside the one that runs. Nothing else is touched. `Err(None)` = he canceled.
    fn fetch(&self) -> Result<(), Option<Fault>> {
        let (channel, build, words) = {
            let look = lock(&self.look);
            let words = look.new_notes().iter().map(|n| n.words.clone()).collect();
            (look.channel, look.next().cloned(), words)
        };
        let Some(build) = build else { return Ok(()) };
        let next = place::waiting(&self.folder);
        self.change(|l| (l.step, l.fault) = (Step::Downloading { done: 0, all: build.bytes }, None));
        // Under a name of its own: a download that was left behind can never change one that is checked.
        let part = next.with_extension(format!("{}.part", std::process::id()));
        let came = fetch::file(&self.url(channel, &build.file), &part, |done| {
            self.change(|l| l.step = Step::Downloading { done, all: build.bytes });
            !self.canceled.load(Ordering::Relaxed)
        });
        // Whatever stops it from here, half a program is not left behind.
        let part = Part(part);
        came.map_err(|why| (why != FetchFault::Canceled).then_some(Fault::Offline))?;
        self.change(|l| l.step = Step::Verifying);
        let sum = fetch::sha256(&part.0).map_err(|_| Some(Fault::Disk))?;
        if !sum.eq_ignore_ascii_case(&build.sha256) {
            log::error!("the update has the sum {sum}, not {}", build.sha256);
            return Err(Some(Fault::Damaged));
        }
        std::fs::rename(&part.0, &next).map_err(|_| Some(Fault::Disk))?;
        make_runnable(&next);
        let coming = Entry { commit: build.commit.clone(), channel, at: now(), words };
        State { coming: Some(coming), ..State::read(&self.folder) }.write(&self.folder);
        self.change(|l| l.step = Step::Restarting);
        Ok(())
    }
}

/// A download that is not whole yet. It goes away with this, unless it has been given its real name.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Those that were left when the app or the PC was shut down in the middle of one. One that was written to a moment ago
/// may belong to another app that is fetching now.
fn remove_old_parts(folder: &Path) {
    let is_old = |file: &std::fs::DirEntry| {
        let changed = file.metadata().and_then(|m| m.modified()).ok();
        changed.and_then(|at| at.elapsed().ok()).is_some_and(|age| age >= PART_IS_OLD)
    };
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if file.path().extension().is_some_and(|e| e == "part") && is_old(&file) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// Windows runs anything that ends in `.exe`.
fn make_runnable(program: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = program;
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Scene {
        folder: PathBuf,
        updates: Updates,
    }

    impl Scene {
        /// The net is a folder here.
        fn new(name: &str, sum: Option<&str>) -> Self {
            let folder = std::env::temp_dir().join(format!("app_updates_{name}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            let (net, own) = (folder.join("net/build-experimental"), folder.join("own"));
            [&net, &own].into_iter().for_each(|f| fs::create_dir_all(f).unwrap());
            fs::write(net.join("new.exe"), "the new program").unwrap();
            fs::write(own.join("app.exe"), "the old program").unwrap();
            let sum = sum.map_or_else(|| fetch::sha256(&net.join("new.exe")).unwrap(), str::to_owned);
            let notes = ["c2", "c1"].map(|c| Note { commit: c.into(), words: c.into(), made: 1 }).to_vec();
            let build = Build { commit: "c2".into(), file: "new.exe".into(), bytes: 15, sha256: sum, notes };
            fs::write(net.join("build.json"), serde_json::to_string(&build).unwrap()).unwrap();
            let builds = format!("file://{}", folder.join("net").display()).replace('\\', "/");
            let installed = (Channel::Experimental, "c1");
            let updates = Updates::start_with(&builds, installed, own.join("app.exe"), Box::new(|| {}));
            Self { folder, updates }
        }

        fn until(&self, there: impl Fn(&Look) -> bool) -> Look {
            for _ in 0..500 {
                let look = self.updates.look();
                if there(&look) {
                    return look;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("it does not get there: {:?}", self.updates.look());
        }
    }

    impl Drop for Scene {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    #[cfg_attr(windows, ignore = "a path as an address is written in another way there")]
    fn a_new_build_is_found_fetched_and_checked() {
        let scene = Scene::new("good", None);
        let look = scene.until(|l| l.checked.is_some() && !l.checking);
        assert_eq!(look.new_notes().len(), 1);
        assert!(!look.is_switch() && !look.may_come_by_itself());
        scene.updates.set_automatic(true);
        scene.until(Look::may_come_by_itself);
        scene.updates.update();
        scene.until(|l| l.step == Step::Restarting);
        let own = scene.folder.join("own");
        assert_eq!(fs::read_to_string(own.join("updates/next.exe")).unwrap(), "the new program");
        assert_eq!(fs::read_to_string(own.join("app.exe")).unwrap(), "the old program", "not before the app is closed");
        let state = State::read(&own.join("updates"));
        assert!(state.automatic && state.coming.is_some_and(|c| c.commit == "c2" && c.words == ["c2"]));
    }

    #[test]
    #[cfg_attr(windows, ignore = "a path as an address is written in another way there")]
    fn a_damaged_file_is_never_put_in_place() {
        let scene = Scene::new("damaged", Some("00"));
        scene.until(|l| l.next().is_some());
        scene.updates.update();
        let look = scene.until(|l| l.fault.is_some());
        assert_eq!((look.fault, look.step), (Some(Fault::Damaged), Step::Idle));
        assert_eq!(parts(&scene.folder), 0, "nothing of it is left");
        scene.updates.dismiss();
        scene.until(|l| l.fault.is_none());
    }

    #[test]
    #[cfg_attr(windows, ignore = "a path as an address is written in another way there")]
    fn a_channel_without_builds_has_nothing_to_offer() {
        let scene = Scene::new("empty", None);
        scene.until(|l| l.next().is_some());
        scene.updates.choose(Channel::Stable);
        let look = scene.until(|l| l.channel == Channel::Stable && l.checked.is_some() && !l.checking);
        assert!(look.next().is_none() && look.is_switch());
    }

    fn parts(folder: &Path) -> usize {
        let files = fs::read_dir(folder.join("own/updates")).unwrap().flatten();
        files.filter(|f| f.path().extension().is_some_and(|e| e == "part")).count()
    }

    #[test]
    fn only_old_halves_are_taken_away_at_the_start() {
        let folder = tempfile::tempdir().unwrap();
        let [old, new] = ["next.1.part", "next.2.part"].map(|n| folder.path().join(n));
        for (path, age) in [(&old, 7200), (&new, 5)] {
            fs::write(path, "half").unwrap();
            let time = SystemTime::now() - Duration::from_secs(age);
            fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
        }
        remove_old_parts(folder.path());
        assert!(!old.exists() && new.exists(), "another app may be fetching the new one");
    }

    #[test]
    fn one_that_crashed_does_not_come_by_itself() {
        let build = Build { commit: "c2".into(), file: "a".into(), bytes: 1, sha256: String::new(), notes: vec![] };
        let installed = Some((Channel::Experimental, "c1".to_owned()));
        let mut look = Look { installed, newest: Some(build), automatic: true, ..Look::default() };
        assert!(look.may_come_by_itself());
        look.bad.push("c2".into());
        assert!(!look.may_come_by_itself() && look.next().is_some(), "but he can choose it himself");
    }
}
