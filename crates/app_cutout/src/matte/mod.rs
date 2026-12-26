//! The edge of what is cut out in any way, found by a model: Clean Matte asks for it, one picture at a time. It has a
//! helper of its own, so that neither waits behind the roto brush.

mod maker;
mod wants;

use crate::cover;
use crate::fault::CutoutFault;
use crate::helper::{Said, Told};
use crate::link::{CutoutSetup, Helper, Listener};
use crate::run::{ASKED, EDGE, MatteJob};
use app_frames::{FrameStore, KeyMaker};
use app_project::{AnyId, ItemId};
use app_render::{Cover, HAIR_ASKED, HairAsk, HairPixels};
pub use maker::MatteMaker;
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Raise it when the model, or what is done with its answer, is another one.
const FOUND: u32 = 1;
const FOLDER: &str = "mattes";
/// All of them may take so much of the disk. A frame in HD is some 50 KB.
const MOST_BYTES: u64 = 20 << 30;
/// So many are held in memory: those in the picture, and the last few of what plays.
const HELD: usize = 48;
/// So often whoever waits looks if anybody still wants it.
const LOOK: Duration = Duration::from_millis(100);
/// It died twice over the same: it is not tried a third time.
const MOST_TRIES: usize = 2;
/// Without a net it is tried again after so long.
const TRY_AGAIN: Duration = Duration::from_secs(60);

/// Everyone that asks for an edge comes here, and all of them can share it.
pub struct MatteLink {
    setup: CutoutSetup,
    store: FrameStore,
    /// Whoever holds it has the model to itself.
    helper: Mutex<Option<Running>>,
    held: Mutex<VecDeque<(i64, Arc<Cover>)>>,
    fault: Mutex<Trouble>,
    listeners: Mutex<Vec<Listener>>,
    interrupts: AtomicU64,
}

struct Running {
    helper: Helper,
    /// `None` = it is gone.
    said: Receiver<Option<Said>>,
    last: u64,
}

#[derive(Default)]
struct Trouble {
    now: Option<(CutoutFault, Instant)>,
    news: Vec<CutoutFault>,
}

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where an edge lies: the shelf of its effect, and a number there.
fn place(part: ItemId, name: u64) -> (String, i64) {
    let part = part.number() as i64;
    let key = KeyMaker::new("matte", FOUND).whole(i64::from(HAIR_ASKED)).whole(part).done();
    (key, (name >> 1) as i64)
}

impl MatteLink {
    pub(crate) fn new(setup: CutoutSetup) -> Self {
        let store = FrameStore::new(setup.folder.join(FOLDER), Some(MOST_BYTES));
        let (helper, held, fault, listeners, interrupts) = Default::default();
        Self { setup, store, helper, held, fault, listeners, interrupts }
    }

    pub(crate) fn on_arrival(&self, listener: Listener) {
        open(&self.listeners).push(listener);
    }

    pub(crate) fn interrupt(&self) {
        self.interrupts.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn has_failed(&self) -> bool {
        open(&self.fault).now.is_some()
    }

    /// What went wrong since the last time, once for each.
    pub fn take_news(&self) -> Vec<CutoutFault> {
        std::mem::take(&mut open(&self.fault).news)
    }

    pub(crate) fn retry(&self) {
        open(&self.fault).now = None;
    }

    /// It went wrong, and will again if nothing changes.
    fn is_hopeless(&self) -> bool {
        let trouble = open(&self.fault);
        trouble.now.as_ref().is_some_and(|(why, since)| *why != CutoutFault::Offline || since.elapsed() < TRY_AGAIN)
    }

    /// The edge that is there. With `wait` it is made first, however long that takes.
    pub(crate) fn edge(&self, ask: HairAsk<'_>, wait: bool) -> Option<Result<Arc<Cover>, CutoutFault>> {
        let (shelf, frame) = place(ask.part, ask.name);
        if let Some(cover) = self.here(&shelf, frame) {
            return Some(Ok(cover));
        }
        if !wait {
            // Nothing more will come, so he is not left waiting for it.
            return open(&self.fault).now.as_ref().map(|(why, _)| Err(why.clone()));
        }
        let made = match (ask.pixels)() {
            Some(pixels) => self.made(&shelf, frame, &pixels),
            None => Err(CutoutFault::Memory),
        };
        let mut trouble = open(&self.fault);
        match &made {
            Ok(_) => trouble.now = None,
            Err(CutoutFault::Canceled) => {}
            Err(why) => {
                log::error!("an edge could not be found: {why}");
                if trouble.now.as_ref().is_none_or(|(was, _)| was != why) {
                    trouble.news.push(why.clone());
                }
                trouble.now = Some((why.clone(), Instant::now()));
            }
        }
        drop(trouble);
        let listeners = open(&self.listeners).clone();
        listeners.iter().for_each(|tell| tell());
        Some(made)
    }

    fn here(&self, shelf: &str, frame: i64) -> Option<Arc<Cover>> {
        if let Some((_, cover)) = open(&self.held).iter().find(|(of, _)| *of == frame) {
            return Some(cover.clone());
        }
        let shelf = self.store.shelf(shelf);
        let bytes = shelf.read(frame, EDGE).inspect_err(|why| log::warn!("an edge can not be read: {why}")).ok()??;
        let Some(cover) = cover::from_bytes(&bytes) else {
            log::warn!("an edge was broken");
            shelf.remove(frame, EDGE);
            return None;
        };
        let cover = Arc::new(cover);
        let mut held = open(&self.held);
        held.push_back((frame, cover.clone()));
        if held.len() > HELD {
            held.pop_front();
        }
        Some(cover)
    }

    fn made(&self, shelf: &str, frame: i64, pixels: &HairPixels) -> Result<Arc<Cover>, CutoutFault> {
        let interrupts = self.interrupts.load(Ordering::Relaxed);
        let is_wanted = || self.interrupts.load(Ordering::Relaxed) == interrupts;
        let mut slot = open(&self.helper);
        // Somebody else may have asked for the same and got it.
        if let Some(cover) = self.here(shelf, frame) {
            return Ok(cover);
        }
        let sides = pixels.size.map(u32::to_le_bytes);
        let bytes = [&sides.concat()[..], &pixels.rgba].concat();
        let on_shelf = self.store.shelf(shelf);
        on_shelf.write(frame, ASKED, &bytes).map_err(|e| CutoutFault::Disk(e.to_string()))?;
        let found = self.found(&mut slot, (shelf, frame), &is_wanted);
        on_shelf.remove(frame, ASKED);
        found?;
        self.here(shelf, frame).ok_or_else(|| CutoutFault::Damaged(frame.to_string()))
    }

    fn found(
        &self,
        slot: &mut Option<Running>,
        (shelf, frame): (&str, i64),
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<(), CutoutFault> {
        for _ in 0..MOST_TRIES {
            if slot.as_mut().is_some_and(|running| running.helper.is_gone()) {
                *slot = None;
            }
            let running = match &mut *slot {
                Some(running) => running,
                none => none.insert(self.start()?),
            };
            running.last += 1;
            let id = running.last;
            running.helper.tell(&Told::Matte(MatteJob { id, shelf: shelf.to_owned(), frame }));
            loop {
                match running.said.recv_timeout(LOOK) {
                    Ok(Some(Said::Done { job })) if job == id => return Ok(()),
                    Ok(Some(Said::Failed { job, code, about })) if job == id => {
                        let why = CutoutFault::of(&code, about);
                        if matches!(why, CutoutFault::Memory | CutoutFault::Runtime(_)) {
                            *slot = None;
                        }
                        return Err(why);
                    }
                    // How far it is, or something about a job nobody waits for any more.
                    Ok(Some(_)) => {}
                    Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if !is_wanted() {
                    running.helper.tell(&Told::Rest);
                    return Err(CutoutFault::Canceled);
                }
            }
            *slot = None;
        }
        Err(CutoutFault::Crashed)
    }

    fn start(&self) -> Result<Running, CutoutFault> {
        let (say, said) = channel();
        let hear = move |what| {
            // Nobody listens when the helper is let go.
            let _ = say.send(what);
        };
        let helper = Helper::start(&self.setup, FOLDER, hear).map_err(CutoutFault::Runtime)?;
        Ok(Running { helper, said, last: 0 })
    }

    /// The graphics card has its memory back, and the disk what is too much. `kept` = effects that are in use.
    fn rest(&self, kept: impl Iterator<Item = ItemId>) {
        // Not while somebody waits for an edge.
        if let Ok(mut slot) = self.helper.try_lock() {
            *slot = None;
        }
        let kept: HashSet<_> = kept.map(|part| place(part, 0).0).collect();
        kept.iter().for_each(|key| self.store.shelf(key).used());
        if let Err(why) = self.store.tidy(&kept) {
            log::warn!("old edges could not be cleared: {why}");
        }
    }
}
