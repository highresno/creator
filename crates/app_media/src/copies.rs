//! Light copies: films that are too heavy to play and jump in get a smaller ProRes beside the app, made while he works.
//! Only the viewer uses them. The export always reads the original.

use crate::convert::{to_rgba, to_yuv};
use crate::decode::scaled;
use crate::details::{Details, look_into};
use crate::encoders::encoder_format;
use crate::error::MediaError;
use crate::film_spec::{FilmColor, FilmKind, FilmSpec, Squeeze};
use crate::picture::{Layout, Picture};
use crate::reader::PictureReader;
use crate::sequence::files_of;
use crate::writer::FilmWriter;
use app_media_ffi::Scaler;
use app_project::MediaKind;
use app_time::{Fps, Frame};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime};

/// Part of the copy's name. Raise it when copies are made another way, and old ones are no longer used.
const RECIPE: u64 = 1;
/// The longest side of a copy.
const LONGEST: u32 = 1920;

/// How much work a film is on this very PC. Measured, not guessed from its format.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weight {
    /// Seconds for one picture when playing.
    pub picture: f64,
    /// Seconds for a jump to somewhere else.
    pub jump: f64,
}

impl Weight {
    /// Two such films on top of each other must still play, and dragging the playhead must feel like following it.
    pub fn is_heavy(&self, fps: Fps) -> bool {
        self.picture * fps.per_second() > 0.5 || self.jump > 0.15
    }
}

/// Reads a little of the film and takes the time. `go_on` is asked before each picture, and may take its time.
pub fn weigh(path: &Path, details: &Details, mut go_on: impl FnMut() -> bool) -> Result<Weight, MediaError> {
    let (Some(fps), Some(facts)) = (details.facts.fps, &details.picture) else {
        return Ok(Weight { picture: 0.0, jump: 0.0 });
    };
    let mut reader = PictureReader::open(path, fps)?;
    let mut seconds_for = |frame: Frame| {
        if !go_on() {
            return Err(MediaError::Canceled);
        }
        let start = Instant::now();
        reader.picture(frame).map(|_| start.elapsed().as_secs_f64())
    };
    // The first pictures wait for the decoder's threads to fill up; they do not count.
    let warm = Frame((facts.frames - 1).min(8));
    seconds_for(warm)?;
    let count = (facts.frames - 1 - warm.0).clamp(0, 32);
    let mut playing = 0.0;
    for n in 1..=count {
        playing += seconds_for(warm + Frame(n))?;
    }
    let mut jumping = 0.0;
    let places = [70, 20, 90, 45];
    for part in places {
        jumping += seconds_for(Frame(facts.frames * part / 100))?;
    }
    Ok(Weight { picture: playing / count.max(1) as f64, jump: jumping / places.len() as f64 })
}

#[derive(Debug, Clone, PartialEq)]
pub enum CopyState {
    /// Nobody has asked about this film.
    Unknown,
    Waiting,
    /// 0 to 1.
    Making(f32),
    Ready(PathBuf),
    /// The film is light enough by itself.
    NotNeeded,
    Failed(MediaError),
}

/// Makes and keeps light copies, on a thread of its own. Dropping it waits for the picture that is being read.
pub struct LightCopies {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

struct Shared {
    folder: PathBuf,
    /// All copies together may take so much.
    most_bytes: u64,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    films: HashMap<PathBuf, Film>,
    queue: VecDeque<PathBuf>,
    clock: u64,
    paused: bool,
    closing: bool,
}

struct Film {
    state: CopyState,
    /// Make a copy even when it is light.
    always: bool,
    /// Another number when it was forgotten and asked for again: what was found out before is about an old film.
    born: u64,
}

/// One film at one time.
struct Job {
    film: PathBuf,
    born: u64,
}

impl LightCopies {
    /// `folder` is the app's own and holds nothing else.
    pub fn new(folder: &Path, most_bytes: u64) -> Result<Self, MediaError> {
        std::fs::create_dir_all(folder).map_err(|e| MediaError::disk(folder, &e))?;
        // What was left when the app was shut down in the middle of a copy.
        for path in files_in(folder)?.filter(|p| p.extension().is_some_and(|e| e == "part")) {
            let _ = std::fs::remove_file(path);
        }
        let shared = Arc::new(Shared {
            folder: folder.to_owned(),
            most_bytes,
            state: Mutex::default(),
            changed: Condvar::new(),
        });
        let own = shared.clone();
        let worker = crate::thread("light copies", move || own.work())?;
        Ok(Self { shared, worker: Some(worker) })
    }

    /// Asks for a copy if the film turns out to be heavy. Asking again costs nothing.
    pub fn want(&self, film: &Path) {
        self.ask(film, false);
    }

    /// Asks for a copy whether it is heavy or not.
    pub fn want_always(&self, film: &Path) {
        self.ask(film, true);
    }

    fn ask(&self, film: &Path, always: bool) {
        let mut state = self.shared.lock();
        if let Some(known) = state.films.get_mut(film) {
            // The one at work looks at `always` when it has weighed the film.
            known.always |= always;
            if !always || known.state != CopyState::NotNeeded {
                return;
            }
        }
        state.clock += 1;
        let born = state.clock;
        state.films.insert(film.to_owned(), Film { state: CopyState::Waiting, always, born });
        state.queue.push_back(film.to_owned());
        self.shared.changed.notify_all();
    }

    pub fn state(&self, film: &Path) -> CopyState {
        self.shared.lock().films.get(film).map_or(CopyState::Unknown, |f| f.state.clone())
    }

    /// The copy, when it is ready.
    pub fn ready(&self, film: &Path) -> Option<PathBuf> {
        match self.shared.lock().films.get(film).map(|f| &f.state) {
            Some(CopyState::Ready(copy)) => Some(copy.clone()),
            _ => None,
        }
    }

    /// Stands still while he plays, so the PC has its strength for that.
    pub fn pause(&self, paused: bool) {
        self.shared.lock().paused = paused;
        self.shared.changed.notify_all();
    }

    pub fn is_paused(&self) -> bool {
        self.shared.lock().paused
    }

    /// Forgets what is known about a film: it was changed, or could not be read and is back.
    pub fn forget(&self, film: &Path) {
        let mut state = self.shared.lock();
        // One that is being made is let go by the worker, which looks here after each picture.
        state.films.remove(film);
        state.queue.retain(|path| path != film);
        // Also while it waits, with the film open.
        self.shared.changed.notify_all();
    }

    /// Removes the copies that were not used for longest until they take at most `most_bytes`. Those in use now stay.
    pub fn tidy(&self, most_bytes: u64) -> Result<(), MediaError> {
        self.shared.tidy(most_bytes)
    }
}

impl Drop for LightCopies {
    fn drop(&mut self) {
        self.shared.lock().closing = true;
        self.shared.changed.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn files_in(folder: &Path) -> Result<impl Iterator<Item = PathBuf> + use<>, MediaError> {
    let entries = std::fs::read_dir(folder).map_err(|e| MediaError::disk(folder, &e))?;
    Ok(entries.filter_map(|e| Some(e.ok()?.path())))
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        while let Some(job) = self.next() {
            let result = self.look_after(&job);
            {
                let mut state = self.lock();
                // Forgotten meanwhile: then nobody wants to know.
                if let Some(film) = state.film(&job) {
                    film.state = result.unwrap_or_else(CopyState::Failed);
                }
            }
            if let Err(why) = self.tidy(self.most_bytes) {
                log::warn!("old light copies stay: {why}");
            }
        }
    }

    fn tidy(&self, most_bytes: u64) -> Result<(), MediaError> {
        let state = self.lock();
        let used = |path: &Path| state.films.values().any(|f| matches!(&f.state, CopyState::Ready(p) if p == path));
        let mut all: Vec<(SystemTime, u64, PathBuf)> = files_in(&self.folder)?
            .filter(|p| p.extension().is_some_and(|e| e == "mov"))
            .filter_map(|p| p.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), p))))
            .collect();
        all.sort();
        let mut bytes: u64 = all.iter().map(|(_, size, _)| size).sum();
        for (_, size, path) in all {
            if bytes <= most_bytes {
                break;
            }
            if !used(&path) && std::fs::remove_file(&path).is_ok() {
                bytes -= size;
            }
        }
        Ok(())
    }

    fn next(&self) -> Option<Job> {
        let mut state = self.lock();
        loop {
            if state.closing {
                return None;
            }
            if !state.paused
                && let Some(film) = state.queue.pop_front()
            {
                let born = state.films.get(&film).map_or(0, |f| f.born);
                return Some(Job { film, born });
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn look_after(&self, job: &Job) -> Result<CopyState, MediaError> {
        let film = &*job.film;
        let copy = self.folder.join(format!("{:016x}.mov", fingerprint(film)?));
        let details = look_into(film)?;
        if copy.exists() && fits(&copy, &details) {
            // Its age is when it was last used.
            let _ = File::options().write(true).open(&copy).and_then(|f| f.set_modified(SystemTime::now()));
            return Ok(CopyState::Ready(copy));
        }
        let Some(fps) = details.facts.fps.filter(|_| details.facts.kind == MediaKind::Video) else {
            return Ok(CopyState::NotNeeded);
        };
        let is_wanted = || self.lock().film(job).is_some_and(|f| f.always);
        if !is_wanted() && !weigh(film, &details, || self.go_on(job, None))?.is_heavy(fps) && !is_wanted() {
            return Ok(CopyState::NotNeeded);
        }
        make(film, &details, &copy, |part| self.go_on(job, Some(part))).map(CopyState::Ready)
    }

    /// Between two pictures: tells how far it is, waits while paused, and says whether to go on.
    fn go_on(&self, job: &Job, part: Option<f32>) -> bool {
        let mut state = self.lock();
        loop {
            let closing = state.closing;
            match (state.film(job), part) {
                (Some(film), Some(part)) if !closing => film.state = CopyState::Making(part),
                (Some(_), None) if !closing => {}
                _ => return false,
            }
            if !state.paused {
                return true;
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl State {
    /// What is known about a film, if it is still the same one.
    fn film(&mut self, job: &Job) -> Option<&mut Film> {
        self.films.get_mut(&job.film).filter(|f| f.born == job.born)
    }
}

fn fits(copy: &Path, details: &Details) -> bool {
    let frames = |d: &Details| d.picture.as_ref().map(|p| p.frames);
    look_into(copy).is_ok_and(|c| c.facts.fps == details.facts.fps && frames(&c) == frames(details))
}

/// Knows a film again when it is moved or renamed, and sees when it is another one.
fn fingerprint(film: &Path) -> Result<u64, MediaError> {
    const PART: u64 = 1 << 16;
    let disk = |e| MediaError::disk(film, &e);
    let files = files_of(film);
    let first = files.first().map_or(film, PathBuf::as_path);
    let mut file = File::open(first).map_err(disk)?;
    let about = file.metadata().map_err(disk)?;
    let changed = about.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok());
    let mut bytes = Vec::new();
    bytes.extend(RECIPE.to_le_bytes());
    bytes.extend(about.len().to_le_bytes());
    bytes.extend(changed.unwrap_or_default().as_secs().to_le_bytes());
    file.by_ref().take(PART).read_to_end(&mut bytes).map_err(disk)?;
    file.seek(SeekFrom::Start(about.len().saturating_sub(PART))).map_err(disk)?;
    file.take(PART).read_to_end(&mut bytes).map_err(disk)?;
    for path in files.iter().skip(1) {
        // A picture that is not there is a hole in the film: when it comes it is another film.
        let about = path.metadata().ok();
        let changed = about.as_ref().and_then(|a| a.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok());
        bytes.extend(about.map_or(0, |a| a.len()).to_le_bytes());
        bytes.extend(changed.unwrap_or_default().as_secs().to_le_bytes());
    }
    // FNV-1a: the same in every version of the app.
    let hash = |hash: u64, byte: &u8| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
    Ok(bytes.iter().fold(0xcbf2_9ce4_8422_2325, hash))
}

/// Frame `n` of the copy is frame `n` of the film. It has no sound: that is always read from the film itself.
fn make(
    film: &Path,
    details: &Details,
    copy: &Path,
    mut go_on: impl FnMut(f32) -> bool,
) -> Result<PathBuf, MediaError> {
    let (Some(facts), Some(fps)) = (&details.picture, details.facts.fps) else {
        return Err(MediaError::Impossible("a light copy of something without pictures".into()));
    };
    let mut reader = PictureReader::open(film, fps)?;
    let first = reader.picture(Frame(0))?;
    let spec = FilmSpec {
        size: copy_size(first.size()),
        fps,
        kind: if facts.alpha { FilmKind::Prores4444 } else { FilmKind::Prores422Proxy },
        alpha: facts.alpha,
        // Only a label: a copy is read with the coding and the profile of its film.
        color: FilmColor::Rec709,
        sound: None,
        squeeze: Squeeze::default(),
        deep: true,
    };
    let mut writer = FilmWriter::create(copy, &spec, true)?;
    let mut scaler = None;
    for n in 0..facts.frames {
        if !go_on(n as f32 / facts.frames as f32) {
            return Err(MediaError::Canceled);
        }
        writer.push_frame(lighter(&*reader.picture(Frame(n))?, &spec, details, &mut scaler)?)?;
    }
    writer.finish()
}

/// How large a copy of a film is that is only played. Even numbers, never larger than the film, at least what the encoder
/// takes.
pub fn copy_size(size: [u32; 2]) -> [u32; 2] {
    let part = (f64::from(LONGEST) / f64::from(size[0].max(size[1]).max(1))).min(1.0);
    size.map(|n| ((f64::from(n) * part / 2.0).round() as u32 * 2).max(16))
}

fn lighter(
    picture: &Picture,
    spec: &FilmSpec,
    details: &Details,
    scaler: &mut Option<Scaler>,
) -> Result<app_media_ffi::ffmpeg::frame::Video, MediaError> {
    if let (Some(frame), Layout::Yuv { .. }) = (picture.frame(), picture.layout()) {
        return scaled(frame, encoder_format(spec), spec.size, scaler);
    }
    // Turned pictures and films in RGB take the long way round.
    let small = to_rgba(picture).resized(spec.size);
    let coding = details.picture.as_ref().map(|p| p.coding).unwrap_or_default();
    to_yuv(&small, encoder_format(spec), coding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_is_heavy_when_it_plays_or_jumps_badly() {
        let heavy = |picture, jump| Weight { picture, jump }.is_heavy(Fps::FPS_25);
        assert!(!heavy(0.010, 0.040));
        assert!(heavy(0.030, 0.040));
        assert!(heavy(0.010, 0.400));
    }

    #[test]
    fn copies_are_even_and_never_larger() {
        assert_eq!(copy_size([3840, 2160]), [1920, 1080]);
        assert_eq!(copy_size([4096, 2160]), [1920, 1012]);
        assert_eq!(copy_size([1080, 1920]), [1080, 1920]);
        assert_eq!(copy_size([2160, 3840]), [1080, 1920]);
        assert_eq!(copy_size([101, 57]), [102, 58]);
    }
}
