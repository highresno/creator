//! Light copies: films that are too heavy to play and jump in get a smaller ProRes beside the app, made while he works.
//! Only the viewer uses them. The export always reads the original.

use crate::convert::{to_rgba, to_yuv};
use crate::decode::scaled;
use crate::details::{Details, look_into};
use crate::error::MediaError;
use crate::picture::{Chroma, Layout, Picture};
use crate::reader::PictureReader;
use crate::writer::{FilmColor, FilmKind, FilmSpec, FilmWriter, encoder_format};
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

/// Reads a little of the film and takes the time.
pub fn weigh(path: &Path, details: &Details) -> Result<Weight, MediaError> {
    let (Some(fps), Some(facts)) = (details.facts.fps, &details.picture) else {
        return Ok(Weight { picture: 0.0, jump: 0.0 });
    };
    let mut reader = PictureReader::open(path, fps)?;
    // The first pictures wait for the decoder's threads to fill up; they do not count.
    let warm = Frame((facts.frames - 1).min(8));
    reader.picture(warm)?;
    let count = (facts.frames - 1 - warm.0).clamp(0, 32);
    let start = Instant::now();
    for n in 1..=count {
        reader.picture(warm + Frame(n))?;
    }
    let picture = start.elapsed().as_secs_f64() / count.max(1) as f64;
    let start = Instant::now();
    let places = [70, 20, 90, 45];
    for part in places {
        reader.picture(Frame(facts.frames * part / 100))?;
    }
    Ok(Weight { picture, jump: start.elapsed().as_secs_f64() / places.len() as f64 })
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

/// Makes and keeps light copies, on a thread of its own.
pub struct LightCopies {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

struct Shared {
    folder: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    films: HashMap<PathBuf, CopyState>,
    /// The film, and whether to make a copy even when it is light.
    queue: VecDeque<(PathBuf, bool)>,
    paused: bool,
    closing: bool,
}

impl LightCopies {
    /// `folder` is the app's own and holds nothing else.
    pub fn new(folder: &Path) -> Result<Self, MediaError> {
        std::fs::create_dir_all(folder).map_err(|e| MediaError::disk(folder, &e))?;
        // What was left when the app was shut down in the middle of a copy.
        for path in files_in(folder)?.filter(|p| p.extension().is_some_and(|e| e == "part")) {
            let _ = std::fs::remove_file(path);
        }
        let shared = Arc::new(Shared { folder: folder.to_owned(), state: Mutex::default(), changed: Condvar::new() });
        let own = shared.clone();
        let worker = std::thread::Builder::new().name("light copies".into()).spawn(move || own.work());
        let worker = worker.map_err(|e| MediaError::Disk(format!("a thread for light copies: {e}")))?;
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
        let known = state.films.get(film);
        if known.is_none() || always && known == Some(&CopyState::NotNeeded) {
            state.films.insert(film.to_owned(), CopyState::Waiting);
            state.queue.push_back((film.to_owned(), always));
            self.shared.changed.notify_all();
        }
    }

    pub fn state(&self, film: &Path) -> CopyState {
        self.shared.lock().films.get(film).cloned().unwrap_or(CopyState::Unknown)
    }

    /// The copy, when it is ready.
    pub fn ready(&self, film: &Path) -> Option<PathBuf> {
        match self.shared.lock().films.get(film) {
            Some(CopyState::Ready(copy)) => Some(copy.clone()),
            _ => None,
        }
    }

    /// Stands still while he plays, so the PC has its strength for that.
    pub fn pause(&self, paused: bool) {
        self.shared.lock().paused = paused;
        self.shared.changed.notify_all();
    }

    /// Forgets what is known about a film: it was changed, or could not be read and is back.
    pub fn forget(&self, film: &Path) {
        let mut state = self.shared.lock();
        // One that is being made is let go by the worker, which looks here after each picture.
        state.films.remove(film);
        state.queue.retain(|(path, _)| path != film);
    }

    /// Removes the copies that were not used for longest until they take at most `most_bytes`. Those in use now stay.
    pub fn tidy(&self, most_bytes: u64) -> Result<(), MediaError> {
        let state = self.shared.lock();
        let used = |path: &Path| state.films.values().any(|s| matches!(s, CopyState::Ready(p) if p == path));
        let mut all: Vec<(SystemTime, u64, PathBuf)> = files_in(&self.shared.folder)?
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
        while let Some((film, always)) = self.next() {
            let result = self.look_after(&film, always);
            let mut state = self.lock();
            // Forgotten meanwhile: then nobody wants to know.
            if let Some(place) = state.films.get_mut(&film) {
                *place = result.unwrap_or_else(CopyState::Failed);
            }
        }
    }

    fn next(&self) -> Option<(PathBuf, bool)> {
        let mut state = self.lock();
        loop {
            if state.closing {
                return None;
            }
            if !state.paused
                && let Some(next) = state.queue.pop_front()
            {
                return Some(next);
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn look_after(&self, film: &Path, always: bool) -> Result<CopyState, MediaError> {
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
        if !always && !weigh(film, &details)?.is_heavy(fps) {
            return Ok(CopyState::NotNeeded);
        }
        make(film, &details, &copy, |part| self.go_on(film, part)).map(CopyState::Ready)
    }

    /// Between two pictures: tells how far it is, waits while paused, and says whether to go on.
    fn go_on(&self, film: &Path, part: f32) -> bool {
        let mut state = self.lock();
        loop {
            let closing = state.closing;
            match state.films.get_mut(film) {
                Some(place) if !closing => *place = CopyState::Making(part),
                _ => return false,
            }
            if !state.paused {
                return true;
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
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
    let mut file = File::open(film).map_err(disk)?;
    let about = file.metadata().map_err(disk)?;
    let changed = about.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok());
    let mut bytes = Vec::new();
    bytes.extend(RECIPE.to_le_bytes());
    bytes.extend(about.len().to_le_bytes());
    bytes.extend(changed.unwrap_or_default().as_secs().to_le_bytes());
    file.by_ref().take(PART).read_to_end(&mut bytes).map_err(disk)?;
    file.seek(SeekFrom::Start(about.len().saturating_sub(PART))).map_err(disk)?;
    file.take(PART).read_to_end(&mut bytes).map_err(disk)?;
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
    };
    let mut writer = FilmWriter::create(copy, &spec)?;
    let mut scaler = None;
    for n in 0..facts.frames {
        if !go_on(n as f32 / facts.frames as f32) {
            return Err(MediaError::Canceled);
        }
        writer.push_frame(lighter(&*reader.picture(Frame(n))?, &spec, details, &mut scaler)?)?;
    }
    writer.finish()
}

/// Even numbers, never larger than the film, at least what the encoder takes.
fn copy_size(size: [u32; 2]) -> [u32; 2] {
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
    let chroma = if spec.alpha { Chroma::Full } else { Chroma::Half };
    let coding = details.picture.as_ref().map(|p| p.coding).unwrap_or_default();
    to_yuv(&small, chroma, spec.alpha, coding)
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
