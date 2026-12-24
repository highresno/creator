//! Small pictures for lists, with the colours their profile gives.

use crate::convert::to_rgba;
use crate::error::MediaError;
use crate::files::Wake;
use crate::picture::Picture;
use crate::pool::{MediaPool, Purpose, Want};
use app_color::{Profile, to_linear};
use app_time::Frame;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

const WORKERS: usize = 2;
/// The memory for them.
const MOST_BYTES: usize = 192 << 20;
/// He scrolls faster than they are made: only the newest wishes are worth anything.
const MOST_WISHES: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SmallWant {
    pub path: Arc<Path>,
    pub frame: Frame,
    /// The longest side, in pixels.
    pub longest: u32,
    /// Code name of the colour profile.
    pub profile: &'static str,
    pub soft: bool,
}

/// 8 bits each as the screen shows them, alpha straight.
#[derive(Debug, PartialEq, Eq)]
pub struct SmallPicture {
    pub size: [u32; 2],
    pub pixels: Vec<[u8; 4]>,
}

/// `Err`: the file can not be read.
pub type SmallAnswer = Result<Arc<SmallPicture>, MediaError>;

pub struct SmallPictures {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

struct Shared {
    pool: Arc<MediaPool>,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    made: HashMap<SmallWant, (SmallAnswer, u64)>,
    bytes: usize,
    clock: u64,
    /// The newest last.
    wishes: VecDeque<SmallWant>,
    busy: Vec<SmallWant>,
    /// Raised by `forget`: what was being made from the old file is not kept.
    round: u64,
    closing: bool,
}

impl SmallPictures {
    pub(crate) fn start(pool: Arc<MediaPool>, wake: Wake) -> Result<Self, MediaError> {
        let shared = Arc::new(Shared { pool, state: Mutex::default(), changed: Condvar::new() });
        let mut all = Self { shared, workers: Vec::new() };
        for n in 0..WORKERS {
            let (own, wake) = (all.shared.clone(), wake.clone());
            all.workers.push(crate::thread(&format!("small pictures {n}"), move || own.work(&wake))?);
        }
        Ok(all)
    }

    /// The picture if it is made. If not it is made before everything else; ask again.
    pub fn peek(&self, want: &SmallWant) -> Option<SmallAnswer> {
        let mut state = self.shared.lock();
        state.clock += 1;
        let clock = state.clock;
        if let Some((answer, used)) = state.made.get_mut(want) {
            *used = clock;
            return Some(answer.clone());
        }
        if !state.busy.contains(want) {
            state.wishes.retain(|w| w != want);
            state.wishes.push_back(want.clone());
            if state.wishes.len() > MOST_WISHES {
                state.wishes.pop_front();
            }
            self.shared.changed.notify_one();
        }
        None
    }

    pub(crate) fn forget(&self, path: &Path) {
        let mut state = self.shared.lock();
        state.made.retain(|w, _| *w.path != *path);
        state.bytes = state.made.values().map(|(a, _)| bytes(a)).sum();
        state.round += 1;
    }
}

impl Drop for SmallPictures {
    fn drop(&mut self) {
        self.shared.lock().closing = true;
        self.shared.changed.notify_all();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

fn bytes(answer: &SmallAnswer) -> usize {
    answer.as_ref().map_or(0, |p| p.pixels.len() * 4)
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self, wake: &Wake) {
        let mut state = self.lock();
        while !state.closing {
            let Some(want) = state.wishes.pop_back() else {
                state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let round = state.round;
            state.busy.push(want.clone());
            drop(state);
            let answer = self.make(&want);
            state = self.lock();
            state.busy.retain(|b| *b != want);
            if state.round == round {
                state.keep(want, answer);
            }
            drop(state);
            wake();
            state = self.lock();
        }
    }

    fn make(&self, want: &SmallWant) -> SmallAnswer {
        let whole = Want { path: want.path.clone(), frame: want.frame, purpose: Purpose::Watch };
        let profile = app_color::profile(want.profile).unwrap_or(app_color::PLAIN);
        Ok(Arc::new(SmallPicture::of(&*self.pool.glance(&whole)?, want.longest, (profile, want.soft))))
    }
}

impl SmallPicture {
    /// `color` = the profile, and whether light above white is made soft.
    pub fn of(picture: &Picture, longest: u32, color: (&'static Profile, bool)) -> Self {
        let small = to_rgba(picture).smaller(longest);
        let look = Look::new(color.0, color.1);
        Self { size: small.size, pixels: small.pixels.iter().map(|p| look.of(*p)).collect() }
    }
}

impl State {
    fn keep(&mut self, want: SmallWant, answer: SmallAnswer) {
        self.clock += 1;
        self.bytes += bytes(&answer);
        self.made.insert(want, (answer, self.clock));
        while self.bytes > MOST_BYTES && self.made.len() > 1 {
            let oldest = self.made.iter().min_by_key(|(_, (_, used))| *used).map(|(w, _)| w.clone());
            if let Some((old, _)) = oldest.and_then(|w| self.made.remove(&w)) {
                self.bytes -= bytes(&old);
            }
        }
    }
}

/// What a profile does to a picture, with its curve worked out beforehand.
struct Look {
    profile: &'static Profile,
    soft: bool,
    /// Light for each stored number, in 1024 steps.
    curve: Option<Vec<f64>>,
}

impl Look {
    fn new(profile: &'static Profile, soft: bool) -> Self {
        let plain = app_color::PLAIN;
        let is_plain = !soft && (profile.curve, profile.to_rec709) == (plain.curve, plain.to_rec709);
        let curve = (!is_plain).then(|| (0..1024).map(|n| to_linear(profile.curve, f64::from(n) / 1023.0)).collect());
        Self { profile, soft, curve }
    }

    fn of(&self, [r, g, b, a]: [u16; 4]) -> [u8; 4] {
        let alpha = (a >> 8) as u8;
        let Some(curve) = &self.curve else { return [(r >> 8) as u8, (g >> 8) as u8, (b >> 8) as u8, alpha] };
        let light = [r, g, b].map(|v| curve.get(usize::from(v >> 6)).copied().unwrap_or(0.0));
        let [r, g, b] = self.profile.shown(light, self.soft).map(|v| (v * 255.0).round() as u8);
        [r, g, b, alpha]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_picture_is_not_touched_and_log_gets_its_contrast() {
        let grey = [0x6900, 0x6900, 0x6900, 0xffff];
        let plain = Look::new(app_color::PLAIN, false);
        assert_eq!(plain.of(grey), [0x69, 0x69, 0x69, 0xff]);
        let log = Look::new(app_color::profile("slog3_sgamut3cine").unwrap(), true);
        // A grey card lies at 41 % in S-Log3 and at 46 % on a screen; black is lifted in the file, not on the screen.
        let [r, g, b, _] = log.of(grey);
        assert!(r.abs_diff(118) < 4 && r == g && g == b, "{r}");
        assert!(log.of([0x1800, 0x1800, 0x1800, 0xffff])[0] < 6);
    }
}
