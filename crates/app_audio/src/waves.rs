//! Makes waveforms on a thread of its own and keeps them. The window asks for each picture and never waits.

use crate::mixer::{MixInput, Mixer};
use crate::rate::{Rate, Stereo};
use crate::reader::{SoundError, SoundReader, read_stereo};
use crate::wave::Wave;
use app_project::{CompId, LayerKind, MediaItem, Project, Prop, Span};
use app_time::Fps;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// More than one, so a film of an hour does not hold up the small ones.
const WORKERS: usize = 3;

/// What there is to draw now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaveState {
    /// The newest one that is done. While a changed comp is worked on this is still the old one.
    pub wave: Option<Arc<Wave>>,
    /// A newer one is on its way: draw again soon.
    pub working: bool,
    pub fault: Option<SoundError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Of {
    /// By where the file is, so a file that was moved gets a new one, and two projects share.
    File(String),
    Comp(CompId),
}

struct Entry {
    state: WaveState,
    /// What the comp's sound was made from. Nothing for a file: it never changes.
    made_from: Option<Audible>,
    /// The project it was last compared with: the same one needs no second look.
    seen: Option<Arc<Project>>,
    /// The newest job. What an older one brings is thrown away.
    job: u64,
}

enum Source {
    File(Arc<MediaItem>),
    Comp(MixInput),
}

struct Job {
    of: Of,
    number: u64,
    source: Source,
}

#[derive(Default)]
struct Shared {
    entries: Mutex<HashMap<Of, Entry>>,
    stop: AtomicBool,
}

impl Shared {
    fn entries(&self) -> MutexGuard<'_, HashMap<Of, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_wanted(&self, of: &Of, number: u64) -> bool {
        !self.stop.load(Ordering::Relaxed) && self.entries().get(of).is_some_and(|e| e.job == number)
    }
}

pub struct Waves {
    shared: Arc<Shared>,
    jobs: Sender<Job>,
    next: u64,
}

impl Waves {
    pub fn new(reader: Arc<dyn SoundReader>) -> Self {
        let (jobs, inbox) = channel();
        let (shared, inbox) = (Arc::new(Shared::default()), Arc::new(Mutex::new(inbox)));
        // They end by themselves: when `Waves` is gone, so is the sender.
        for _ in 0..WORKERS {
            let (reader, shared, inbox) = (Arc::clone(&reader), Arc::clone(&shared), Arc::clone(&inbox));
            std::thread::spawn(move || work(&reader, &shared, &inbox));
        }
        Self { shared, jobs, next: 1 }
    }

    /// The waveform of what a layer shows: its file, or the comp in it. Nothing for a layer that has no sound.
    pub fn of_layer(&mut self, input: &MixInput, kind: &LayerKind) -> WaveState {
        match kind {
            _ if !input.project.has_sound(kind) => WaveState::default(),
            LayerKind::Comp { comp } => self.of_comp(input, *comp),
            _ => {
                let item = kind.media().and_then(|m| input.project.media_item(m));
                item.map_or_else(WaveState::default, |item| self.of_file(item))
            }
        }
    }

    /// The file at this place is new, changed or back: make its waveform again. The old one is shown until then.
    pub fn look_again(&mut self, item: &Arc<MediaItem>) {
        self.start(Of::File(item.path.clone()), Source::File(Arc::clone(item)), None, None);
    }

    fn of_file(&mut self, item: &Arc<MediaItem>) -> WaveState {
        let of = Of::File(item.path.clone());
        let known = self.shared.entries().get(&of).map(|e| e.state.clone());
        known.unwrap_or_else(|| self.start(of, Source::File(Arc::clone(item)), None, None))
    }

    fn of_comp(&mut self, input: &MixInput, comp: CompId) -> WaveState {
        let of = Of::Comp(comp);
        let seen = Arc::clone(&input.project);
        if let Some(entry) = self.shared.entries().get(&of)
            && entry.seen.as_ref().is_some_and(|p| Arc::ptr_eq(p, &seen))
        {
            return entry.state.clone();
        }
        let now = Audible::of(&input.project, comp);
        if let Some(entry) = self.shared.entries().get_mut(&of)
            && entry.made_from.as_ref() == Some(&now)
        {
            entry.seen = Some(seen);
            return entry.state.clone();
        }
        let inside = MixInput { comp, solo: None, ..input.clone() };
        self.start(of, Source::Comp(inside), Some(now), Some(seen))
    }

    fn start(&mut self, of: Of, source: Source, made_from: Option<Audible>, seen: Option<Arc<Project>>) -> WaveState {
        let number = self.next;
        self.next += 1;
        let mut entries = self.shared.entries();
        let wave = entries.get(&of).and_then(|e| e.state.wave.clone());
        let state = WaveState { wave, working: true, fault: None };
        entries.insert(of.clone(), Entry { state: state.clone(), made_from, seen, job: number });
        drop(entries);
        // Only fails when the thread is gone; then there are no waveforms, and the rest of the app goes on.
        _ = self.jobs.send(Job { of, number, source });
        state
    }
}

impl Drop for Waves {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

/// Why a waveform was not finished.
enum Stopped {
    NotWanted,
    Fault(SoundError),
}

fn work(reader: &Arc<dyn SoundReader>, shared: &Shared, inbox: &Mutex<Receiver<Job>>) {
    let next = || inbox.lock().unwrap_or_else(PoisonError::into_inner).recv();
    while let Ok(job) = next() {
        let wanted = || shared.is_wanted(&job.of, job.number);
        let made = if wanted() { build(reader, &job.source, &wanted) } else { Err(Stopped::NotWanted) };
        let (wave, fault) = match made {
            Ok(wave) => (Some(Arc::new(wave)), None),
            Err(Stopped::Fault(fault)) => (None, Some(fault)),
            Err(Stopped::NotWanted) => continue,
        };
        if let Some(entry) = shared.entries().get_mut(&job.of).filter(|e| e.job == job.number) {
            entry.state = WaveState { wave, working: false, fault };
        }
    }
}

fn build(reader: &Arc<dyn SoundReader>, source: &Source, wanted: &dyn Fn() -> bool) -> Result<Wave, Stopped> {
    let go_on = || if wanted() { Ok(()) } else { Err(Stopped::NotWanted) };
    match source {
        Source::File(item) => {
            let facts = reader.facts(item).map_err(Stopped::Fault)?;
            Wave::build(facts.rate, facts.length, |from, out: &mut [Stereo]| {
                go_on()?;
                read_stereo(&**reader, item, facts, from, out).map_err(Stopped::Fault)
            })
        }
        Source::Comp(input) => {
            let mut mixer = Mixer::new(Arc::clone(reader), Rate::HZ_48000);
            let (start, end) = input.project.comp(input.comp).map_or((0, 0), |c| {
                (mixer.rate().first_sample(c.range.start, c.fps), mixer.rate().first_sample(c.range.end, c.fps))
            });
            let length = u64::try_from(end - start).unwrap_or(0);
            Wave::build(mixer.rate(), length, |from, out: &mut [Stereo]| {
                go_on()?;
                // A file in the comp that can not be heard leaves a hole; the rest of the wave is still right.
                _ = mixer.mix(input, start + from, out);
                Ok(())
            })
        }
    }
}

/// All that decides how a comp sounds, and nothing else: moving a picture does not make a new waveform.
#[derive(Clone, PartialEq)]
struct Audible {
    comps: BTreeMap<CompId, (Fps, Span, Vec<Heard>)>,
    /// A volume that follows something else can be changed by anything. Then the whole project counts.
    anything: Option<Arc<Project>>,
}

#[derive(Clone, PartialEq)]
struct Heard {
    kind: LayerKind,
    path: Option<String>,
    span: Span,
    source_start: u64,
    volume: Option<Prop>,
}

impl Audible {
    fn of(project: &Arc<Project>, comp: CompId) -> Self {
        let mut comps = BTreeMap::new();
        let (mut asked, mut next) = (BTreeSet::from([comp]), vec![comp]);
        while let Some(comp) = next.pop().and_then(|id| project.comp(id)) {
            let layers = comp.layers().filter(|l| !l.sound_off && !comp.is_muted(l) && project.has_sound(&l.kind));
            let mut heard = Vec::new();
            for layer in layers {
                if let LayerKind::Comp { comp } = layer.kind
                    && asked.insert(comp)
                {
                    next.push(comp);
                }
                heard.push(Heard {
                    kind: layer.kind.clone(),
                    path: layer.kind.media().and_then(|m| project.media_item(m)).map(|m| m.path.clone()),
                    span: layer.span,
                    source_start: layer.source_start.to_bits(),
                    volume: layer.params.get("volume").cloned(),
                });
            }
            comps.insert(comp.id, (comp.fps, comp.range, heard));
        }
        let follows = |p: &Prop| !p.drivers.is_empty() || p.expression.is_some();
        let any = comps.values().flat_map(|(_, _, h)| h).filter_map(|h| h.volume.as_ref()).any(follows);
        let anything = any.then(|| Arc::clone(project));
        Self { comps, anything }
    }
}
