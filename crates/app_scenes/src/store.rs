//! Finished pictures on the disk, so a scene that has not changed is never made twice, also after a restart.
//!
//! `pictures/<file>/<state>/<view>/<frame>.exr`. All but the frame are fingerprints. A state is what was in the file at
//! one time: `d..` as it lay on the disk, anything else a copy of something that was not saved.

use crate::state::Shot;
use app_project::SceneSource;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The longest side of a picture to look at while he works, and how carefully it is made at most.
pub(crate) const PREVIEW_SIDE: u32 = 1280;
pub(crate) const PREVIEW_SAMPLES: u32 = 16;
/// The room all pictures may take. He makes films: this is some minutes in 4K.
const MOST_BYTES: u64 = 100 << 30;
/// So many saved versions of one file keep their pictures: he may go back to the one before.
const VERSIONS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Quality {
    /// Small and with few samples, to place and cut it.
    Preview,
    /// As the scene itself says.
    Final,
}

/// One way to look at a scene.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct View {
    pub scene: String,
    pub camera: Option<String>,
}

impl View {
    pub fn of(source: &SceneSource) -> Self {
        Self { scene: source.scene.clone(), camera: source.camera.clone() }
    }
}

pub(crate) struct Store {
    pictures: PathBuf,
    pub copies: PathBuf,
}

impl Store {
    /// `folder` is the app's own and holds nothing else.
    pub fn open(folder: &Path) -> std::io::Result<Self> {
        let store = Self { pictures: folder.join("pictures"), copies: folder.join("copies") };
        // Copies of unsaved scenes, and what was made from them, belong to a Blender that was open then.
        let _ = fs::remove_dir_all(&store.copies);
        fs::create_dir_all(&store.copies)?;
        fs::create_dir_all(&store.pictures)?;
        for state in folders(&store.pictures).iter().flat_map(|f| folders(f)) {
            if !name_of(&state).starts_with('d') {
                let _ = fs::remove_dir_all(state);
            }
        }
        store.tidy_up();
        Ok(store)
    }

    pub fn copy(&self, state: &str) -> PathBuf {
        self.copies.join(format!("{state}.blend"))
    }

    fn of_state(&self, file: &Path, state: &str) -> PathBuf {
        self.pictures.join(format!("{:016x}", fingerprint(&[&file.to_string_lossy()]))).join(state)
    }

    pub fn path(&self, shot: &Shot) -> PathBuf {
        let quality = match shot.quality {
            Quality::Preview => format!("preview {PREVIEW_SIDE} {PREVIEW_SAMPLES}"),
            Quality::Final => "final".to_owned(),
        };
        let camera = shot.view.camera.as_ref().map_or(String::new(), |c| format!("camera {c}"));
        let view = fingerprint(&[&shot.view.scene, &camera, &quality]);
        self.of_state(&shot.file, &shot.state).join(format!("{view:016x}")).join(format!("{}.exr", shot.frame))
    }

    /// He saved, and nothing had changed since the copy: what was made from the copy is good for the file.
    pub fn becomes(&self, file: &Path, old: &str, new: &str) {
        let (old, new) = (self.of_state(file, old), self.of_state(file, new));
        if !new.exists()
            && old.exists()
            && let Err(e) = fs::rename(old, new)
        {
            log::warn!("finished pictures could not follow a saved scene, they are made again: {e}");
        }
    }

    /// Nobody will ask for this state again.
    pub fn drop_state(&self, file: &Path, state: &str) {
        let _ = fs::remove_file(self.copy(state));
        let _ = fs::remove_dir_all(self.of_state(file, state));
    }

    /// Also while the app is open: he may make many films in one day.
    pub fn tidy_up(&self) {
        self.tidy(MOST_BYTES);
    }

    /// The first picture of a state is about to be made: of the other saved versions of the file only the newest stay.
    /// `is_held` = a film is being made from it.
    pub fn begin_state(&self, file: &Path, state: &str, is_held: impl Fn(&str) -> bool) {
        let own = self.of_state(file, state);
        let Some(all) = own.parent().filter(|_| !own.exists()) else { return };
        let used = |at: &PathBuf| fs::metadata(at).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let mut saved: Vec<_> = folders(all).into_iter().filter(|f| name_of(f).starts_with('d')).collect();
        saved.sort_by_key(|at| std::cmp::Reverse(used(at)));
        for old in saved.into_iter().skip(VERSIONS - 1).filter(|f| !is_held(&name_of(f))) {
            let _ = fs::remove_dir_all(old);
        }
    }

    /// The views that were used longest ago go when there is too much.
    fn tidy(&self, most: u64) {
        let states = folders(&self.pictures).into_iter().flat_map(|f| folders(&f));
        let mut views: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        for view in states.flat_map(|s| folders(&s)) {
            let files = fs::read_dir(&view).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok());
            let (mut newest, mut bytes) = (SystemTime::UNIX_EPOCH, 0);
            for about in files {
                bytes += about.len();
                newest = newest.max(about.modified().unwrap_or(SystemTime::UNIX_EPOCH));
            }
            views.push((newest, bytes, view));
        }
        views.sort();
        let mut all: u64 = views.iter().map(|(_, bytes, _)| bytes).sum();
        for (_, bytes, view) in views {
            if all <= most {
                return;
            }
            let _ = fs::remove_dir_all(view);
            all -= bytes;
        }
    }
}

/// What lies on the disk now, as the name of a state. `None` = the file is not there.
pub(crate) fn state_on_disk(file: &Path) -> Option<String> {
    let about = fs::metadata(file).ok().filter(fs::Metadata::is_file)?;
    let time = about.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    Some(format!("d{:x}-{:x}", time.as_nanos(), about.len()))
}

fn folders(at: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(at).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| p.is_dir()).collect()
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// FNV-1a, with the ends of the parts in it. The same in every version of the app.
fn fingerprint(parts: &[&str]) -> u64 {
    let bytes = parts.iter().flat_map(|p| p.bytes().chain([0]));
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_views_go_first_and_copies_do_not_outlive_the_app() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let shot = |scene: &str, state: &str| Shot {
            file: Path::new("/a.blend").into(),
            state: state.into(),
            view: View { scene: scene.into(), camera: None },
            frame: 7,
            quality: Quality::Final,
        };
        let shots = [shot("old", "d1"), shot("new", "d1"), shot("new", "abc")];
        for (n, shot) in shots.iter().enumerate() {
            let path = store.path(shot);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, [0; 100]).unwrap();
            let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + n as u64);
            fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        }
        let there = |store: &Store| shots.each_ref().map(|s| store.path(s).exists());
        store.tidy(250);
        assert_eq!(there(&store), [false, true, true]);
        let store = Store::open(folder.path()).unwrap();
        assert_eq!(there(&store), [false, true, false]);
        store.becomes(Path::new("/a.blend"), "d1", "d2");
        assert!(store.path(&shot("new", "d2")).exists());
    }

    #[test]
    fn only_the_two_newest_saved_versions_keep_their_pictures() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let file = Path::new("/a.blend");
        let begin = |n: u64, held: &str| {
            let state = format!("d{n}");
            store.begin_state(file, &state, |s| s == held);
            let at = store.of_state(file, &state);
            fs::create_dir_all(at).unwrap();
            // Windows does not open a folder as a file, so its time can not be set: each is truly made after the last.
            std::thread::sleep(std::time::Duration::from_millis(30));
        };
        let there = || [1, 2, 3, 4, 5].map(|n| store.of_state(file, &format!("d{n}")).exists());
        for n in 1..=3 {
            begin(n, "");
        }
        assert_eq!(there(), [false, true, true, false, false]);
        begin(4, "d2");
        assert_eq!(there(), [false, true, true, true, false], "a film is made from the second");
        begin(5, "");
        assert_eq!(there(), [false, false, false, true, true]);
    }
}
