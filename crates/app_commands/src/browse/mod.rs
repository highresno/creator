//! The window where he chooses files and places: where he is, what is picked, and what he does with files there. How it
//! looks is in `app_panels`; what is on the disks comes from `app_browse`.

mod faces;
mod kept;
mod work;

pub use faces::{Face, Faces};
pub use kept::{BrowseKept, LAST_USED};
pub use work::{Said, Work};

use crate::files::FilesFor;
use crate::media::Pick;
use app_browse::names::{as_read, file_name, is_allowed, version};
use app_browse::{Drives, Fits, Item, Look, Reader, SortBy, State, Trouble, Wake, below, same};
use app_media::kind_of_ending;
use app_project::MediaKind;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What files, or a place for one, are chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChooseFor {
    Files(FilesFor),
    OpenProject,
    SaveProjectAs,
    /// The next film.
    ExportPlace,
    /// A folder: where he is, or one he has picked there.
    Folder,
    /// A folder for his library.
    Library,
    Font,
}

const FONTS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

impl ChooseFor {
    /// It is a folder he chooses, not files.
    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder | Self::Library)
    }

    /// He gives something a name and a place. Then this is the ending it gets.
    pub fn ending(self) -> Option<&'static str> {
        match self {
            Self::SaveProjectAs => Some(app_format::EXTENSION),
            Self::ExportPlace => Some(crate::export::FILM),
            Self::Files(_) | Self::OpenProject | Self::Font | Self::Folder | Self::Library => None,
        }
    }

    pub fn takes_several(self) -> bool {
        matches!(self, Self::Files(FilesFor::Import(_)))
    }

    /// Is it one of those he may choose? The others are there, but faint.
    pub fn takes(self, item: &Item) -> bool {
        let ending = item.ending();
        match self {
            _ if item.is_folder => true,
            Self::Folder | Self::Library => false,
            Self::Files(_) => kind_of_ending(ending).is_some() || crate::scenes::is_scene_file(&item.path),
            Self::Font => FONTS.contains(&ending),
            Self::OpenProject => ending == app_format::EXTENSION,
            Self::SaveProjectAs | Self::ExportPlace => self.ending() == Some(ending),
        }
    }

    /// The words for the title and the button are in `app_labels` under `browse_title.` and `browse_do.`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Files(FilesFor::Import(_)) => "import",
            Self::Files(_) => "choose_file",
            Self::OpenProject => "open_project",
            Self::SaveProjectAs => "save_project_as",
            Self::ExportPlace => "film_place",
            Self::Font => "font",
            Self::Folder | Self::Library => "folder",
        }
    }
}

/// Whether it is a file or a folder, or nothing at all. `None` = the disk has not answered soon enough.
fn kind_of_path(path: &Path) -> Option<Option<bool>> {
    let (say, said) = std::sync::mpsc::channel();
    let path = path.to_path_buf();
    std::thread::spawn(move || say.send(std::fs::metadata(path).ok().map(|about| about.is_file())));
    said.recv_timeout(std::time::Duration::from_millis(300)).ok()
}

/// What the name he has written would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameState {
    Free,
    /// Another file has it, and would be replaced.
    Taken,
    /// Windows does not allow it.
    Refused,
    /// There is none, or the folder can not be reached.
    Nothing,
}

/// He wants to delete files that the open project uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub paths: Vec<PathBuf>,
    /// So many files of the project.
    pub used: usize,
    /// The file the project itself is in is there.
    pub is_open: bool,
}

/// The window while it is open.
#[derive(Debug, Clone)]
pub struct Browsing {
    pub what: ChooseFor,
    folder: PathBuf,
    /// Without its ending, when something is saved.
    pub name: String,
    /// What he searches for. Give it with [`Browse::search`].
    typed: String,
    /// All that lies below the folder too.
    below: bool,
    pub picked: BTreeSet<PathBuf>,
    /// Where a row of picked ones begins, and where the arrow keys stand.
    anchor: Option<PathBuf>,
    at: Option<PathBuf>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// Where to begin when the folder is not there.
    instead: Vec<PathBuf>,
    /// The names in the folder, in small letters.
    names: HashSet<String>,
    pub asks: Option<Question>,
    /// The panel brings it into view, once.
    pub reveal: Option<PathBuf>,
    /// The panel opens a field for its new name, once.
    pub rename: Option<PathBuf>,
}

impl Browsing {
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    pub fn is_below(&self) -> bool {
        self.below
    }

    /// What is shown lies in more than one folder.
    pub fn is_deep(&self) -> bool {
        self.below || !self.typed.trim().is_empty()
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    fn is_picked_alone(&self) -> Option<&PathBuf> {
        self.picked.first().filter(|_| self.picked.len() == 1)
    }
}

pub struct Browse {
    pub kept: BrowseKept,
    pub open: Option<Browsing>,
    pub drives: Drives,
    pub faces: Faces,
    pub work: Work,
    pub reader: Reader,
    /// Where the open project is saved.
    pub project_file: Option<PathBuf>,
    /// Where projects lie that he never saved.
    pub put_aside: Option<PathBuf>,
    wake: Wake,
    chosen: Vec<(ChooseFor, Vec<PathBuf>)>,
}

impl Default for Browse {
    fn default() -> Self {
        Self::new(Arc::new(|| {}))
    }
}

impl Browse {
    /// `wake` draws the window again when something has come from a disk.
    pub fn new(wake: Wake) -> Self {
        Self {
            kept: BrowseKept::default(),
            open: None,
            drives: Drives::default(),
            faces: Faces::new(wake.clone()),
            work: Work::new(wake.clone()),
            reader: Reader::new(wake.clone()),
            project_file: None,
            put_aside: None,
            wake,
            chosen: Vec::new(),
        }
    }

    /// Opens the window in the first of these folders that is there.
    pub fn choose(&mut self, what: ChooseFor, folders: Vec<PathBuf>, name: String) {
        let mut instead = folders;
        instead.reverse();
        let folder = instead.pop().unwrap_or_default();
        self.work.forget_said();
        self.open = Some(Browsing {
            what,
            folder,
            name,
            typed: String::new(),
            below: false,
            picked: BTreeSet::new(),
            anchor: None,
            at: None,
            back: Vec::new(),
            forward: Vec::new(),
            instead,
            names: HashSet::new(),
            asks: None,
            reveal: None,
            rename: None,
        });
        self.drives.look(&self.wake);
        self.read(false);
    }

    /// He changed his mind.
    pub fn close(&mut self) {
        self.open = None;
        self.reader.stop();
        self.reader.items.clear();
        self.faces.leave();
    }

    /// What he chose, once.
    pub fn take_chosen(&mut self) -> Option<(ChooseFor, Vec<PathBuf>)> {
        self.chosen.pop()
    }

    /// Something may be new on the disks: he comes back from another program, or has changed something here.
    pub fn look_again(&mut self) {
        if self.open.is_some() {
            self.drives.look(&self.wake);
            self.read(true);
        }
    }

    fn read(&mut self, again: bool) {
        let Some(open) = &self.open else { return };
        let typed = open.typed.trim().to_owned();
        let fits: Fits = {
            let typed = typed.clone();
            Arc::new(move |name| app_labels::find::fits(name, &typed).is_some())
        };
        let look = Look {
            folder: open.folder.clone(),
            by: self.kept.sort_by(),
            down: self.kept.down,
            below: open.below,
            fits: (!typed.is_empty()).then_some(fits),
        };
        self.reader.read(look, again);
    }

    /// Each frame.
    pub(crate) fn take(&mut self) {
        self.drives.take();
        self.faces.take();
        if !self.reader.take() {
            return;
        }
        let Some(open) = &mut self.open else { return };
        match self.reader.state {
            State::Failed(_) => {
                if let Some(folder) = open.instead.pop() {
                    open.folder = folder;
                    self.read(false);
                }
            }
            State::Done | State::Cut => {
                open.instead.clear();
                let items = &self.reader.items;
                if !open.is_deep() {
                    open.names = items.iter().map(|i| i.name.to_lowercase()).collect();
                }
                let there: HashSet<&PathBuf> = items.iter().map(|i| &i.path).collect();
                open.picked.retain(|p| there.contains(p));
                open.at = open.at.take().filter(|p| there.contains(p));
            }
            State::Reading => {}
        }
    }
}

/// Going around.
impl Browse {
    pub fn go(&mut self, folder: &Path) {
        let Some(open) = &mut self.open else { return };
        if !same(&open.folder, folder) {
            open.back.push(open.folder.clone());
            open.forward.clear();
        }
        self.enter(folder.to_path_buf(), None);
    }

    /// `seen` is picked there.
    fn enter(&mut self, folder: PathBuf, seen: Option<PathBuf>) {
        let Some(open) = &mut self.open else { return };
        (open.folder, open.instead, open.asks) = (folder, Vec::new(), None);
        open.typed.clear();
        open.names.clear();
        open.picked = seen.iter().cloned().collect();
        (open.at, open.anchor, open.reveal) = (seen.clone(), seen.clone(), seen);
        self.work.forget_said();
        self.read(false);
    }

    pub fn back(&mut self) {
        let Some(open) = &mut self.open else { return };
        if let Some(folder) = open.back.pop() {
            let from = std::mem::take(&mut open.folder);
            open.forward.push(from.clone());
            self.enter(folder.clone(), Some(from).filter(|f| f.parent() == Some(&folder)));
        }
    }

    pub fn forward(&mut self) {
        let Some(open) = &mut self.open else { return };
        if let Some(folder) = open.forward.pop() {
            open.back.push(std::mem::take(&mut open.folder));
            self.enter(folder, None);
        }
    }

    /// The folder this one lies in, with this one picked.
    pub fn up(&mut self) {
        let Some(open) = &mut self.open else { return };
        if let Some(above) = open.folder.parent().map(Path::to_path_buf) {
            let from = open.folder.clone();
            open.back.push(from.clone());
            open.forward.clear();
            self.enter(above, Some(from));
        }
    }

    /// What he has typed as a path: a folder, or a file in one. `false` = there is nothing.
    pub fn go_to_typed(&mut self, typed: &str) -> bool {
        let typed = Path::new(typed.trim().trim_matches('"'));
        let Some(open) = &self.open else { return false };
        let path = if typed.is_absolute() { typed.to_path_buf() } else { open.folder.join(typed) };
        if typed.as_os_str().is_empty() {
            return false;
        }
        let is_file = match kind_of_path(&path) {
            Some(Some(is_file)) => is_file,
            Some(None) => return false,
            // A drive far away that takes its time: the window goes there and says how it went.
            None => false,
        };
        match path.parent().filter(|_| is_file) {
            Some(folder) => {
                self.go(folder);
                self.show(&path);
            }
            None => self.go(&path),
        }
        true
    }

    fn show(&mut self, path: &Path) {
        if let Some(open) = &mut self.open {
            open.picked = BTreeSet::from([path.to_path_buf()]);
            let path = Some(path.to_path_buf());
            (open.at, open.anchor, open.reveal) = (path.clone(), path.clone(), path);
        }
    }

    pub fn search(&mut self, typed: String) {
        let Some(open) = &mut self.open else { return };
        let is_new = open.typed.trim() != typed.trim();
        open.typed = typed;
        if is_new {
            self.read(false);
        }
    }

    pub fn turn_below(&mut self) {
        let Some(open) = &mut self.open else { return };
        open.below = !open.below;
        self.read(false);
    }

    pub fn sort_by(&mut self, by: SortBy) {
        // The newest and the largest are what he looks for.
        let starts_down = matches!(by, SortBy::Changed | SortBy::Size);
        self.kept.down = if self.kept.sort_by() == by { !self.kept.down } else { starts_down };
        self.kept.sort = by.code().to_owned();
        self.reader.sort(by, self.kept.down);
        if self.reader.state == State::Reading {
            self.read(true);
        }
    }

    /// As small pictures, when half of the files or more have one. What he has chosen for a folder stays.
    pub fn shows_pictures(&self) -> bool {
        let Some(open) = &self.open else { return false };
        self.kept.view_of(&open.folder).unwrap_or_else(|| {
            let files = self.reader.items.iter().filter(|i| !i.is_folder);
            let seen = |i: &&Arc<Item>| matches!(kind_of_ending(i.ending()), Some(MediaKind::Video | MediaKind::Image));
            let (count, seen) = (files.clone().count(), files.filter(seen).count());
            count > 0 && seen * 2 >= count
        })
    }

    pub fn show_pictures(&mut self, pictures: bool) {
        if let Some(open) = &self.open {
            self.kept.set_view(&open.folder, pictures);
        }
    }
}

/// Picking and choosing.
impl Browse {
    fn place_of(&self, path: &Path) -> Option<usize> {
        self.reader.items.iter().position(|i| i.path == path)
    }

    pub fn pick(&mut self, path: &Path, how: Pick) {
        let Some(at) = self.place_of(path) else { return };
        let anchor = self.open.as_ref().and_then(|o| o.anchor.as_deref()).and_then(|a| self.place_of(a)).unwrap_or(at);
        let Some(open) = &mut self.open else { return };
        let row = self.reader.items.get(at.min(anchor)..=at.max(anchor)).unwrap_or_default();
        match how {
            Pick::UpTo { keep } if open.what.takes_several() => {
                if !keep {
                    open.picked.clear();
                }
                open.picked.extend(row.iter().map(|i| i.path.clone()));
            }
            Pick::Toggle if open.what.takes_several() => {
                if !open.picked.remove(path) {
                    open.picked.insert(path.to_path_buf());
                }
                open.anchor = Some(path.to_path_buf());
            }
            _ => {
                open.picked = BTreeSet::from([path.to_path_buf()]);
                open.anchor = Some(path.to_path_buf());
            }
        }
        open.at = Some(path.to_path_buf());
        open.asks = None;
        self.take_name(path);
    }

    /// A click on a file that is there already gives its name to what he saves.
    fn take_name(&mut self, path: &Path) {
        let Some(at) = self.place_of(path) else { return };
        let (Some(open), Some(item)) = (&mut self.open, self.reader.items.get(at)) else { return };
        if open.what.ending().is_some() && !item.is_folder && open.what.takes(item) {
            open.name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        }
    }

    pub fn pick_all(&mut self) {
        if let Some(open) = self.open.as_mut().filter(|o| o.what.takes_several()) {
            open.picked = self.reader.items.iter().map(|i| i.path.clone()).collect();
        }
    }

    pub fn pick_none(&mut self) {
        if let Some(open) = &mut self.open {
            open.picked.clear();
            (open.anchor, open.asks) = (None, None);
        }
    }

    /// Where the arrow keys stand in what is shown.
    pub fn at(&self) -> Option<usize> {
        self.open.as_ref().and_then(|o| o.at.as_deref()).and_then(|at| self.place_of(at))
    }

    /// The arrow keys: to this one.
    pub fn walk_to(&mut self, next: usize) {
        if let Some(path) = self.reader.items.get(next).map(|i| i.path.clone()) {
            self.pick(&path, Pick::Only);
            if let Some(open) = &mut self.open {
                open.reveal = Some(path);
            }
        }
    }

    /// The picked ones, in the order they are shown.
    pub fn picked(&self) -> Vec<Arc<Item>> {
        let Some(open) = &self.open else { return Vec::new() };
        self.reader.items.iter().filter(|i| open.picked.contains(&i.path)).cloned().collect()
    }

    /// Those of the picked ones that he may choose.
    fn wanted(&self) -> Vec<Arc<Item>> {
        let Some(open) = &self.open else { return Vec::new() };
        self.picked().into_iter().filter(|i| open.what.takes(i)).collect()
    }

    pub fn can_accept(&self) -> bool {
        let Some(open) = &self.open else { return false };
        match open.what.ending() {
            _ if open.what.is_folder() => self.chosen_folder().is_some(),
            Some(_) => matches!(self.name_state(), NameState::Free | NameState::Taken),
            None => !self.wanted().is_empty(),
        }
    }

    /// Twice on it, or Enter on it: into a folder, and a file is chosen. A file that would be replaced is never.
    pub fn open_item(&mut self, path: &Path) {
        let Some(item) = self.place_of(path).and_then(|at| self.reader.items.get(at)).cloned() else { return };
        if item.is_folder {
            return self.go(&item.path);
        }
        if self.open.as_ref().is_some_and(|o| o.what.ending().is_none() && o.what.takes(&item)) {
            self.finish(vec![item.path.clone()]);
        }
    }

    /// Enter in the files.
    pub fn enter_picked(&mut self) {
        let Some(open) = &self.open else { return };
        match open.is_picked_alone().cloned() {
            Some(path) => self.open_item(&path),
            None => self.accept(false),
        }
    }

    /// The button, or Enter (`clicked` = false). Only a click replaces a file.
    pub fn accept(&mut self, clicked: bool) {
        let Some(open) = &self.open else { return };
        if open.what.is_folder() {
            return self.chosen_folder().into_iter().for_each(|folder| self.finish(vec![folder]));
        }
        if open.what.ending().is_none() {
            let wanted = self.wanted();
            return match wanted.as_slice() {
                [] => {}
                [one] if one.is_folder => self.go(&one.path),
                all => self.finish(all.iter().map(|i| i.path.clone()).collect()),
            };
        }
        let state = self.name_state();
        let Some(path) =
            self.path_of_name().filter(|_| state == NameState::Free || (state == NameState::Taken && clicked))
        else {
            return;
        };
        // One that is hidden, or came just now. The button now says that it is replaced.
        if state == NameState::Free && path.exists() {
            let name = file_name(&path).to_lowercase();
            self.open.iter_mut().for_each(|open| _ = open.names.insert(name.clone()));
            return;
        }
        self.finish(vec![path]);
    }

    /// The one folder he has picked, else the one he is in.
    fn chosen_folder(&self) -> Option<PathBuf> {
        let open = self.open.as_ref()?;
        let is_there = !matches!(self.reader.state, State::Failed(_)) && open.folder.is_absolute();
        match self.wanted().as_slice() {
            [one] => Some(one.path.clone()),
            _ => is_there.then(|| open.folder.clone()),
        }
    }

    fn finish(&mut self, paths: Vec<PathBuf>) {
        let Some(open) = &self.open else { return };
        let what = open.what;
        let within = |p: &PathBuf| if what.is_folder() { Some(p.clone()) } else { Some(p.parent()?.into()) };
        let folder = paths.first().and_then(within).unwrap_or_else(|| open.folder.clone());
        self.kept.used(&folder);
        self.chosen.push((what, paths));
        self.close();
    }
}

/// The name of what is saved.
impl Browse {
    fn path_of_name(&self) -> Option<PathBuf> {
        let open = self.open.as_ref()?;
        let ending = open.what.ending()?;
        Some(open.folder.join(format!("{}.{ending}", without_ending(&open.name, ending))))
    }

    pub fn name_state(&self) -> NameState {
        let (Some(open), Some(path)) = (&self.open, self.path_of_name()) else { return NameState::Nothing };
        let name = file_name(&path);
        let is_empty = without_ending(&open.name, open.what.ending().unwrap_or_default()).is_empty();
        match self.reader.state {
            _ if is_empty => NameState::Nothing,
            State::Failed(_) => NameState::Nothing,
            _ if !is_allowed(&name) || !is_allowed(open.name.trim()) => NameState::Refused,
            _ if open.names.contains(&name.to_lowercase()) => NameState::Taken,
            _ => NameState::Free,
        }
    }

    pub fn can_change_version(&self, up: bool) -> bool {
        self.open.as_ref().is_some_and(|o| !o.name.trim().is_empty() && version(&o.name, up).is_some())
    }

    /// The next number after the name, or the one before.
    pub fn change_version(&mut self, up: bool) {
        if let Some(open) = &mut self.open
            && let Some(name) = version(&open.name, up)
        {
            open.name = name;
        }
    }

    /// Something in this folder is called that.
    fn is_taken(&self, path: &Path) -> bool {
        let Some(open) = &self.open else { return false };
        path.parent().is_some_and(|within| same(within, &open.folder))
            && open.names.contains(&file_name(path).to_lowercase())
    }
}

fn without_ending<'a>(name: &'a str, ending: &str) -> &'a str {
    let name = name.trim();
    let at = name.len().saturating_sub(ending.len() + 1);
    match name.split_at_checked(at) {
        Some((stem, end)) if end.eq_ignore_ascii_case(&format!(".{ending}")) => stem,
        _ => name,
    }
}

/// Which pinned folder, or which drive, he is in: the deepest of them.
pub fn nearest_place<'a>(folder: &Path, places: impl IntoIterator<Item = &'a Path>) -> Option<&'a Path> {
    let around = places.into_iter().filter(|place| below(folder, place));
    around.max_by_key(|place| place.components().count())
}

/// Two names in the order he reads them, whatever their letters.
pub fn by_name(a: &Path, b: &Path) -> Ordering {
    as_read(&file_name(a).to_lowercase(), &file_name(b).to_lowercase())
}

/// What stands where the files would be, when they can not be read.
pub fn why_nothing(browse: &Browse) -> Option<Trouble> {
    match browse.reader.state {
        State::Failed(why) => Some(why),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
