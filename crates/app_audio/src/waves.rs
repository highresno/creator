//! Makes waveforms on a thread of its own and keeps them. The window asks for each picture and never waits.

use crate::mixer::{MixInput, Mixer};
use crate::rate::{Rate, Stereo};
use crate::source::{SoundSource, read_stereo, sound_facts};
use crate::wave::Wave;
use app_media::MediaError;
use app_project::{Address, ClipTime, CompId, Fades, LayerId, LayerKind, MediaItem, Project, Prop, Span, TrackId};
use app_time::Fps;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

const WORKERS: usize = 3;
/// One of the workers only takes what is shorter than this many seconds, so long films never hold up the small files.
const SHORT: f64 = 600.0;

/// What there is to draw now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaveState {
    /// The newest one that is done. While a changed comp is worked on this is still the old one.
    pub wave: Option<Arc<Wave>>,
    /// A newer one is on its way: draw again soon.
    pub working: bool,
    /// Why there is no wave, or what is not heard in the one of a comp.
    pub fault: Option<MediaError>,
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
    seconds: f64,
}

#[derive(Default)]
struct Shared {
    entries: Mutex<HashMap<Of, Entry>>,
    /// At most one for each thing: a newer one takes the place of the old one.
    jobs: Mutex<VecDeque<Job>>,
    more: Condvar,
    stop: AtomicBool,
}

impl Shared {
    fn entries(&self) -> MutexGuard<'_, HashMap<Of, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, job: Job) {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        jobs.retain(|j| j.of != job.of);
        jobs.push_back(job);
        // All of them, as the first to wake may be the one that only takes short ones.
        self.more.notify_all();
    }

    /// Waits for the next job. `None` = `Waves` is gone.
    fn next(&self, only_short: bool) -> Option<Job> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return None;
            }
            let first = jobs.iter().position(|j| !only_short || j.seconds < SHORT);
            if let Some(job) = first.and_then(|i| jobs.remove(i)) {
                return Some(job);
            }
            jobs = self.more.wait(jobs).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn is_wanted(&self, of: &Of, number: u64) -> bool {
        !self.stop.load(Ordering::Relaxed) && self.entries().get(of).is_some_and(|e| e.job == number)
    }
}

pub struct Waves {
    files: Arc<dyn SoundSource>,
    shared: Arc<Shared>,
    next: u64,
    /// How many times each file was looked at again, so comps with it in them notice too.
    looks: HashMap<String, u64>,
}

impl Waves {
    pub fn new(reader: Arc<dyn SoundSource>) -> Self {
        let shared = Arc::new(Shared::default());
        for worker in 0..WORKERS {
            let (reader, shared) = (Arc::clone(&reader), Arc::clone(&shared));
            // Without threads there are no waveforms, and the rest of the app goes on.
            let thread = std::thread::Builder::new().name("waveforms".to_owned());
            _ = thread.spawn(move || work(&reader, &shared, worker == 0));
        }
        Self { files: reader, shared, next: 1, looks: HashMap::new() }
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

    /// The file at this place changed or is back: make its waveform again, and those of the comps it is heard in. The
    /// old ones are shown until then.
    pub fn look_again(&mut self, item: &Arc<MediaItem>) {
        self.files.forget(item);
        *self.looks.entry(item.path.clone()).or_default() += 1;
        self.shared.entries().values_mut().for_each(|e| e.seen = None);
        self.start(Of::File(item.path.clone()), Source::File(Arc::clone(item)), None, None);
    }

    pub fn of_file(&mut self, item: &Arc<MediaItem>) -> WaveState {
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
        let now = Audible::of(&input.project, comp, &self.looks);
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
        let seconds = match &source {
            Source::File(item) => item.facts.seconds,
            Source::Comp(input) => {
                input.project.comp(input.comp).map_or(0.0, |c| c.fps.seconds(c.range.end - c.range.start))
            }
        };
        self.shared.add(Job { of, number, source, seconds });
        state
    }
}

impl Drop for Waves {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // With the lock, so nobody is between looking at `stop` and going to sleep.
        drop(self.shared.jobs.lock());
        self.shared.more.notify_all();
    }
}

/// Why a waveform was not finished.
enum Stopped {
    NotWanted,
    Fault(MediaError),
}

impl From<MediaError> for Stopped {
    fn from(fault: MediaError) -> Self {
        Self::Fault(fault)
    }
}

fn work(reader: &Arc<dyn SoundSource>, shared: &Shared, only_short: bool) {
    while let Some(job) = shared.next(only_short) {
        let wanted = || shared.is_wanted(&job.of, job.number);
        let (wave, fault) = match build(reader, &job.source, &wanted) {
            Ok((wave, fault)) => (Some(Arc::new(wave)), fault),
            Err(Stopped::Fault(fault)) => (None, Some(fault)),
            Err(Stopped::NotWanted) => continue,
        };
        if let Some(entry) = shared.entries().get_mut(&job.of).filter(|e| e.job == job.number) {
            entry.state = WaveState { wave, working: false, fault };
        }
    }
}

/// The wave, and what is not in it.
type Made = (Wave, Option<MediaError>);

fn build(reader: &Arc<dyn SoundSource>, source: &Source, wanted: &dyn Fn() -> bool) -> Result<Made, Stopped> {
    let go_on = || if wanted() { Ok(()) } else { Err(Stopped::NotWanted) };
    match source {
        Source::File(item) => {
            let (facts, rate) = sound_facts(&**reader, item)?;
            let length = u64::try_from(facts.moments).unwrap_or(0);
            let wave = Wave::build(rate, length, |from, out: &mut [Stereo]| {
                go_on()?;
                read_stereo(&**reader, item, &facts, from, out).map_err(Stopped::Fault)
            });
            Ok((wave?, None))
        }
        Source::Comp(input) => {
            let mut mixer = Mixer::new(Arc::clone(reader), Rate::HZ_48000);
            let (start, end) = input.project.comp(input.comp).map_or((0, 0), |c| {
                (mixer.rate().first_sample(c.range.start, c.fps), mixer.rate().first_sample(c.range.end, c.fps))
            });
            let length = u64::try_from(end - start).unwrap_or(0);
            // A file in the comp that can not be heard leaves a hole; the rest of the wave is still right.
            let mut fault = None;
            let wave = Wave::build(mixer.rate(), length, |from, out: &mut [Stereo]| {
                go_on()?;
                let faults = mixer.mix(input, start + from, out);
                fault = fault.take().or(faults.into_values().next());
                Ok::<_, Stopped>(())
            });
            Ok((wave?, fault))
        }
    }
}

/// All that decides how a comp sounds, and nothing else: moving a picture does not make a new waveform.
#[derive(PartialEq)]
struct Audible {
    comps: BTreeMap<CompId, (Fps, Span, Vec<Heard>)>,
    /// The values that volumes follow, and the rates they count in.
    followed: Vec<(Address, Option<Fps>, Prop)>,
    /// Code can ask for anything. Then the whole project counts.
    anything: Option<Whole>,
}

#[derive(PartialEq)]
struct Heard {
    layer: LayerId,
    kind: LayerKind,
    /// The path, and how many times it was looked at.
    file: Option<(String, u64)>,
    span: Span,
    source_start: u64,
    time: ClipTime,
    /// With where it lies: it may go over into another one.
    fades: Fades,
    place: (TrackId, u32),
    volume: Option<Prop>,
}

/// A project that is quick to compare: what two of them share needs no look inside.
struct Whole(Arc<Project>);

impl PartialEq for Whole {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&self.0, &other.0);
        Arc::ptr_eq(a, b) || all_same(a.comps(), b.comps()) && all_same(a.graphs(), b.graphs())
    }
}

fn all_same<'a, T: PartialEq + 'a>(
    a: impl Iterator<Item = &'a Arc<T>>,
    mut b: impl Iterator<Item = &'a Arc<T>>,
) -> bool {
    let mut a = a;
    a.all(|a| b.next().is_some_and(|b| Arc::ptr_eq(a, b) || a == b)) && b.next().is_none()
}

impl Audible {
    fn of(project: &Arc<Project>, comp: CompId, looks: &HashMap<String, u64>) -> Self {
        let mut comps = BTreeMap::new();
        let (mut asked, mut next) = (BTreeSet::from([comp]), vec![comp]);
        while let Some(comp) = next.pop().and_then(|id| project.comp(id)) {
            let mut heard = Vec::new();
            for layer in comp.layers().filter(|l| comp.is_sound_on(l) && project.has_sound(&l.kind)) {
                if let LayerKind::Comp { comp } = layer.kind
                    && asked.insert(comp)
                {
                    next.push(comp);
                }
                let path = layer.kind.media().and_then(|m| project.media_item(m)).map(|m| m.path.clone());
                heard.push(Heard {
                    layer: layer.id,
                    kind: layer.kind.clone(),
                    file: path.map(|p| {
                        let look = looks.get(&p).copied().unwrap_or(0);
                        (p, look)
                    }),
                    span: layer.span,
                    source_start: layer.source_start.to_bits(),
                    time: layer.time.clone(),
                    fades: layer.fades,
                    place: (layer.track, layer.place),
                    volume: layer.params.get("volume").cloned(),
                });
            }
            comps.insert(comp.id, (comp.fps, comp.range, heard));
        }
        let volumes = comps.values().flat_map(|(_, _, heard)| heard).filter_map(|h| h.volume.as_ref());
        let (followed, has_code) = followed(project, volumes);
        Self { comps, followed, anything: has_code.then(|| Whole(Arc::clone(project))) }
    }
}

/// Every value these ones follow, also through others, and whether there is code in any of them.
fn followed<'a>(
    project: &'a Project,
    volumes: impl Iterator<Item = &'a Prop>,
) -> (Vec<(Address, Option<Fps>, Prop)>, bool) {
    let mut next: Vec<&Prop> = volumes.collect();
    let (mut seen, mut out, mut has_code) = (HashSet::new(), Vec::new(), false);
    while let Some(prop) = next.pop() {
        has_code |= prop.expression.is_some();
        for driver in &prop.drivers {
            let Some(source) = project.prop(&driver.source).filter(|_| seen.insert(&driver.source)) else { continue };
            out.push((driver.source.clone(), project.fps_of(driver.source.owner), source.clone()));
            next.push(source);
        }
    }
    (out, has_code)
}
