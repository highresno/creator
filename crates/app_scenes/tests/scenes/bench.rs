use app_media::{MediaError, Picture};
use app_project::{MediaItem, Place, ScenePass, Store};
use app_render::{MediaPictures, NoMedia};
use app_scenes::{SceneFacts, SceneLink, SceneProgram, SceneSetup, WithScenes};
use app_time::Frame;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Bench {
    pub dir: tempfile::TempDir,
    pub python: PathBuf,
    pub file: PathBuf,
}

impl Bench {
    pub fn new() -> Option<Self> {
        let Some(python) = std::env::var_os("SCENE_LIBRARY").map(PathBuf::from) else {
            eprintln!("no SCENE_LIBRARY: not tested against a real 3D program");
            return None;
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("scenes.blend");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scenes/scenes.py");
        let made = Command::new(&python).arg(script).arg(&file).output().unwrap();
        assert!(file.is_file(), "{}", String::from_utf8_lossy(&made.stderr));
        Some(Self { dir, python, file })
    }

    pub fn setup(&self) -> SceneSetup {
        SceneSetup {
            folder: self.dir.path().join("app"),
            signs: Some(self.dir.path().join("signs")),
            program: Some(SceneProgram::library(&self.python)),
            most_bytes: 1 << 28,
        }
    }

    pub fn link(&self) -> Arc<SceneLink> {
        Arc::new(SceneLink::start(self.setup()).unwrap())
    }

    /// The scene as it is in a project.
    pub fn item(&self, facts: &SceneFacts, camera: Option<&str>, pass: ScenePass) -> Arc<MediaItem> {
        let mut store = Store::default();
        let new = facts.media(&self.file, camera.map(Into::into), pass);
        let id = store.edit("media.import", Place::default(), |e| Ok(e.add_scenes(vec![new], None, 0)[0])).unwrap();
        store.project().media_item(id).unwrap().clone()
    }

    pub fn count(&self, camera: Option<&str>, pass: ScenePass) -> Arc<MediaItem> {
        self.item(&count_facts(), camera, pass)
    }

    /// Ends the program without a window as a crash would.
    pub fn crash(&self) -> bool {
        let script = self.dir.path().join("app/scene_link/maker.py");
        // The path is in a folder of this test alone, so what is found is what this test started.
        let found = Command::new("pgrep").arg("-f").arg(script).output().unwrap().stdout;
        let own = String::from_utf8(found).unwrap();
        let ended = |id: &str| Command::new("kill").args(["-KILL", id]).status().unwrap().success();
        own.split_whitespace().filter(|id| ended(id)).count() > 0
    }
}

pub fn count_facts() -> SceneFacts {
    SceneFacts {
        name: "Count".into(),
        cameras: vec!["Front".into(), "Away".into()],
        size: [64, 36],
        fps: app_time::Fps::new(24000, 1001).unwrap(),
        first: 101,
        last: 140,
        clear: true,
        agx: true,
    }
}

pub fn viewer(link: &Arc<SceneLink>) -> WithScenes {
    WithScenes::new(Arc::new(NoMedia), link.clone())
}

/// Files as the export wants them: right or not at all.
struct Strict;

impl MediaPictures for Strict {
    fn picture(&self, _: &MediaItem, _: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        None
    }
    fn is_strict(&self) -> bool {
        true
    }
}

pub fn film(link: &Arc<SceneLink>) -> WithScenes {
    WithScenes::new(Arc::new(Strict), link.clone())
}

pub fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(found) = ready() {
            return found;
        }
        assert!(began.elapsed() < Duration::from_secs(60), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Asks as the window does, again and again.
pub fn seen(pictures: &WithScenes, item: &MediaItem, frame: i64) -> Result<Arc<Picture>, MediaError> {
    wait("a picture", || pictures.picture(item, Frame(frame)))
}

pub fn at(picture: &Picture, x: usize, y: usize) -> [f32; 4] {
    let row = picture.plane(0).unwrap().row(y, 8);
    let pixel = &row[x * 8..x * 8 + 8];
    std::array::from_fn(|i| half::f16::from_le_bytes([pixel[i * 2], pixel[i * 2 + 1]]).to_f32())
}

/// A quick picture has its noise taken away, which moves its light a little: less than half of what a frame adds.
pub fn near(is: [f32; 4], wanted: [f32; 4]) {
    within(is, wanted, 0.004);
}

/// A finished one is what the scene says, as exactly as its numbers can.
pub fn exact(is: [f32; 4], wanted: [f32; 4]) {
    within(is, wanted, 0.001);
}

fn within(is: [f32; 4], wanted: [f32; 4], most: f32) {
    let far = is.iter().zip(wanted).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(far <= most * wanted[0].max(1.0), "{is:?} should be {wanted:?}");
}

/// What "Count" shows on its left half in the frame with this number.
pub fn counted(number: i64) -> [f32; 4] {
    let light = number as f32 / 100.0;
    [light, light / 2.0, light / 4.0, 1.0]
}
