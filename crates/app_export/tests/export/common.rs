//! A comp with sound, and a stand-in for the engine whose pictures say which frame they are.

use app_audio::SoundSource;
use app_export::{Export, ExportError, ExportPlan, PictureAsk, PictureFault, PictureSource};
use app_media::{Channel, FilmColor, FilmKind, MediaError, RgbaImage, SoundFacts};
use app_project::{
    CompId, Edit, EditError, LayerId, LayerKind, MediaFacts, MediaId, MediaItem, MediaKind, Name, Place, Span, Store,
};
use app_time::{Fps, Frame};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;
use tempfile::TempDir;

pub const SIZE: [u32; 2] = [96, 64];

pub fn span(start: i64, end: i64) -> Span {
    Span { start: Frame(start), end: Frame(end) }
}

/// Every frame has colours and alpha of its own.
pub fn painted(frame: i64) -> RgbaImage {
    let mut image = RgbaImage::new(SIZE);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let (x, y) = (i as i64 % i64::from(SIZE[0]), i as i64 / i64::from(SIZE[0]));
        let part = |n: i64| 8000 + (n.rem_euclid(6) * 8000) as u16;
        let alpha = ((x * 640 + y * 11 + frame * 1000) % 65_536) as u16;
        *pixel = [part(x / 16 + frame), part(y / 16 + frame * 2), part(frame), alpha];
    }
    image
}

/// How far two pictures are from each other: the average over all colours.
pub fn distance(a: &RgbaImage, b: &RgbaImage) -> f64 {
    assert_eq!(a.size, b.size);
    let each = a.pixels.iter().zip(&b.pixels);
    let sum: f64 = each.map(|(a, b)| (0..3).map(|c| f64::from(a[c].abs_diff(b[c]))).sum::<f64>()).sum();
    sum / (a.pixels.len() * 3) as f64
}

/// Paints. Can stop at a frame: with a fault, by breaking down, or waiting for a word from the test.
#[derive(Default)]
pub struct Painter {
    pub fault_at: Option<i64>,
    pub panic_at: Option<i64>,
    pub wait_at: Option<(i64, SyncSender<()>, Receiver<()>)>,
    pub wrong_size: bool,
    /// Those that are begun and not taken, and the most there ever were.
    pub begun: VecDeque<i64>,
    pub most_begun: Arc<AtomicUsize>,
}

impl PictureSource for Painter {
    fn begin(&mut self, ask: &PictureAsk<'_>) -> Result<(), PictureFault> {
        self.begun.push_back(ask.frame.floor() as i64);
        self.most_begun.fetch_max(self.begun.len(), Ordering::Relaxed);
        Ok(())
    }

    fn take(&mut self) -> Result<RgbaImage, PictureFault> {
        let frame = self.begun.pop_front().unwrap();
        assert!(self.panic_at != Some(frame), "as when the engine breaks down");
        if self.fault_at == Some(frame) {
            return Err(PictureFault::Engine("no memory left on the graphics card".into()));
        }
        if let Some((at, here, go)) = &self.wait_at
            && *at == frame
        {
            here.send(()).unwrap();
            let _ = go.recv_timeout(Duration::from_secs(20));
        }
        if self.wrong_size {
            return Ok(RgbaImage::new([32, 32]));
        }
        Ok(painted(frame))
    }
}

/// A painter that stops at a frame, the word that it is there, and the way to let it go on.
pub fn waiting(at: i64) -> (Painter, Receiver<()>, SyncSender<()>) {
    let ((here, is_here), (go, may_go)) = (sync_channel(1), sync_channel(1));
    (Painter { wait_at: Some((at, here, may_go)), ..Painter::default() }, is_here, go)
}

/// Sound that says which sample moment it is, and that 24 bits hold exactly.
pub fn heard(moment: i64) -> f32 {
    ((moment * 7919) % 8_000_000) as f32 / 8_388_608.0
}

/// Files with that sound. One with "bad" in its name can not be read after its first second.
pub struct Sounds;

impl SoundSource for Sounds {
    fn facts(&self, _: &MediaItem) -> Result<Arc<SoundFacts>, MediaError> {
        let channels = vec![Channel::Center];
        Ok(Arc::new(SoundFacts { format: "test".into(), rate: 48_000, channels, moments: 48_000 * 3600 }))
    }

    fn read(&self, media: &MediaItem, first: i64, out: &mut [f32]) -> Result<(), MediaError> {
        if media.path.contains("bad") && first + out.len() as i64 > 48_000 {
            return Err(MediaError::Damaged("a hole in the file".into()));
        }
        out.iter_mut().zip(first..).for_each(|(to, at)| *to = heard(at));
        Ok(())
    }

    fn forget(&self, _: &MediaItem) {}
}

pub struct Scene {
    pub store: Store,
    pub comp: CompId,
    pub dir: TempDir,
}

impl Scene {
    pub fn new(fps: Fps, length: i64) -> Self {
        let mut store = Store::default();
        let make = |e: &mut Edit<'_>| Ok(e.add_comp(Name::own("Main"), SIZE, fps, Frame(length)));
        let comp = store.edit("setup", Place::default(), make).unwrap();
        Self { store, comp, dir: tempfile::tempdir().unwrap() }
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    pub fn file(&mut self, path: &Path) -> MediaId {
        let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 3600.0, has_sound: true };
        let path = path.to_str().unwrap().to_owned();
        self.edit(|e| Ok(e.add_media("file", &path, facts)))
    }

    pub fn layer(&mut self, comp: CompId, kind: LayerKind, at: Span) -> LayerId {
        let track = self.store.project().comp(comp).unwrap().tracks[0].id;
        self.edit(|e| e.add_layer(comp, track, at, kind, Name::own("Layer")))
    }

    /// Sound in the main comp, from a file that is on the disk.
    pub fn sound(&mut self, name: &str, at: Span) -> LayerId {
        let path = self.path(name);
        std::fs::write(&path, "sound").unwrap();
        let media = self.file(&path);
        self.layer(self.comp, LayerKind::Audio { media }, at)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn plan(&self) -> ExportPlan {
        ExportPlan {
            project: Arc::clone(self.store.project()),
            expressions: None,
            comp: self.comp,
            output: None,
            divide: 1,
            range: None,
            sound: true,
            path: self.path("film.mov"),
            replace: false,
            kind: FilmKind::Prores4444,
            alpha: true,
            color: FilmColor::Rec709,
            squeeze: Default::default(),
            deep: true,
        }
    }

    /// What lies beside the project's own files.
    pub fn films(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.dir.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
        let mut films: Vec<_> = all.filter(|n| n.contains(".mov")).collect();
        films.sort();
        films
    }
}

pub fn start(plan: ExportPlan, painter: Painter) -> Result<Export, ExportError> {
    Export::start(plan, Box::new(painter), Arc::new(Sounds))
}

pub fn export(plan: ExportPlan) -> Result<PathBuf, ExportError> {
    start(plan, Painter::default())?.wait()
}
