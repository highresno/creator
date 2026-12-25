//! What the threads of the link do.

use crate::fault::SceneFault;
use crate::hub::Hub;
use crate::link::{Errand, Shared};
use crate::maker::{Maker, MakerFault};
use crate::program::SceneProgram;
use crate::read::{ReadFault, read_picture};
use crate::state::Shot;
use crate::store::{PREVIEW_SAMPLES, PREVIEW_SIDE, Quality, state_on_disk};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const READERS: usize = 2;
/// How often the disk is asked whether he has saved.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// So long the program stays open with nothing to do. It holds memory on the graphics card.
const IDLE_FOR: Duration = Duration::from_secs(60);
/// It may break down so often on one picture. Once can be bad luck.
const CRASHES: u32 = 2;

const SCRIPTS: [(&str, &str); 4] = [
    ("__init__.py", include_str!("../addon/__init__.py")),
    ("maker.py", include_str!("../addon/maker.py")),
    ("wire.py", include_str!("../addon/wire.py")),
    ("blender_manifest.toml", include_str!("../addon/blender_manifest.toml")),
];

/// Puts the add-on of this version on the disk. The answer is what the program without a window runs.
pub(crate) fn write_scripts(folder: &Path) -> std::io::Result<PathBuf> {
    let to = folder.join("scene_link");
    std::fs::create_dir_all(&to)?;
    for (name, text) in SCRIPTS {
        std::fs::write(to.join(name), text)?;
    }
    Ok(to.join("maker.py"))
}

/// Takes pictures off the disk.
pub(crate) fn read(shared: &Shared) {
    let mut state = shared.lock();
    while !state.is_closing {
        let Some(key) = state.next_read() else {
            state = shared.wait(state, Duration::from_secs(60));
            continue;
        };
        state.reading.insert(key.clone());
        drop(state);
        let path = shared.store.path(&key.0);
        let found = path.is_file().then(|| read_picture(&path, key.1));
        if let Some(Err(ReadFault::Broken(why))) = &found {
            log::warn!("a picture of a scene is made again: {why}");
            let _ = std::fs::remove_file(&path);
        }
        state = shared.lock();
        state.reading.remove(&key);
        match found {
            Some(Ok(picture)) => {
                state.fresh.remove(&key.0);
                state.keep(key, Arc::new(picture), shared.setup.most_bytes);
            }
            fault => {
                if fault.is_some() && state.fresh.remove(&key.0) {
                    state.never.insert(key.clone());
                }
                state.absent.insert(key);
            }
        }
        drop(state);
        shared.tell();
        state = shared.lock();
    }
}

/// Sees when a file is saved, by whichever program.
pub(crate) fn watch(shared: &Shared) {
    let mut asked = Instant::now();
    let mut state = shared.lock();
    while !state.is_closing {
        let is_time = asked.elapsed() >= LOOK_EVERY;
        let due = state.sources.iter().filter(|(_, s)| is_time || !s.is_looked).map(|(f, _)| f.clone());
        let due: Vec<_> = due.collect();
        if due.is_empty() {
            state = shared.wait(state, LOOK_EVERY.saturating_sub(asked.elapsed()).max(Duration::from_millis(1)));
            continue;
        }
        drop(state);
        let found: Vec<_> = due.into_iter().map(|f| (state_on_disk(&f).map(Arc::<str>::from), f)).collect();
        if is_time {
            asked = Instant::now();
        }
        state = shared.lock();
        let mut is_new = false;
        for (disk, file) in found {
            let changed = state.sources.get(&file).is_some_and(|s| !s.is_looked || s.disk != disk);
            if changed {
                shared.moved_on(&mut state, &file, |s| s.disk = disk);
                is_new = true;
            }
        }
        if is_new {
            drop(state);
            shared.tell();
            state = shared.lock();
        }
    }
}

/// Has pictures made, one after the other.
pub(crate) fn make(shared: &Shared, hub: &Hub, script: &Path) {
    let mut work = Work { shared, hub, script, maker: None, opened: None };
    let mut busy = Instant::now();
    loop {
        let errand = {
            let mut errands = shared.errands();
            (!errands.is_empty()).then(|| errands.remove(0))
        };
        if let Some(errand) = errand {
            work.run(errand);
            busy = Instant::now();
            continue;
        }
        let mut state = shared.lock();
        if state.is_closing {
            return;
        }
        if let Some((shot, is_final)) = state.next_shot() {
            state.making = Some((shot.clone(), Instant::now()));
            drop(state);
            work.shoot(&shot, is_final);
            busy = Instant::now();
            continue;
        }
        if work.maker.is_some() && busy.elapsed() > IDLE_FOR {
            (work.maker, work.opened) = (None, None);
        }
        // An errand may have come before the state was held.
        if shared.errands().is_empty() {
            drop(shared.wait(state, Duration::from_millis(250)));
        }
    }
}

struct Work<'a> {
    shared: &'a Shared,
    hub: &'a Hub,
    script: &'a Path,
    maker: Option<Maker>,
    /// The file and state the program has open.
    opened: Option<(Arc<Path>, Arc<str>)>,
}

impl Work<'_> {
    fn run(&mut self, errand: Errand) {
        let mut answer = Err(SceneFault::Crashed(errand.file.display().to_string()));
        for _ in 0..CRASHES {
            let now = self.now(&errand.file);
            let asked = match now {
                Some(state) => self.ask(&errand.file, &state, errand.ask.clone()),
                None => Err(MakerFault::Refused(SceneFault::Missing(errand.file.display().to_string()))),
            };
            answer = match asked {
                Ok(answer) => Ok(answer),
                Err(MakerFault::Refused(fault)) => Err(fault),
                Err(MakerFault::Stopped) => Err(SceneFault::Canceled),
                Err(MakerFault::Gone) => continue,
            };
            break;
        }
        let _ = errand.answer.send(answer);
    }

    /// How the file is now: a film that is being made from it decides first, then the one who has it open.
    fn now(&self, file: &Arc<Path>) -> Option<Arc<str>> {
        let state = self.shared.lock();
        let pinned = state.pins.get(file).map(|(s, _)| s.clone());
        let live = state.sources.get(file).and_then(|s| s.live.as_ref()).map(|(live, _)| live.clone());
        drop(state);
        pinned.or(live).or_else(|| state_on_disk(file).map(Into::into))
    }

    fn shoot(&mut self, shot: &Shot, is_final: bool) {
        let path = self.shared.store.path(shot);
        self.shared.store.begin_state(&shot.file, &shot.state, |state| self.shared.lock().is_pinned(&shot.file, state));
        let made = match path.parent().map(std::fs::create_dir_all) {
            Some(Err(why)) => Err(MakerFault::Refused(SceneFault::Failed(format!("{}: {why}", path.display())))),
            _ => self.ask(&shot.file, &shot.state, self.order(shot, &path)),
        };
        let mut state = self.shared.lock();
        state.making = None;
        let fault = match made {
            Ok(_) => {
                state.made(shot);
                None
            }
            Err(MakerFault::Refused(fault)) => Some(fault),
            Err(MakerFault::Stopped) => None,
            Err(MakerFault::Gone) => {
                let count = state.crashes.entry(shot.clone()).or_default();
                *count += 1;
                let about = format!("{}, {}, frame {}", shot.file.display(), shot.view.scene, shot.frame);
                log::warn!("the 3D program ended while it made {about}");
                (*count >= CRASHES).then_some(SceneFault::Crashed(about))
            }
        };
        if let Some(fault) = fault {
            log::warn!("a scene can not be shown: {fault}");
            state.news.push((shot.view.scene.clone(), fault.clone()));
            match fault {
                SceneFault::NoProgram | SceneFault::NotStarted(_) => state.no_program = Some(fault),
                fault => _ = state.faults.insert((shot.file.clone(), shot.state.clone(), shot.view.clone()), fault),
            }
        } else if is_final && state.finals.front() == Some(shot) && !state.crashes.contains_key(shot) {
            state.finals.pop_front();
            state.finals_done += 1;
        }
        drop(state);
        self.shared.tell();
    }

    fn order(&self, shot: &Shot, to: &Path) -> Value {
        let state = self.shared.lock();
        let passes = state.passes.get(&(shot.file.clone(), shot.view.clone()));
        let passes: Vec<_> = passes.into_iter().flatten().map(|p| p.code()).collect();
        // The longest side it may have. The program works out how many percent of the scene that is.
        let (side, samples) = match shot.quality {
            Quality::Preview => (Some(PREVIEW_SIDE), Some(PREVIEW_SAMPLES)),
            Quality::Final => (None, None),
        };
        json!({
            "do": "picture", "scene": shot.view.scene, "camera": shot.view.camera, "frame": shot.frame,
            "side": side, "samples": samples, "passes": passes, "to": to,
        })
    }

    /// Asks the program, which is started if it does not run, about this state of the file.
    fn ask(&mut self, file: &Arc<Path>, state: &Arc<str>, mut ask: Value) -> Result<Value, MakerFault> {
        let is_disk = state.starts_with('d');
        let has_changed = || is_disk && state_on_disk(file).as_deref() != Some(&**state);
        let refused = || MakerFault::Refused(SceneFault::Changed(file.display().to_string()));
        let wanted = Some((file.clone(), state.clone()));
        let is_opened = self.maker.is_some() && self.opened == wanted;
        // What the program has open stays as it was, also when he saves meanwhile.
        if !is_opened && has_changed() {
            return Err(refused());
        }
        let interrupts = self.shared.lock().interrupts;
        let stop = || {
            let state = self.shared.lock();
            state.is_closing || state.interrupts != interrupts
        };
        let maker = match &mut self.maker {
            Some(maker) => maker,
            none => {
                self.opened = None;
                let program = self.shared.program().ok_or(MakerFault::Refused(SceneFault::NoProgram))?;
                let log = self.shared.setup.folder.join("program.log");
                let maker = Maker::start(self.hub, &program, self.script, &log, stop);
                none.insert(maker.map_err(|fault| match fault {
                    SceneFault::Canceled => MakerFault::Stopped,
                    fault => MakerFault::Refused(fault),
                })?)
            }
        };
        if let Some(ask) = ask.as_object_mut() {
            let open = if is_disk { file.to_path_buf() } else { self.shared.store.copy(state) };
            ask.insert("open".to_owned(), json!(open));
            ask.insert("state".to_owned(), json!(&**state));
        }
        let answer = maker.ask(ask, stop);
        if matches!(answer, Err(MakerFault::Gone | MakerFault::Stopped)) {
            (self.maker, self.opened) = (None, None);
            return answer;
        }
        if !is_opened {
            if has_changed() {
                // Saved just while it was opened: nobody knows which of the two this is.
                (self.maker, self.opened) = (None, None);
                return Err(refused());
            }
            self.opened = wanted;
        }
        if let Some(names) = answer.as_ref().ok().and_then(|a| a.get("missing")?.as_array()) {
            let names = names.iter().filter_map(|n| n.as_str()).map(str::to_owned).collect();
            self.shared.lock().now_missing(file, names);
        }
        answer
    }
}

impl Shared {
    /// The one that was chosen, else the one he works in, else the newest there is.
    pub fn program(&self) -> Option<SceneProgram> {
        let told = self.lock().told_program.clone();
        self.setup.program.clone().or_else(|| told.map(SceneProgram::at)).or_else(SceneProgram::find)
    }
}
