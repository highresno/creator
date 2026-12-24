//! A project to listen to, and files that are not there but known sample by sample.

use app_audio::{MixInput, SoundSource};
use app_media::{Channel, MediaError, SoundFacts};
use app_project::{
    Address, CompId, Edit, EditError, LayerId, LayerKind, MediaFacts, MediaId, MediaItem, MediaKind, Name, Place, Span,
    Store, TrackId, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The rate and what is done are in the path: "48000 count", "44100 tone", "48000 one", "gone".
#[derive(Default)]
pub struct Files {
    /// The disk is not there now.
    pub away: AtomicBool,
}

/// What a file that is not there says.
pub fn missing() -> MediaError {
    MediaError::Missing("it is gone".to_owned())
}

pub const SECONDS: u64 = 36_000;

/// What the file holds at a sample moment.
pub fn content(path: &str, rate: u32, at: u64) -> f32 {
    match path.split(' ').nth(1) {
        // Tells which sample it is, for a day: only the same sample has the same number.
        Some("count") => (at % 1_000_003) as f32 / 1_000_003.0,
        Some("tone") => ((at as f64 / f64::from(rate) * 440.0 * std::f64::consts::TAU).sin() * 0.5) as f32,
        // One click at the start of every second.
        Some("clicks") => f32::from(u8::from(at.is_multiple_of(u64::from(rate)))),
        // So large that two of them together are no number any more.
        Some("damaged") => f32::MAX,
        Some("damaged_down") => f32::MIN,
        _ => 1.0,
    }
}

impl SoundSource for Files {
    fn facts(&self, media: &MediaItem) -> Result<Arc<SoundFacts>, MediaError> {
        if self.away.load(Ordering::Relaxed) {
            return Err(missing());
        }
        let hz = media.path.split(' ').next().and_then(|r| r.parse().ok()).ok_or_else(missing)?;
        let moments = SECONDS as i64 * i64::from(hz);
        Ok(Arc::new(SoundFacts { format: "test".into(), rate: hz, channels: vec![Channel::Center], moments }))
    }

    fn read(&self, media: &MediaItem, first: i64, out: &mut [f32]) -> Result<(), MediaError> {
        let facts = self.facts(media)?;
        assert!(!media.path.ends_with("panic"), "as a library on a damaged file");
        assert!(first >= 0 && first + out.len() as i64 <= facts.moments, "asked for more than there is");
        for (to, at) in out.iter_mut().zip(first..) {
            *to = content(&media.path, facts.rate, at as u64);
        }
        Ok(())
    }

    fn forget(&self, _: &MediaItem) {}
}

pub struct Scene {
    pub store: Store,
    pub comp: CompId,
}

pub fn span(start: i64, end: i64) -> Span {
    Span { start: Frame(start), end: Frame(end) }
}

pub fn sound_facts() -> MediaFacts {
    MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: SECONDS as f64, has_sound: true }
}

impl Scene {
    pub fn new(fps: Fps, length: i64) -> Self {
        let mut store = Store::default();
        let make = |e: &mut Edit<'_>| Ok(e.add_comp(Name::own("Main"), [64, 64], fps, Frame(length)));
        let comp = store.edit("setup", Place::default(), make).unwrap();
        Self { store, comp }
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    pub fn file(&mut self, path: &str) -> MediaId {
        self.edit(|e| Ok(e.add_media(path, path, sound_facts())))
    }

    pub fn track(&self, comp: CompId) -> TrackId {
        self.store.project().comp(comp).unwrap().tracks[0].id
    }

    pub fn layer(&mut self, comp: CompId, kind: LayerKind, at: Span) -> LayerId {
        let track = self.track(comp);
        self.edit(|e| e.add_layer(comp, track, at, kind, Name::own("Layer")))
    }

    /// A file in the main comp.
    pub fn sound(&mut self, path: &str, at: Span) -> LayerId {
        let media = self.file(path);
        self.layer(self.comp, LayerKind::Audio { media }, at)
    }

    pub fn volume(&mut self, layer: LayerId, value: f64) {
        self.edit(|e| e.change_value(&Address::layer(layer, "volume"), Frame(0), &Value::Number(value), false));
    }

    pub fn input(&self) -> MixInput {
        MixInput { project: Arc::clone(self.store.project()), expressions: None, comp: self.comp, solo: None }
    }
}
