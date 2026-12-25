//! What the link knows and what is waited for. No disk, no program: only the choices, so they can be tested.

use crate::fault::SceneFault;
use crate::store::{Quality, View};
use app_media::Picture;
use app_project::ScenePass;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One picture the 3D program can make: all its passes come in one file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Shot {
    pub file: Arc<Path>,
    pub state: Arc<str>,
    pub view: View,
    /// The number it has in the scene.
    pub frame: i64,
    pub quality: Quality,
}

/// What somebody wants to see.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Wish {
    pub file: Arc<Path>,
    pub view: View,
    pub pass: ScenePass,
    pub frame: i64,
    /// Only the finished one will do, and only of this state.
    pub strict: Option<Arc<str>>,
}

pub(crate) type Key = (Shot, ScenePass);

/// Where a scene is now.
#[derive(Debug, Default)]
pub(crate) struct Source {
    /// Has the disk been asked?
    pub is_looked: bool,
    /// What lies on the disk. `None` = nothing.
    pub disk: Option<Arc<str>>,
    /// Newer than that, and which program it is open in.
    pub live: Option<(Arc<str>, u64)>,
}

impl Source {
    pub fn now(&self) -> Option<&Arc<str>> {
        self.live.as_ref().map(|(state, _)| state).or(self.disk.as_ref())
    }
}

struct Kept {
    picture: Arc<Picture>,
    used: u64,
}

#[derive(Default)]
pub(crate) struct State {
    pub sources: HashMap<Arc<Path>, Source>,
    kept: HashMap<Key, Kept>,
    bytes: usize,
    clock: u64,
    /// The film that is being made waits for these.
    pub urgent: Vec<Wish>,
    /// For the viewer, the most needed first.
    pub wishes: VecDeque<Wish>,
    /// Looked for on the disk and not there.
    pub absent: HashSet<Key>,
    pub reading: HashSet<Key>,
    /// Just made. When it can not be read now, it never can.
    pub fresh: HashSet<Shot>,
    /// The scene has no such pass.
    pub never: HashSet<Key>,
    /// To be made ready when nothing else is asked for.
    pub finals: VecDeque<Shot>,
    /// A picture is being made just now.
    pub is_making: bool,
    pub finals_done: usize,
    pub finals_failed: usize,
    /// Every pass that has been asked for, so they are all made at once.
    pub passes: HashMap<(Arc<Path>, View), BTreeSet<ScenePass>>,
    pub faults: HashMap<(Arc<Path>, Arc<str>, View), SceneFault>,
    /// What went wrong since he was told last, and in which scene.
    pub news: Vec<(String, SceneFault)>,
    /// The program itself can not be had.
    pub no_program: Option<SceneFault>,
    pub crashes: HashMap<Shot, u32>,
    /// A film is being made from this state of the file, by so many.
    pub pins: HashMap<Arc<Path>, (Arc<str>, usize)>,
    /// Told by the program he works in.
    pub told_program: Option<PathBuf>,
    /// Another number: what is on screen may no longer be right.
    pub round: u64,
    pub interrupts: u64,
    pub is_closing: bool,
}

impl State {
    pub fn shot(&self, wish: &Wish, quality: Quality) -> Option<Shot> {
        let state = wish.strict.as_ref().or_else(|| self.sources.get(&wish.file)?.now())?.clone();
        Some(Shot { file: wish.file.clone(), state, view: wish.view.clone(), frame: wish.frame, quality })
    }

    pub fn fault_of(&self, file: &Arc<Path>, view: &View) -> Option<SceneFault> {
        let Some(now) = self.sources.get(file).and_then(Source::now) else {
            return Some(SceneFault::Missing(file.display().to_string()));
        };
        self.faults.get(&(file.clone(), now.clone(), view.clone())).or(self.no_program.as_ref()).cloned()
    }

    /// The best there is of it in memory.
    pub fn found(&mut self, wish: &Wish) -> Option<Arc<Picture>> {
        self.clock += 1;
        for quality in qualities(wish) {
            let key = (self.shot(wish, *quality)?, wish.pass);
            if let Some(kept) = self.kept.get_mut(&key) {
                kept.used = self.clock;
                return Some(kept.picture.clone());
            }
        }
        None
    }

    /// Why it will not come, when that is known.
    pub fn fault(&self, wish: &Wish) -> Option<SceneFault> {
        let source = self.sources.get(&wish.file)?;
        if source.is_looked && source.now().is_none() && wish.strict.is_none() {
            return Some(SceneFault::Missing(wish.file.display().to_string()));
        }
        let shot = self.shot(wish, made_for(wish))?;
        let key = (shot, wish.pass);
        if self.never.contains(&key) {
            return Some(SceneFault::Failed(format!("{}: no {}", key.0.view.scene, wish.pass.code())));
        }
        if !self.absent.contains(&key) {
            return None;
        }
        let own = self.faults.get(&(key.0.file.clone(), key.0.state.clone(), key.0.view.clone()));
        own.or(self.no_program.as_ref()).cloned()
    }

    pub fn keep(&mut self, key: Key, picture: Arc<Picture>, most_bytes: usize) {
        self.clock += 1;
        self.bytes += picture.bytes();
        if let Some(old) = self.kept.insert(key, Kept { picture, used: self.clock }) {
            self.bytes -= old.picture.bytes();
        }
        while self.bytes > most_bytes && self.kept.len() > 1 {
            let oldest = self.kept.iter().min_by_key(|(_, k)| k.used).map(|(key, _)| key.clone());
            if let Some(old) = oldest.and_then(|key| self.kept.remove(&key)) {
                self.bytes -= old.picture.bytes();
            }
        }
    }

    fn drop_kept(&mut self, goes: impl Fn(&Shot) -> bool) -> bool {
        let before = self.kept.len();
        self.kept.retain(|(shot, _), _| !goes(shot));
        self.bytes = self.kept.values().map(|k| k.picture.bytes()).sum();
        self.kept.len() != before
    }

    /// The next thing to look for on the disk.
    pub fn next_read(&self) -> Option<Key> {
        self.urgent.iter().chain(&self.wishes).find_map(|wish| {
            // The finished one first; the quick one only when there is no better.
            for quality in qualities(wish) {
                let key = (self.shot(wish, *quality)?, wish.pass);
                if self.kept.contains_key(&key) || self.reading.contains(&key) {
                    return None;
                }
                if !self.absent.contains(&key) {
                    return Some(key);
                }
            }
            None
        })
    }

    /// The next thing to have made. `true` = it is one of the finals he asked to have ready.
    pub fn next_shot(&mut self) -> Option<(Shot, bool)> {
        let wish = self.urgent.iter().chain(&self.wishes).find_map(|wish| {
            let shot = self.shot(wish, made_for(wish))?;
            let has_better = self.kept.keys().any(|(k, pass)| *pass == wish.pass && is_better(k, &shot));
            let key = (shot, wish.pass);
            let is_needed = self.absent.contains(&key) && !self.never.contains(&key) && !has_better;
            (is_needed && self.is_open(&key.0)).then_some(key.0)
        });
        if let Some(shot) = wish {
            return Some((shot, false));
        }
        while let Some(shot) = self.finals.front().cloned() {
            if self.is_held_back(&shot) {
                return None;
            }
            if self.is_open(&shot) && self.sources.get(&shot.file).and_then(Source::now) == Some(&shot.state) {
                return Some((shot, true));
            }
            self.finals.pop_front();
            self.finals_failed += 1;
        }
        None
    }

    fn is_open(&self, shot: &Shot) -> bool {
        let fault = self.faults.contains_key(&(shot.file.clone(), shot.state.clone(), shot.view.clone()));
        !fault && self.no_program.is_none() && !self.is_held_back(shot)
    }

    /// While a film is made from one state of a file, the program is not made to open another one of it.
    fn is_held_back(&self, shot: &Shot) -> bool {
        self.pins.get(&shot.file).is_some_and(|(state, _)| *state != shot.state)
    }

    /// It is on the disk now.
    pub fn made(&mut self, shot: &Shot) {
        self.crashes.remove(shot);
        self.absent.retain(|(s, _)| s != shot);
        self.fresh.insert(shot.clone());
        if shot.quality == Quality::Final {
            // What he looks at now is the quick one: it is swapped.
            let quick = Shot { quality: Quality::Preview, ..shot.clone() };
            if self.drop_kept(|s| *s == quick) {
                self.round += 1;
            }
        }
    }

    /// A state that is gone, or whose pictures have moved.
    pub fn forget_state(&mut self, file: &Path, state: &str) {
        let is_it = |s: &Shot| *s.file == *file && *s.state == *state;
        self.drop_kept(is_it);
        self.absent.retain(|(s, _)| !is_it(s));
        self.never.retain(|(s, _)| !is_it(s));
        self.fresh.retain(|s| !is_it(s));
        self.crashes.retain(|s, _| !is_it(s));
        self.faults.retain(|(f, s, _), _| **f != *file || **s != *state);
    }

    pub fn is_pinned(&self, file: &Path, state: &str) -> bool {
        self.pins.get(file).is_some_and(|(s, _)| **s == *state)
    }
}

/// What counts for this wish, the best first.
fn qualities(wish: &Wish) -> &'static [Quality] {
    if wish.strict.is_some() { &[Quality::Final] } else { &[Quality::Final, Quality::Preview] }
}

/// What is made when there is nothing.
fn made_for(wish: &Wish) -> Quality {
    if wish.strict.is_some() { Quality::Final } else { Quality::Preview }
}

fn is_better(a: &Shot, than: &Shot) -> bool {
    a.quality == Quality::Final
        && than.quality == Quality::Preview
        && (&a.file, &a.state, &a.view, a.frame) == (&than.file, &than.state, &than.view, than.frame)
}
