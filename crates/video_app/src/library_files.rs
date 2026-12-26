//! What he keeps for all his projects, on the disk: a folder of his own choice with one folder for each asset, and in it
//! one file for each version. Read when the app opens, written when something in it changes.

use crate::kept_files::set_aside;
use app_commands::Library;
use app_commands::assets::library::About;
use app_commands::assets::{AssetFolder, Kept};
use app_commands::file_names::file_name;
use app_format::{EXTENSION, FileError, write_whole};
use app_labels::text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Beside the versions of an asset: what he has said about it.
const ABOUT: &str = "asset.json";
/// Beside the assets: the folders in the list.
const FOLDERS: &str = "library.json";
/// Where they were before there was a folder of his choice.
const BEFORE: &str = "library";

/// What he deletes goes in here, and can be brought back.
fn deleted() -> &'static str {
    text("asset_place.deleted")
}

/// The folder he chooses may have other things in it. Then the library gets one of its own there.
fn own() -> &'static str {
    text("asset_place.library")
}

/// How long to wait before it is tried again.
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// An asset as it is on the disk.
#[derive(Debug, Clone)]
struct Written {
    kept: Kept,
    folder: PathBuf,
}

#[derive(Debug, Clone, Default)]
struct Disk {
    assets: BTreeMap<Arc<str>, Written>,
    folders: Vec<AssetFolder>,
}

/// It is somewhere else now, with what was there before it came.
struct Moved {
    folder: PathBuf,
    disk: Disk,
    unread: Vec<String>,
}

pub struct LibraryFiles {
    /// Of the app.
    app_folder: PathBuf,
    /// Of the library.
    folder: PathBuf,
    /// What is on the disk when it has gone well.
    written: Disk,
    writing: Option<JoinHandle<Result<Disk, FileError>>>,
    moving: Option<JoinHandle<Result<Moved, FileError>>>,
    /// The last try went wrong, then.
    failed: Option<Instant>,
}

/// How moving it went.
pub enum MovedTo {
    /// Here, with the names of what can not be opened there.
    Folder(PathBuf, Option<String>),
    /// All is where it was.
    Failed,
}

#[derive(Serialize, Deserialize)]
struct AboutFile {
    number: String,
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    favorite: bool,
    #[serde(default)]
    added: u64,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct FoldersFile {
    #[serde(default)]
    folders: Vec<FolderFile>,
}

#[derive(Serialize, Deserialize)]
struct FolderFile {
    number: String,
    name: String,
    #[serde(default)]
    inside: Option<String>,
}

/// Where the library is until he chooses: among his documents, or with the app when there are none.
pub fn usual_folder(app_folder: &Path) -> PathBuf {
    // An app that is only tried out keeps to its own folder.
    let is_his = app_format::data_home().is_some_and(|home| app_folder.parent() == Some(&home));
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    let cloud = std::env::var_os("OneDrive").map(PathBuf::from);
    let mut documents =
        home.into_iter().chain(cloud).map(|f| f.join(text("asset_place.documents"))).filter(|f| f.is_dir());
    documents.next().filter(|_| is_his).unwrap_or_else(|| app_folder.to_path_buf()).join(own())
}

/// The folder he pointed at, or one in it when there are other things there.
fn own_place(chosen: &Path) -> PathBuf {
    let is_empty = fs::read_dir(chosen).map_or(true, |mut all| all.next().is_none());
    let is_library = chosen.join(FOLDERS).is_file() || chosen.file_name().is_some_and(|n| n == own());
    if is_empty || is_library { chosen.to_path_buf() } else { chosen.join(own()) }
}

impl LibraryFiles {
    /// `app_folder` = where the app keeps his work, `folder` = the library. Also the names of what could not be opened,
    /// when there are any.
    pub fn open(app_folder: &Path, folder: &Path) -> (Self, Library, Option<String>) {
        let (disk, mut unread) = read(folder);
        let mut library = in_app(&disk);
        // From before he could choose where. They are written where they belong at the first chance, and set aside then.
        for path in old_files(app_folder) {
            match read_project(&path, About::default()) {
                Some((number, kept)) if library.get(&number).is_none() => library.put(number, kept),
                Some(_) => {}
                None => unread.push(file_name(&path)),
            }
        }
        let files = Self {
            app_folder: app_folder.to_path_buf(),
            folder: folder.to_path_buf(),
            written: disk,
            writing: None,
            moving: None,
            failed: None,
        };
        (files, library, names(&unread))
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Every frame. Writing happens on another thread. `false` = the last ones could not be written.
    pub fn keep(&mut self, library: &Library) -> bool {
        if self.moving.is_some() || self.writing.as_ref().is_some_and(|w| !w.is_finished()) {
            return true;
        }
        let was_failing = self.failed.is_some();
        // He is told once, not at every try.
        let is_fine = self.finish() || was_failing;
        if self.failed.is_some_and(|f| f.elapsed() < TRY_AGAIN) || self.is_written(library) {
            return is_fine;
        }
        let now: BTreeMap<_, _> = library.iter().map(|(number, kept)| (Arc::clone(number), kept.clone())).collect();
        let (before, folders) = (self.written.clone(), library.folders.clone());
        let (app_folder, folder) = (self.app_folder.clone(), self.folder.clone());
        self.writing = Some(std::thread::spawn(move || {
            let done = write(&folder, before, now, folders)?;
            old_files(&app_folder)
                .into_iter()
                .filter(|f| {
                    read_project(f, About::default()).is_some_and(|(number, _)| done.assets.contains_key(&number))
                })
                .for_each(|f| set_aside(&app_folder, &f));
            Ok(done)
        }));
        is_fine
    }

    /// The whole library goes to another folder. Ask [`Self::has_moved`] when it is there.
    pub fn move_to(&mut self, chosen: &Path, library: &Library) {
        self.close(library);
        let (from, disk, to) = (self.folder.clone(), self.written.clone(), own_place(chosen));
        if self.moving.is_none() && to != from && !to.starts_with(&from) {
            self.moving = Some(std::thread::spawn(move || move_all(&from, &disk, to)));
        }
    }

    /// Takes in what lay in the new folder already.
    pub fn has_moved(&mut self, library: &mut Library) -> Option<MovedTo> {
        if self.moving.as_ref().is_none_or(|m| !m.is_finished()) {
            return None;
        }
        match self.moving.take()?.join() {
            Ok(Ok(Moved { folder, mut disk, unread })) => {
                // What is the same as before he has open already, so it is not written once more.
                for (number, there) in &mut disk.assets {
                    if let Some(was) = self.written.assets.get(number).map(|w| &w.kept)
                        && was.project.same_content(&there.kept.project)
                    {
                        (there.kept.project, there.kept.thing) = (Arc::clone(&was.project), was.thing);
                    }
                }
                // What he has done since it began stays as he has it now, and is written next.
                let there = |n: &Arc<str>| self.written.assets.contains_key(n) || library.get(n).is_some();
                let new: Vec<_> = disk.assets.iter().filter(|(n, _)| !there(n)).collect();
                let new: Vec<_> = new.into_iter().map(|(n, w)| (Arc::clone(n), w.kept.clone())).collect();
                new.into_iter().for_each(|(number, kept)| library.put(number, kept));
                for other in &disk.folders {
                    if library.folder(&other.number).is_none() {
                        library.folders.push(other.clone());
                    }
                }
                (self.folder, self.written) = (folder.clone(), disk);
                Some(MovedTo::Folder(folder, names(&unread)))
            }
            Ok(Err(why)) => {
                log::error!("the library could not be moved: {why}");
                Some(MovedTo::Failed)
            }
            Err(_) => {
                log::error!("moving the library stopped in the middle");
                Some(MovedTo::Failed)
            }
        }
    }

    /// What he has just kept is on the disk after this.
    pub fn close(&mut self, library: &Library) {
        self.finish();
        self.failed = None;
        self.keep(library);
        self.finish();
    }

    fn is_written(&self, library: &Library) -> bool {
        let is_same = |(number, kept): (&Arc<str>, &Kept)| {
            self.written.assets.get(number).is_some_and(|w| is_same_file(&w.kept, kept) && w.kept.about == kept.about)
        };
        library.iter().count() == self.written.assets.len()
            && library.iter().all(is_same)
            && library.folders == self.written.folders
    }

    fn finish(&mut self) -> bool {
        let Some(writing) = self.writing.take() else { return true };
        match writing.join() {
            Ok(Ok(written)) => (self.written, self.failed) = (written, None),
            Ok(Err(why)) => {
                log::error!("the library could not be written: {why}");
                self.failed = Some(Instant::now());
            }
            Err(_) => {
                log::error!("the library stopped in the middle");
                self.failed = Some(Instant::now());
            }
        }
        self.failed.is_none()
    }
}

fn is_same_file(a: &Kept, b: &Kept) -> bool {
    Arc::ptr_eq(&a.project, &b.project)
}

fn names(unread: &[String]) -> Option<String> {
    (!unread.is_empty()).then(|| unread.join(", "))
}

fn old_files(app_folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(app_folder.join(BEFORE)).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
    let mut files: Vec<_> = all.filter(|p| p.extension().is_some_and(|e| e == EXTENSION)).collect();
    files.sort();
    files
}

fn in_app(disk: &Disk) -> Library {
    let assets = disk.assets.iter().map(|(number, written)| (Arc::clone(number), written.kept.clone()));
    Library::new(assets, disk.folders.clone())
}

fn read_project(path: &Path, about: About) -> Option<(Arc<str>, Kept)> {
    match app_format::open(path) {
        Ok(opened) => Library::read(Arc::clone(opened.store.project()), about),
        Err(why) => {
            // It stays where it is: a newer version of the app may have written it.
            log::error!("{} can not be opened: {why}", path.display());
            None
        }
    }
}

fn from_json<T: for<'a> Deserialize<'a>>(file: &Path) -> Option<T> {
    let read = fs::read_to_string(file).ok()?;
    serde_json::from_str(&read).map_err(|why| log::error!("{}: {why}", file.display())).ok()
}

/// Everything in the folder, and the names of what can not be opened.
fn read(folder: &Path) -> (Disk, Vec<String>) {
    let (mut disk, mut unread) = (Disk::default(), Vec::new());
    let all = fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
    let mut all: Vec<_> = all.filter(|p| p.is_dir()).collect();
    all.sort();
    for place in all {
        let versions = version_files(&place);
        let Some((_, newest)) = versions.last() else { continue };
        let said = from_json::<AboutFile>(&place.join(ABOUT));
        let about = said.map(about_of).unwrap_or_default();
        match read_project(newest, about) {
            Some((number, kept)) => _ = disk.assets.insert(number, Written { kept, folder: place }),
            None => unread.push(file_name(&place)),
        }
    }
    let folders = from_json::<FoldersFile>(&folder.join(FOLDERS)).unwrap_or_default();
    disk.folders = folders.folders.into_iter().map(folder_of).collect();
    (disk, unread)
}

/// `v1.create`, `v2.create`, by their number.
fn version_files(place: &Path) -> Vec<(usize, PathBuf)> {
    let all = fs::read_dir(place).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
    let number = |path: &PathBuf| {
        let is_ours = path.extension().is_some_and(|e| e == EXTENSION);
        path.file_stem()?.to_str()?.strip_prefix('v')?.parse().ok().filter(|_| is_ours)
    };
    let mut files: Vec<(usize, PathBuf)> = all.filter_map(|p| Some((number(&p)?, p))).collect();
    files.sort();
    files
}

fn about_of(said: AboutFile) -> About {
    About {
        folder: said.folder.map(Into::into),
        favorite: said.favorite,
        added: said.added,
        versions: said.versions.into_iter().map(Into::into).collect(),
    }
}

fn folder_of(said: FolderFile) -> AssetFolder {
    AssetFolder { number: said.number.into(), name: said.name, inside: said.inside.map(Into::into) }
}

/// A name that any disk takes, with the number so that no two are the same.
fn new_folder(folder: &Path, number: &str, name: &str) -> PathBuf {
    let is_good = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
    let safe: String = name.chars().map(|c| if is_good(c) { c } else { ' ' }).take(60).collect();
    // It comes out of a file, which may say anything.
    let number: String = number.chars().filter(char::is_ascii_alphanumeric).collect();
    folder.join(format!("{} {number}", safe.trim()).trim())
}

fn to_json(file: &Path, what: &impl Serialize) -> Result<(), FileError> {
    write_whole(file, serde_json::to_string_pretty(what).unwrap_or_default())
}

fn write(
    folder: &Path,
    before: Disk,
    now: BTreeMap<Arc<str>, Kept>,
    folders: Vec<AssetFolder>,
) -> Result<Disk, FileError> {
    fs::create_dir_all(folder)?;
    let deleted = folder.join(deleted());
    let mut assets = BTreeMap::new();
    for (number, written) in &before.assets {
        if !now.contains_key(number) && written.folder.is_dir() {
            fs::create_dir_all(&deleted)?;
            let to = deleted.join(written.folder.file_name().unwrap_or_default());
            // The same one may have been deleted before.
            _ = fs::remove_dir_all(&to);
            fs::rename(&written.folder, to)?;
        }
    }
    for (number, kept) in now {
        let known = before.assets.get(&number);
        let place = known.map_or_else(|| new_folder(folder, &number, &kept.name()), |w| w.folder.clone());
        let was_deleted = deleted.join(place.file_name().unwrap_or_default());
        if known.is_none() && was_deleted.is_dir() && !place.exists() {
            fs::rename(was_deleted, &place)?;
        }
        if known.is_none_or(|w| !is_same_file(&w.kept, &kept)) {
            fs::create_dir_all(&place)?;
            // A version is written once. What is not a new one, another name or another place for a file, goes in its own.
            let version = kept.version();
            let count = kept.count_of(&version).unwrap_or(kept.about.versions.len()).max(1);
            app_format::save(&kept.project, &place.join(format!("v{count}.{EXTENSION}")))?;
        }
        if known.is_none_or(|w| w.kept.about != kept.about) {
            let about = &kept.about;
            let said = AboutFile {
                number: number.to_string(),
                folder: about.folder.as_deref().map(str::to_owned),
                favorite: about.favorite,
                added: about.added,
                versions: about.versions.iter().map(|v| v.to_string()).collect(),
            };
            to_json(&place.join(ABOUT), &said)?;
        }
        assets.insert(number, Written { kept, folder: place });
    }
    if folders != before.folders || !folder.join(FOLDERS).is_file() {
        let said = |f: &AssetFolder| FolderFile {
            number: f.number.to_string(),
            name: f.name.clone(),
            inside: f.inside.as_deref().map(str::to_owned),
        };
        to_json(&folder.join(FOLDERS), &FoldersFile { folders: folders.iter().map(said).collect() })?;
    }
    Ok(Disk { assets, folders })
}

/// All is copied before anything goes away from where it was. What lies in the new folder already is left alone.
fn move_all(from: &Path, disk: &Disk, to: PathBuf) -> Result<Moved, FileError> {
    fs::create_dir_all(&to)?;
    let own: Vec<PathBuf> = disk.assets.values().map(|w| w.folder.clone()).chain([from.join(deleted())]).collect();
    let own: Vec<PathBuf> = own.into_iter().filter(|p| p.is_dir()).collect();
    for place in &own {
        copy_folder(place, &to.join(place.file_name().unwrap_or_default()))?;
    }
    let (mut there, unread) = read(&to);
    let new: Vec<_> = disk.folders.iter().filter(|f| there.folders.iter().all(|t| t.number != f.number)).collect();
    let new: Vec<AssetFolder> = new.into_iter().cloned().collect();
    there.folders.splice(0..0, new);
    let folders: Vec<_> = there.folders.clone();
    let there = {
        let now = there.assets.iter().map(|(n, w)| (Arc::clone(n), w.kept.clone())).collect();
        write(&to, Disk { folders: Vec::new(), ..there }, now, folders)?
    };
    // Everything is safe in its new place. That the old one can not be emptied is no reason to stop.
    for place in own {
        if let Err(why) = fs::remove_dir_all(&place) {
            log::warn!("{} stays: {why}", place.display());
        }
    }
    _ = fs::remove_file(from.join(FOLDERS));
    // Only when nothing else is in it.
    _ = fs::remove_dir(from);
    Ok(Moved { folder: to, disk: there, unread })
}

/// What is there already stays as it is.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if !target.exists() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::App;
    use app_commands::assets::SaveAs;

    /// The library of an app with one asset, "Glow", and its number.
    fn with_one(place: &Path) -> (LibraryFiles, App, Arc<str>) {
        let (files, library, _) = LibraryFiles::open(place, &place.join("his"));
        let mut app = App::default();
        app.library = library;
        app_commands::Registry::default().run("nodes.new_graph", &mut app).unwrap();
        keep(&mut app, SaveAs { name: Some("Glow: a/b".to_owned()), ..SaveAs::default() });
        let number = app.library.iter().next().map(|(n, _)| Arc::clone(n)).unwrap();
        (files, app, number)
    }

    fn keep(app: &mut App, how: SaveAs) {
        app.enter_panel(Some(app_commands::keys::Panel::Nodes));
        let sources = app.to_save().unwrap();
        app.save_assets(&sources, &how).unwrap();
    }

    fn read_again(place: &Path) -> Library {
        LibraryFiles::open(place, &place.join("his")).1
    }

    fn inside(place: &Path) -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(place).unwrap().map(|e| file_name(&e.unwrap().path())).collect();
        all.sort();
        all
    }

    #[test]
    fn each_version_is_a_file_of_its_own_and_what_he_said_is_there_again() {
        let place = tempfile::tempdir().unwrap();
        let (mut files, mut app, number) = with_one(place.path());
        files.close(&app.library);
        app_commands::Registry::default().run("nodes.add_gaussian_blur", &mut app).unwrap();
        keep(&mut app, SaveAs { over: true, ..SaveAs::default() });
        let folder = app.new_asset_folder(None);
        app.move_assets(&[Arc::clone(&number)], Some(&folder));
        app.set_favorites(&[Arc::clone(&number)], true);
        files.close(&app.library);
        let own = inside(&place.path().join("his")).into_iter().find(|n| n.starts_with("Glow")).unwrap();
        assert_eq!(inside(&place.path().join("his").join(own)), ["asset.json", "v1.create", "v2.create"]);
        let again = read_again(place.path());
        let (was, is) = (app.library.get(&number).unwrap(), again.get(&number).unwrap());
        assert_eq!((&was.about, was.name(), was.version()), (&is.about, is.name(), is.version()));
        assert_eq!(again.folders, app.library.folders);
    }

    #[test]
    fn what_he_deletes_can_be_brought_back_with_all_its_versions() {
        let place = tempfile::tempdir().unwrap();
        let (mut files, mut app, number) = with_one(place.path());
        files.close(&app.library);
        app.delete_assets(&[Arc::clone(&number)]);
        files.close(&app.library);
        assert!(read_again(place.path()).is_empty());
        assert_eq!(inside(&place.path().join("his").join(deleted())).len(), 1, "the files are not lost");
        app_commands::Registry::default().run("asset.restore", &mut app).unwrap();
        files.close(&app.library);
        assert!(read_again(place.path()).get(&number).is_some());
        assert!(inside(&place.path().join("his").join(deleted())).is_empty());
    }

    #[test]
    fn it_moves_to_another_folder_beside_what_is_there() {
        let place = tempfile::tempdir().unwrap();
        let (mut files, mut app, number) = with_one(place.path());
        let other = place.path().join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("a letter.txt"), "his").unwrap();
        files.move_to(&other, &app.library);
        let moved = loop {
            if let Some(moved) = files.has_moved(&mut app.library) {
                break moved;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(matches!(moved, MovedTo::Folder(folder, None) if folder == other.join(own())));
        assert_eq!(inside(&other), [own(), "a letter.txt"]);
        assert!(!place.path().join("his").exists());
        assert!(files.is_written(&app.library));
        assert!(LibraryFiles::open(place.path(), &other.join(own())).1.get(&number).is_some());
    }

    #[test]
    fn what_he_kept_before_he_could_choose_a_folder_comes_along() {
        let place = tempfile::tempdir().unwrap();
        let (_, app, number) = with_one(place.path());
        let old = place.path().join(BEFORE).join("18f.create");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        app_format::save(&app.library.get(&number).unwrap().project, &old).unwrap();
        let (mut files, library, _) = LibraryFiles::open(place.path(), &place.path().join("his"));
        assert!(library.get(&number).is_some());
        files.close(&library);
        assert!(!old.exists() && place.path().join("recovered").is_dir());
        assert!(read_again(place.path()).get(&number).is_some());
    }

    #[test]
    fn what_could_not_be_written_is_tried_again_and_told_once() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("his");
        let (mut files, app, _) = with_one(folder.path());
        // A file where the folder should be.
        fs::write(&place, "in the way").unwrap();
        let mut told = 0;
        let goes_on = |files: &mut LibraryFiles, told: &mut i32| {
            for _ in 0..20 {
                *told += i32::from(!files.keep(&app.library));
                // However slow the disk is.
                while files.writing.as_ref().is_some_and(|w| !w.is_finished()) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        goes_on(&mut files, &mut told);
        assert_eq!(told, 1);
        fs::remove_file(&place).unwrap();
        files.failed = Instant::now().checked_sub(TRY_AGAIN);
        goes_on(&mut files, &mut told);
        assert_eq!((told, read_again(folder.path()).iter().count()), (1, 1));
    }
}
