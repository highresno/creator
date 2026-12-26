use crate::builds::{Build, Channel, Note};
use crate::fetch::{self, FetchFault};
use crate::local::{BuildFault, Source};
use crate::place;
use crate::state::{Entry, State};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where the builds are: a folder for each channel, with `build.json` and the program.
const BUILDS: &str = "https://github.com/highresno/creator/releases/download";
/// When it is built here, a change is there as soon as it is pushed.
const EVERY_LOCAL: Duration = Duration::from_secs(15);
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
    /// The files of the change are laid out, to be built here.
    Fetching,
    /// `parts` = how many have been built. Those that have not changed are not counted.
    Building {
        parts: u32,
        seconds: u64,
    },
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
    /// This one could not be built here.
    NotBuilt(String),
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
    /// Where the newest one could not be built here: the newest that is built and tested, when it has something new.
    pub finished: Option<Build>,
    /// The one that is being put in place.
    pub taking: Option<Build>,
    /// The last one that could not be built here.
    pub not_built: Option<String>,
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

    /// It is taken without asking, when he has said so: never another channel, never one that has crashed or could
    /// not be built.
    pub fn may_come_by_itself(&self) -> bool {
        let is_known_bad = |b: &Build| self.bad.contains(&b.commit) || self.not_built.as_ref() == Some(&b.commit);
        self.automatic && !self.is_switch() && self.next().is_some_and(|b| !is_known_bad(b))
    }
}

enum Ask {
    Check,
    Channel(Channel),
    Automatic(bool),
    Update,
    /// The one from the net, when the newest can not be built here.
    Finished,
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

const TIME_TO_STOP: Duration = Duration::from_secs(3);

/// Nobody writes to a download that has stood still for so long.
const PART_IS_OLD: Duration = Duration::from_secs(3600);

impl Updates {
    /// `own` = the channel and commit of this program. Without them it does not update itself. `wake` = something new can
    /// be seen.
    pub fn start(own: Option<(Channel, &str)>, wake: impl Fn() + Send + 'static) -> Self {
        let (Some(own), Ok(program)) = (own, std::env::current_exe()) else { return Self::default() };
        Self::start_with(BUILDS, own, program, Box::new(wake))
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
            not_built: state.not_built.clone(),
            is_first_time: state.coming.as_ref().is_some_and(|c| c.commit == installed.1),
            ..Look::default()
        };
        state.write(&folder);
        let (asks, asked) = channel();
        let source = Source::beside(&program);
        let updates = Self { look: Arc::new(Mutex::new(look)), asks: Some(asks), program, ..Self::default() };
        let worker = Worker {
            look: updates.look.clone(),
            canceled: updates.canceled.clone(),
            builds: builds.to_owned(),
            folder,
            source,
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

    /// Takes [`Look::finished`].
    pub fn take_finished(&self) {
        self.canceled.store(false, Ordering::Relaxed);
        self.ask(Ask::Finished);
    }

    /// Opens what was said while the last one was built.
    pub fn show_log(&self) {
        let Some(source) = Source::beside(&self.program) else { return };
        let opener = if cfg!(windows) { "explorer" } else { "xdg-open" };
        if let Err(why) = std::process::Command::new(opener).arg(source.log()).spawn() {
            log::error!("the log of the build could not be shown: {why}");
        }
    }

    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Relaxed);
    }

    /// The app closes. What builds is stopped, for so long as it takes.
    pub fn close(&self) {
        self.cancel();
        let began = Instant::now();
        while matches!(self.look().step, Step::Building { .. }) && began.elapsed() < TIME_TO_STOP {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn dismiss(&self) {
        self.ask(Ask::Dismiss);
    }

    /// When the step is `Restarting` but the work could not be saved: everything goes on as before.
    pub fn stay(&self) {
        let mut look = lock(&self.look);
        (look.step, look.taking, look.fault) = (Step::Idle, None, Some(Fault::Disk));
    }

    /// When the step is `Restarting` and all is saved. The app closes when this is `true`. A copy of the files in
    /// `his_work` is made first, and comes back with this version if the new one does not come up.
    pub fn hand_over(&self, his_work: &[PathBuf]) -> bool {
        let done = place::hand_over(&self.program, his_work);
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
    /// The project, when it lies here to be built.
    source: Option<Source>,
    wake: Wake,
}

impl Worker {
    fn run(&self, asks: &Receiver<Ask>) {
        self.check();
        loop {
            let channel = lock(&self.look).channel;
            let every = match channel {
                Channel::Experimental if self.source(channel).is_some() => EVERY_LOCAL,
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
                    let (channel, build) = {
                        let look = lock(&self.look);
                        (look.channel, look.next().cloned())
                    };
                    let source = self.source(channel);
                    self.take(build, |build| match source {
                        Some(source) => self.build(source, build),
                        None => self.fetch(channel, build),
                    });
                }
                Ok(Ask::Finished) => {
                    let build = lock(&self.look).finished.clone();
                    self.take(build, |build| self.fetch(Channel::Experimental, build));
                }
            }
        }
    }

    /// Only Experimental is built here.
    fn source(&self, channel: Channel) -> Option<&Source> {
        self.source.as_ref().filter(|_| channel == Channel::Experimental)
    }

    /// `how` puts the program beside the one that runs. Nothing else is touched. `Err(None)` = he canceled.
    fn take(&self, build: Option<Build>, how: impl FnOnce(&Build) -> Result<(), Option<Fault>>) {
        let Some(build) = build else { return };
        self.change(|l| (l.taking, l.fault) = (Some(build.clone()), None));
        let done = how(&build);
        if done.is_ok() {
            let (channel, words) = {
                let look = lock(&self.look);
                let installed = look.installed.as_ref().map_or("", |(_, commit)| commit);
                (look.channel, build.since(installed).iter().map(|n| n.words.clone()).collect())
            };
            let coming = Entry { commit: build.commit.clone(), channel, at: now(), words };
            State { coming: Some(coming), ..State::read(&self.folder) }.write(&self.folder);
        }
        self.change(|l| {
            l.step = if done.is_ok() { Step::Restarting } else { Step::Idle };
            (l.taking, l.fault) = (l.taking.take().filter(|_| done.is_ok()), done.err().flatten());
        });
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
        if let Some(source) = self.source(channel) {
            return self.check_source(source);
        }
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

    /// What has been pushed, whether or not the tests are through. `false` = the net did not answer.
    fn check_source(&self, source: &Source) -> bool {
        let known = lock(&self.look).newest.as_ref().map(|b| b.commit.clone());
        let head = source.head();
        let newest = head.as_ref().filter(|h| known.as_ref() != Some(h)).and_then(|_| source.newest());
        let answered = head.is_some() && (newest.is_some() || head == known);
        self.change(|l| {
            l.checking = false;
            if answered {
                l.checked = Some(now());
                l.fault.take_if(|f| *f == Fault::Offline);
            }
            if newest.is_some() {
                // What could not be built is not the newest any more.
                (l.newest, l.finished) = (newest, None);
                l.fault.take_if(|f| matches!(f, Fault::NotBuilt(_)));
            }
        });
        // GitHub needs some minutes longer than he does.
        let waits = {
            let look = lock(&self.look);
            look.not_built.is_some() && look.not_built == look.next().map(|b| b.commit.clone())
        };
        if waits && let Some(finished) = self.finished() {
            self.change(|l| l.finished = Some(finished));
        }
        answered
    }

    fn build(&self, source: &Source, build: &Build) -> Result<(), Option<Fault>> {
        self.change(|l| l.step = Step::Fetching);
        let began = Instant::now();
        let mut shown = None;
        let built = source.build(&build.commit, |parts| {
            let step = Step::Building { parts, seconds: began.elapsed().as_secs() };
            if shown.replace(step) != Some(step) {
                self.change(|l| l.step = step);
            }
            !self.canceled.load(Ordering::Relaxed)
        });
        match built {
            Ok(program) => {
                let next = place::waiting(&self.folder);
                std::fs::copy(&program, &next).map_err(|why| {
                    log::error!("{} could not be copied: {why}", program.display());
                    Some(Fault::Disk)
                })?;
                make_runnable(&next);
                Ok(())
            }
            Err(BuildFault::Canceled) => Err(None),
            Err(BuildFault::Failed) => {
                log::error!("{} could not be built, see {}", build.commit, source.log().display());
                let finished = self.finished();
                let not_built = Some(build.commit.clone());
                State { not_built: not_built.clone(), ..State::read(&self.folder) }.write(&self.folder);
                self.change(|l| (l.finished, l.not_built) = (finished, not_built));
                Err(Some(Fault::NotBuilt(build.commit.clone())))
            }
        }
    }

    /// The one GitHub has built and tested, when it is newer than this program.
    fn finished(&self) -> Option<Build> {
        let build = Build::read(&fetch::text(&self.url(Channel::Experimental, "build.json")).ok()?)?;
        let (_, installed) = lock(&self.look).installed.clone()?;
        let is_newer = build.commit != installed && build.notes.iter().any(|n| n.commit == installed);
        is_newer.then_some(build)
    }

    fn fetch(&self, channel: Channel, build: &Build) -> Result<(), Option<Fault>> {
        let next = place::waiting(&self.folder);
        self.change(|l| l.step = Step::Downloading { done: 0, all: build.bytes });
        // Under a name of its own: a download that was left behind can never change one that is checked.
        let part = next.with_extension(format!("{}.part", std::process::id()));
        let came = fetch::file(&self.url(channel, &build.file), &part, |done| {
            self.change(|l| l.step = Step::Downloading { done, all: build.bytes });
            !self.canceled.load(Ordering::Relaxed)
        });
        // Whatever stops it from here, half a program is not left behind.
        let part = Part(part);
        came.map_err(|why| match why {
            FetchFault::Canceled => None,
            FetchFault::Disk => Some(Fault::Disk),
            FetchFault::NotThere | FetchFault::Offline => Some(Fault::Offline),
        })?;
        self.change(|l| l.step = Step::Verifying);
        let sum = fetch::sha256(&part.0).map_err(|_| Some(Fault::Disk))?;
        if !sum.eq_ignore_ascii_case(&build.sha256) {
            log::error!("the update has the sum {sum}, not {}", build.sha256);
            return Err(Some(Fault::Damaged));
        }
        std::fs::rename(&part.0, &next).map_err(|_| Some(Fault::Disk))?;
        make_runnable(&next);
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
    use crate::local::tests::{GOOD, pushed};
    use std::fs;

    struct Scene {
        folder: PathBuf,
        updates: Updates,
    }

    impl Scene {
        /// The net is a folder here.
        fn new(name: &str, sum: Option<&str>) -> Self {
            Self::with(name, sum, |_| {})
        }

        fn with(name: &str, sum: Option<&str>, before: impl FnOnce(&Path)) -> Self {
            let folder = std::env::temp_dir().join(format!("app_updates_{name}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            let (net, own) = (folder.join("net/build-experimental"), folder.join("own"));
            [&net, &own].into_iter().for_each(|f| fs::create_dir_all(f).unwrap());
            fs::write(net.join("new.exe"), "the new program").unwrap();
            fs::write(own.join("app.exe"), "the old program").unwrap();
            let sum = sum.map_or_else(|| fetch::sha256(&net.join("new.exe")).unwrap(), str::to_owned);
            let notes = ["c2", "c1"].map(|c| Note { commit: c.into(), words: c.into(), made: 1 }).to_vec();
            let build = Build { commit: "c2".into(), file: "new.exe".into(), bytes: 15, sha256: sum, notes };
            before(&folder);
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

    #[test]
    #[cfg_attr(windows, ignore = "the recipe is a script for sh here")]
    fn with_the_project_beside_it_the_newest_is_built_here() {
        let scene = Scene::with("local", None, |folder| _ = pushed(folder, "The first one", GOOD));
        let look = scene.until(|l| l.next().is_some());
        assert_ne!(look.next().unwrap().commit, "c2", "what is pushed counts, not what lies on the net");
        scene.updates.update();
        let look = scene.until(|l| l.step == Step::Restarting);
        let next = fs::read_to_string(scene.folder.join("own/updates/next.exe")).unwrap();
        assert_eq!(next, format!("built {}\n", look.taking.unwrap().commit));
        assert!(State::read(&scene.folder.join("own/updates")).coming.is_some());
    }

    #[test]
    #[cfg_attr(windows, ignore = "the recipe is a script for sh here")]
    fn when_it_can_not_be_built_the_one_from_the_net_can_be_taken() {
        let scene = Scene::with("broken", None, |folder| _ = pushed(folder, "Broken", "exit 1"));
        scene.updates.set_automatic(true);
        scene.until(Look::may_come_by_itself);
        scene.updates.update();
        let look = scene.until(|l| l.fault.is_some());
        assert!(matches!(look.fault, Some(Fault::NotBuilt(_))) && look.step == Step::Idle);
        assert!(!look.may_come_by_itself(), "not again and again");
        assert_eq!(look.finished.unwrap().commit, "c2");
        let mended = pushed(&scene.folder, "Mended", GOOD);
        scene.updates.check();
        let look = scene.until(|l| l.next().is_some_and(|b| b.commit == mended));
        assert!(look.fault.is_none() && look.finished.is_none() && look.may_come_by_itself());
        pushed(&scene.folder, "Broken again", "exit 1");
        scene.updates.check();
        scene.until(|l| l.next().is_some_and(|b| b.commit != mended));
        scene.updates.update();
        scene.until(|l| l.finished.is_some());
        scene.updates.take_finished();
        scene.until(|l| l.step == Step::Restarting);
        assert_eq!(fs::read_to_string(scene.folder.join("own/updates/next.exe")).unwrap(), "the new program");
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
