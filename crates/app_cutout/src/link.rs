//! The one thing the app has of cutouts. It never keeps anybody waiting who did not ask for that, and everything else in
//! the app works the same when the helper can not be started, when it is busy and when it crashes.

use crate::fault::CutoutFault;
use crate::helper::{FLAG, LONGEST, Said, Told};
use crate::matte::MatteLink;
use crate::order::{Order, Plan};
pub use crate::state::{CutoutState, Stage};
use crate::state::{Known, State, Urgent};
use crate::{cover, run, wants};
use app_frames::FrameStore;
use app_project::{CompId, ItemId, Project};
use app_render::{Cover, CoverAsk};
use app_time::Frame;
use std::collections::{BTreeSet, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// With nothing to do for so long the helper ends, and the graphics card has its memory back.
const REST: Duration = Duration::from_secs(90);
/// How long it gets to end by itself.
const PATIENCE: Duration = Duration::from_millis(1500);
/// It died twice over the same: it is not tried a third time.
const MOST_CRASHES: u32 = 2;

/// Where everything lies.
#[derive(Debug, Clone)]
pub struct CutoutSetup {
    /// The app's own folder for cutouts: it holds nothing else.
    pub folder: PathBuf,
    /// All frames that can be made again may take so much.
    pub most_bytes: u64,
    /// This very program. `None` = nothing new is made.
    pub program: Option<PathBuf>,
    /// The library that runs the models, when it is not the one that is fetched.
    pub runtime: Option<PathBuf>,
    /// The same for the models.
    pub models: Option<PathBuf>,
    /// The longest side of what is worked on. `None` = as it should be.
    pub longest: Option<u32>,
}

impl CutoutSetup {
    pub fn new(folder: PathBuf, most_bytes: u64, program: Option<PathBuf>) -> Self {
        Self { folder, most_bytes, program, runtime: None, models: None, longest: None }
    }
}

pub(crate) type Listener = Arc<dyn Fn() + Send + Sync>;

pub struct CutoutLink {
    shared: Arc<Shared>,
    mattes: Arc<MatteLink>,
    keeper: Option<JoinHandle<()>>,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    listeners: Mutex<Vec<Listener>>,
    store: FrameStore,
    /// Those he has frozen. They never go by themselves.
    frozen: FrameStore,
    setup: CutoutSetup,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait_timeout(state, Duration::from_secs(1)).unwrap_or_else(PoisonError::into_inner).0
    }

    /// There is something to look at, for the keeper and for whoever waits. Not while the state is held.
    fn wake(&self) {
        self.lock().is_new = true;
        self.changed.notify_all();
    }

    /// Not while the state is held.
    fn tell(&self) {
        self.wake();
        let listeners = self.listeners.lock().unwrap_or_else(PoisonError::into_inner).clone();
        listeners.iter().for_each(|tell| tell());
    }

    /// `Ok(None)` = it is in neither store. What is broken is thrown away, so it is made again.
    fn read(&self, plan: &Plan, frame: i64) -> std::io::Result<Option<Cover>> {
        let Some(keys) = plan.keys(frame) else { return Ok(None) };
        for store in [&self.store, &self.frozen] {
            let shelf = store.shelf(&keys.edge);
            let Some(bytes) = shelf.read(frame, run::EDGE)? else { continue };
            if let Some(cover) = cover::from_bytes(&bytes) {
                return Ok(Some(cover));
            }
            log::warn!("frame {frame} of a cutout was broken");
            shelf.remove(frame, run::EDGE);
        }
        Ok(None)
    }

    /// Asks the disk what there is of it.
    fn look_up(&self, order: &Order) -> Result<Known, CutoutFault> {
        let plan = Plan::new(order, &order.mark()?).ok_or(CutoutFault::Canceled)?;
        let mut made = BTreeSet::new();
        for keys in plan.all_keys() {
            for store in [&self.store, &self.frozen] {
                let shelf = store.shelf(&keys.edge);
                shelf.used();
                let frames = shelf.frames(run::EDGE).map_err(|e| CutoutFault::Disk(e.to_string()))?;
                // The start itself lies with the way forward, and what was made before a correction is not part of it.
                made.extend(frames.into_iter().filter(|frame| plan.keys(*frame) == Some(keys)));
            }
        }
        Ok(Known { plan: Arc::new(plan), made, fault: None, crashes: 0, frozen: BTreeSet::new() })
    }
}

impl CutoutLink {
    pub fn start(setup: CutoutSetup) -> std::io::Result<Self> {
        std::fs::create_dir_all(&setup.folder)?;
        let mattes = Arc::new(MatteLink::new(setup.clone()));
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            listeners: Mutex::default(),
            store: FrameStore::new(setup.folder.join("frames"), Some(setup.most_bytes)),
            frozen: FrameStore::new(setup.folder.join("frozen"), None),
            setup,
        });
        let own = shared.clone();
        let keeper = std::thread::Builder::new().name("cutouts".to_owned()).spawn(move || keep(&own))?;
        Ok(Self { shared, mattes, keeper: Some(keeper) })
    }

    /// Called, from a thread of the link, each time a frame is here or something went wrong.
    pub fn on_arrival(&self, listener: impl Fn() + Send + Sync + 'static) {
        let listener: Listener = Arc::new(listener);
        self.mattes.on_arrival(listener.clone());
        self.shared.listeners.lock().unwrap_or_else(PoisonError::into_inner).push(listener);
    }

    /// The edges of what is cut out in other ways.
    pub fn mattes(&self) -> &Arc<MatteLink> {
        &self.mattes
    }

    /// The cutouts of the project, and where he looks. `hold`: the card is needed for something else just now.
    /// Another `media_round` = the films may have changed.
    pub fn follow(&self, project: &Project, at: Option<(CompId, Frame)>, hold: bool, media_round: u64) {
        let wants: Vec<_> = wants::wants(project, at).into_iter().map(|want| (want.order.name(), want)).collect();
        let mut state = self.shared.lock();
        if state.media_round != media_round {
            state.media_round = media_round;
            state.forget();
        }
        if state.wants == wants && state.hold == hold {
            return;
        }
        (state.wants, state.hold) = (wants, hold);
        drop(state);
        self.shared.wake();
    }

    /// How far it is. `None` = he has not painted on it yet.
    pub fn state(&self, item: ItemId) -> Option<CutoutState> {
        self.shared.lock().of_item(item)
    }

    /// The frames of the film that are made, of those it needs: the first and the last of each stretch.
    pub fn made(&self, item: ItemId) -> Vec<[i64; 2]> {
        self.shared.lock().made(item)
    }

    /// Something is being made.
    pub fn is_busy(&self) -> bool {
        self.shared.lock().doing.is_some()
    }

    pub fn has_failed(&self) -> bool {
        self.shared.lock().has_failed() || self.mattes.has_failed()
    }

    /// What went wrong since the last time, once for each.
    pub fn take_news(&self) -> Vec<CutoutFault> {
        let mut news = std::mem::take(&mut self.shared.lock().news);
        news.extend(self.mattes.take_news());
        news
    }

    /// Forgets what went wrong and tries again.
    pub fn retry(&self) {
        self.mattes.retry();
        self.shared.lock().retry();
        self.shared.tell();
    }

    /// Another number means that a picture without its cutout may get it now.
    pub fn round(&self) -> u64 {
        self.shared.lock().round
    }

    /// Whoever waits for a frame is told that it will not come.
    pub fn interrupt(&self) {
        self.mattes.interrupt();
        self.shared.lock().interrupts += 1;
        self.shared.changed.notify_all();
    }

    /// The viewer gets what is there. With `wait` it is made first, however long that takes. Not for the thread of the
    /// window: it reads from the disk.
    pub(crate) fn cover(&self, ask: &CoverAsk<'_>, wait: bool) -> Option<Result<Arc<Cover>, CutoutFault>> {
        let order = Order::new(ask.item, ask.hints, ask.edge)?;
        let (name, frame) = (order.name(), ask.frame.0);
        if let Some(cover) = self.here(&name, frame) {
            return Some(Ok(cover));
        }
        if !wait {
            let state = self.shared.lock();
            let fault = state.known.get(&name).and_then(|known| known.fault.as_ref());
            return fault.map(|(fault, _)| Err(fault.clone()));
        }
        Some(self.wait_for(Urgent { name, order, frame }))
    }

    fn here(&self, name: &str, frame: i64) -> Option<Arc<Cover>> {
        let mut state = self.shared.lock();
        if let Some(cover) = state.cover(name, frame) {
            return Some(cover);
        }
        let plan = state.known.get(name)?.plan.clone();
        drop(state);
        let read = self.shared.read(&plan, frame);
        let mut state = self.shared.lock();
        match read {
            Ok(Some(cover)) => {
                let cover = Arc::new(cover);
                state.keep(name, frame, cover.clone());
                Some(cover)
            }
            Ok(None) => {
                state.lost(name, frame);
                self.shared.changed.notify_all();
                None
            }
            Err(why) => {
                log::warn!("a cutout can not be read: {why}");
                None
            }
        }
    }

    fn wait_for(&self, urgent: Urgent) -> Result<Arc<Cover>, CutoutFault> {
        let (name, frame) = (urgent.name.clone(), urgent.frame);
        let mut state = self.shared.lock();
        let interrupts = state.interrupts;
        state.urgent.push(urgent);
        state.is_new = true;
        self.shared.changed.notify_all();
        let mut looked = false;
        let answer = loop {
            if state.is_closing || state.interrupts != interrupts {
                break Err(CutoutFault::Canceled);
            }
            let known = state.known.get(&name);
            if let Some((fault, _)) = known.and_then(|known| known.fault.as_ref()) {
                break Err(fault.clone());
            }
            if state.is_made(&name, frame) {
                drop(state);
                let here = self.here(&name, frame);
                state = self.shared.lock();
                match here {
                    Some(cover) => break Ok(cover),
                    None if looked => break Err(CutoutFault::Damaged(frame.to_string())),
                    // It was there and is not any more: it is made again, once.
                    None => {
                        looked = true;
                        state.lost(&name, frame);
                        self.shared.changed.notify_all();
                    }
                }
            }
            state = self.shared.wait(state);
        };
        state.urgent.retain(|u| u.name != name || u.frame != frame);
        answer
    }
}

impl Drop for CutoutLink {
    fn drop(&mut self) {
        self.shared.lock().is_closing = true;
        self.shared.changed.notify_all();
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

/// The thread that looks after the helper.
fn keep(shared: &Arc<Shared>) {
    let mut helper: Option<Helper> = None;
    let mut last_work = Instant::now();
    loop {
        let mut state = shared.lock();
        if state.is_closing {
            return;
        }
        state.is_new = false;
        let unknown = state.unknown();
        drop(state);
        for (name, order) in unknown {
            let known = shared.look_up(&order).unwrap_or_else(|why| broken(&order, why));
            let mut state = shared.lock();
            if let Some((fault, _)) = &known.fault {
                state.say(&name, &fault.clone());
            }
            state.known.insert(name, known);
            drop(state);
            shared.tell();
        }
        freeze(shared);
        if helper.as_mut().is_some_and(Helper::is_gone) {
            helper = None;
            died(shared);
        }
        let mut state = shared.lock();
        let hold = state.hold && state.urgent.is_empty();
        let round = state.round;
        let next = state.next();
        let is_again = state.round != round;
        let is_spent = std::mem::take(&mut state.is_spent);
        if state.doing.is_some() {
            last_work = Instant::now();
        }
        drop(state);
        if is_again {
            shared.tell();
        }
        if is_spent {
            helper = None;
        }
        if let Some(Some(job)) = &next
            && helper.is_none()
        {
            let own = shared.clone();
            let heard = move |said: Option<Said>| match said {
                Some(said) => hear(&own, said),
                None => own.wake(),
            };
            match Helper::start(&shared.setup, "frames", heard) {
                Ok(new) => helper = Some(new),
                Err(why) => {
                    shared.lock().failed(job.id, CutoutFault::Runtime(why));
                    shared.tell();
                    continue;
                }
            }
        }
        if let Some(helper) = &mut helper {
            helper.hold(hold);
            if let Some(next) = next {
                helper.tell(&next.map_or(Told::Rest, |job| Told::Job(Box::new(job))));
            }
        }
        if helper.is_some() && last_work.elapsed() > REST {
            helper = None;
            tidy(shared);
        }
        let state = shared.lock();
        if !state.is_closing && !state.is_new {
            drop(shared.changed.wait_timeout(state, Duration::from_millis(500)));
        }
    }
}

/// A film that is not there has no plan, but he is told why.
fn broken(order: &Order, why: CutoutFault) -> Known {
    let plan = Plan::nowhere(order);
    Known {
        plan: Arc::new(plan),
        made: BTreeSet::new(),
        fault: Some((why, Instant::now())),
        crashes: 0,
        frozen: BTreeSet::new(),
    }
}

fn died(shared: &Shared) {
    let mut state = shared.lock();
    let Some(job) = state.doing.as_ref().map(|doing| doing.job) else { return };
    let Some((_, known)) = state.doing(job) else { return };
    known.crashes += 1;
    if known.crashes >= MOST_CRASHES {
        state.failed(job, CutoutFault::Crashed);
    } else {
        state.doing = None;
    }
    drop(state);
    shared.tell();
}

/// Lets the oldest go, but none of those that are used now.
fn tidy(shared: &Shared) {
    let state = shared.lock();
    let keys = state.known.values().flat_map(|known| known.plan.all_keys());
    let kept: HashSet<String> = keys.flat_map(|keys| [keys.found.clone(), keys.edge.clone()]).collect();
    drop(state);
    if let Err(why) = shared.store.tidy(&kept) {
        log::warn!("old cutouts could not be cleared: {why}");
    }
}

/// Puts what is made of the frozen ones where it never goes by itself.
fn freeze(shared: &Shared) {
    let state = shared.lock();
    let wanted = state.wants.iter().filter(|(_, want)| want.frozen);
    let ready = wanted.filter_map(|(name, want)| {
        let known = state.known.get(name)?;
        let frames: Vec<i64> = known.made.range(want.frames[0]..=want.frames[1]).copied().collect();
        let is_all = frames.len() as i64 == want.frames[1] - want.frames[0] + 1;
        let left: Vec<i64> = frames.into_iter().filter(|frame| !known.frozen.contains(frame)).collect();
        (is_all && !left.is_empty()).then(|| (name.clone(), known.plan.clone(), left))
    });
    let ready: Vec<_> = ready.collect();
    drop(state);
    for (name, plan, frames) in ready {
        let copied = frames.iter().try_for_each(|frame| copy(shared, &plan, *frame));
        let mut state = shared.lock();
        // When it did not work he is told, and it is tried again the next time the app starts.
        if let Err(why) = copied {
            log::warn!("a cutout could not be frozen: {why}");
            state.say(&name, &CutoutFault::Disk(why.to_string()));
        }
        if let Some(known) = state.known.get_mut(&name) {
            known.frozen.extend(frames);
        }
    }
}

fn copy(shared: &Shared, plan: &Plan, frame: i64) -> std::io::Result<()> {
    let Some(keys) = plan.keys(frame) else { return Ok(()) };
    let (from, to) = (shared.store.shelf(&keys.edge), shared.frozen.shelf(&keys.edge));
    if to.has(frame, run::EDGE) {
        return Ok(());
    }
    match from.read(frame, run::EDGE)? {
        Some(bytes) => to.write(frame, run::EDGE, &bytes),
        None => Ok(()),
    }
}

pub(crate) struct Helper {
    child: Child,
    /// `None` = it has been told that it is over.
    to: Option<ChildStdin>,
    is_held: bool,
}

impl Helper {
    /// `frames` = the folder in that of the setup where it puts what it makes. `hear` gets what it says, and at last
    /// `None` when it is gone.
    pub fn start(
        setup: &CutoutSetup,
        frames: &str,
        hear: impl Fn(Option<Said>) + Send + 'static,
    ) -> Result<Self, String> {
        let program = setup.program.as_ref().ok_or("there is no helper")?;
        let mut command = Command::new(program);
        command.arg(FLAG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // The app itself goes first.
            const BELOW_NORMAL: u32 = 0x0000_4000;
            command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL);
        }
        let mut child = command.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
        let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            end(&mut child);
            return Err("the helper can not be talked to".to_owned());
        };
        let heard = std::thread::Builder::new().name("cutout helper".to_owned()).spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(said) => hear(Some(said)),
                    // A library may write a line of its own.
                    Err(_) => log::info!("the cutout helper: {line}"),
                }
            }
            hear(None);
        });
        if let Err(why) = heard {
            end(&mut child);
            return Err(why.to_string());
        }
        let mut helper = Self { child, to: Some(to), is_held: false };
        helper.tell(&Told::Places {
            frames: setup.folder.join(frames),
            runtime: setup.runtime.clone().unwrap_or_else(|| setup.folder.join("runtime")),
            models: setup.models.clone().unwrap_or_else(|| setup.folder.join("models")),
            longest: setup.longest.unwrap_or(LONGEST),
        });
        Ok(helper)
    }

    pub fn tell(&mut self, told: &Told) {
        let Ok(line) = serde_json::to_string(told) else { return };
        // When it is gone that is noticed soon.
        if let Some(to) = &mut self.to {
            let _ = writeln!(to, "{line}").and_then(|()| to.flush());
        }
    }

    fn hold(&mut self, hold: bool) {
        if self.is_held != hold {
            self.is_held = hold;
            self.tell(&Told::Hold(hold));
        }
    }

    pub fn is_gone(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Helper {
    /// It ends when its input does, and then takes along what it has started itself. In the middle of a frame it may not
    /// be quick enough.
    fn drop(&mut self) {
        self.to = None;
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
            if self.is_gone() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        end(&mut self.child);
    }
}

fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn hear(shared: &Shared, said: Said) {
    let mut state = shared.lock();
    match said {
        Said::Fetching { job, bytes, all } => {
            let Some((doing, _)) = state.doing(job) else { return };
            doing.stage = Stage::Fetching((bytes * 100 / all.max(1)).min(100) as u8);
        }
        Said::Loading { job } => {
            let Some((doing, _)) = state.doing(job) else { return };
            doing.stage = Stage::Loading;
        }
        Said::Made { job, frame } => {
            let Some((doing, known)) = state.doing(job) else { return };
            doing.stage = Stage::Making;
            known.made.insert(frame);
            known.crashes = 0;
        }
        Said::Done { job } => {
            let Some((doing, known)) = state.doing(job) else { return };
            // All of them were gone through, also those that were there already.
            known.made.extend(doing.frames[0]..=doing.frames[1]);
            state.doing = None;
        }
        Said::Failed { job, code, about } => {
            log::error!("a cutout could not be made: {code} {about}");
            state.failed(job, CutoutFault::of(&code, about));
        }
    }
    drop(state);
    shared.tell();
}
