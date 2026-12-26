//! What is finished of the cutouts of a project, so that it can go along in the project file, and come out of it again.
//! It needs no link and no helper: it only knows the shelves.

use crate::fault::CutoutFault;
use crate::films::{Film, Films, Marks, from_bytes, to_bytes};
use crate::order::{Order, Plan};
use crate::run::EDGE;
use crate::wants;
use app_frames::{FileMark, FrameStore};
use app_project::Project;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// The folders in the one for cutouts.
pub(crate) const FRAMES: &str = "frames";
pub(crate) const FROZEN: &str = "frozen";

/// The names in a project file. They never change: his files have them.
const FILMS: &str = "cutouts/films.json";
const FOLDER: &str = "cutouts/";
/// No frame takes more, and nothing larger is let in.
const MOST_BYTES: u64 = 1 << 28;

/// The way something is made that has most of its frames.
pub(crate) struct Best {
    pub plan: Plan,
    pub mark: FileMark,
    pub made: BTreeSet<i64>,
}

/// Which of the marks its frames were made by, and which of them there are.
pub(crate) fn best(order: &Order, marks: &Marks, stores: &[&FrameStore]) -> Result<Best, CutoutFault> {
    let made = |plan: &Plan| made(plan, stores).map_err(|e| CutoutFault::Disk(e.to_string()));
    best_of(order, marks, made)
}

fn best_of(
    order: &Order,
    marks: &Marks,
    made: impl Fn(&Plan) -> Result<BTreeSet<i64>, CutoutFault>,
) -> Result<Best, CutoutFault> {
    let mut best: Option<Best> = None;
    for mark in &marks.all {
        let plan = Plan::new(order, mark).ok_or(CutoutFault::Canceled)?;
        let made = made(&plan)?;
        // When the film can not be found, nothing tells an older film at the same place from it: the last one counts then.
        let worth = |made: &BTreeSet<i64>| if marks.here.is_some() { made.len() } else { made.len().min(1) };
        if best.as_ref().is_none_or(|best| worth(&made) >= worth(&best.made)) {
            best = Some(Best { plan, mark: mark.clone(), made });
        }
    }
    best.ok_or(CutoutFault::Canceled)
}

fn made(plan: &Plan, stores: &[&FrameStore]) -> io::Result<BTreeSet<i64>> {
    let mut made = BTreeSet::new();
    for keys in plan.all_keys() {
        for store in stores {
            let frames = store.shelf(&keys.edge).frames(EDGE)?;
            // The start itself lies with the way forward, and what was made before a correction is not part of it.
            made.extend(frames.into_iter().filter(|frame| plan.keys(*frame) == Some(keys)));
        }
    }
    Ok(made)
}

/// What goes along in a project file.
#[derive(Debug, Default)]
pub struct Going {
    /// Every frame there is use for: what it is called in the file, and where it lies. Those that are not finished have a
    /// place too, with nothing there.
    pub frames: BTreeMap<String, PathBuf>,
    /// Without this they are not known again: what it is called there, and what is in it.
    pub films: (String, Vec<u8>),
}

/// The shelves of finished frames, in the app's own folder for cutouts.
#[derive(Debug, Clone)]
pub struct Finished {
    folder: PathBuf,
    frames: FrameStore,
    frozen: FrameStore,
}

impl Finished {
    pub fn in_folder(folder: &Path) -> Self {
        let store = |name| FrameStore::new(folder.join(name), None);
        Self { folder: folder.to_owned(), frames: store(FRAMES), frozen: store(FROZEN) }
    }

    /// What the project has use for. `in_file` = what its file has already, by the names there. Reads from the disk, so not
    /// on the thread of the window.
    pub fn of(&self, project: &Project, in_file: &HashSet<String>) -> Going {
        let (mut out, mut used) = (BTreeMap::new(), Vec::<Film>::new());
        let mut films = Films::in_folder(&self.folder);
        for (_, want) in wants::all(project, None) {
            let (order, marks) = (&want.order, films.marks_anyway(&want.order));
            let wanted = want.frames[0]..=want.frames[1];
            let all_made = |plan: &Plan| {
                let is_in_file =
                    |frame: &i64| plan.keys(*frame).is_some_and(|keys| in_file.contains(&name_of(&keys.edge, *frame)));
                let mut there = made(plan, &[&self.frames, &self.frozen]).unwrap_or_default();
                there.extend(wanted.clone().filter(is_in_file));
                Ok(there)
            };
            let Ok(Best { plan, mark, made }) = best_of(order, &marks, all_made) else { continue };
            for frame in wanted.clone() {
                let Some(keys) = plan.keys(frame) else { continue };
                let place = |store: &FrameStore| store.shelf(&keys.edge).file(frame, EDGE);
                let frozen = made.contains(&frame).then(|| place(&self.frozen)).filter(|file| file.is_file());
                out.insert(name_of(&keys.edge, frame), frozen.unwrap_or_else(|| place(&self.frames)));
            }
            used.extend(films.film(order, &mark).filter(|film| !used.contains(film)));
        }
        if let Err(why) = films.add(&used) {
            log::warn!("which films the cutouts are made of could not be written down: {why}");
        }
        Going { frames: out, films: (FILMS.to_owned(), to_bytes(&used)) }
    }

    /// To put what lies in a project file on the shelves.
    pub fn take_in(&self) -> TakeIn<'_> {
        TakeIn { to: self, there: HashMap::new() }
    }
}

fn name_of(key: &str, frame: i64) -> String {
    format!("{FOLDER}{key}/{frame}")
}

/// `None` = it is not one of ours. Only what `name_of` makes is let in: the file may come from anywhere.
fn parts_of(name: &str) -> Option<(&str, i64)> {
    let (key, frame) = name.strip_prefix(FOLDER)?.split_once('/')?;
    let is_key = key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit());
    let frame: i64 = frame.parse().ok()?;
    (is_key && name_of(key, frame) == name).then_some((key, frame))
}

/// Remembers what is there already, so it is only asked about once.
pub struct TakeIn<'a> {
    to: &'a Finished,
    there: HashMap<String, BTreeSet<i64>>,
}

impl TakeIn<'_> {
    /// What is not ours is passed over, and what is here already is not read.
    pub fn take(&mut self, name: &str, from: &mut dyn Read) -> io::Result<()> {
        if name == FILMS {
            let mut bytes = Vec::new();
            from.take(MOST_BYTES).read_to_end(&mut bytes)?;
            return Films::in_folder(&self.to.folder).add(&from_bytes(&bytes));
        }
        let Some((key, frame)) = parts_of(name) else { return Ok(()) };
        let shelf = self.to.frames.shelf(key);
        if !self.there.contains_key(key) {
            let mut there = shelf.frames(EDGE)?;
            there.extend(self.to.frozen.shelf(key).frames(EDGE)?);
            self.there.insert(key.to_owned(), there);
        }
        if self.there.get(key).is_some_and(|there| there.contains(&frame)) {
            return Ok(());
        }
        let mut bytes = Vec::new();
        if let Err(why) = from.take(MOST_BYTES).read_to_end(&mut bytes) {
            log::warn!("{name} is broken in the project file, and is made again: {why}");
            return Ok(());
        }
        shelf.write_copy(frame, EDGE, &bytes)
    }
}
