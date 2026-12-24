use crate::face::Face;
use app_project::content::Font;
use fontdb::{Database, FaceInfo};
use skrifa::font::{Blob, Format};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

static BUILT_IN: &[u8] = include_bytes!("../assets/google-sans-flex.ttf");

/// Looked through first for a letter the chosen font does not have.
const STAND_INS: &[&str] = &["Segoe UI", "Segoe UI Symbol", "Segoe UI Historic", "Noto Sans", "DejaVu Sans", "Arial"];

/// All fonts that can be used: the one in the app, those on this computer, and files he opened. Projects only name
/// fonts, so a font that is not here keeps its name and values, and the built-in one stands in until it is back.
#[derive(Debug)]
pub struct Fonts {
    built_in: Option<Arc<Face>>,
    computer: Database,
    /// By key. `None` = there is no such font.
    open: Mutex<HashMap<String, Option<Arc<Face>>>>,
    /// From files, always at hand.
    files: Vec<Arc<Face>>,
    stand_ins: Mutex<HashMap<char, Option<Arc<Face>>>>,
}

/// One line in the list of styles.
#[derive(Debug, Clone, PartialEq)]
pub struct FontStyle {
    pub name: String,
    pub font: Font,
    /// Where the axes go when a variable font gets this style.
    pub axes: Vec<(String, f64)>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    /// Only the built-in font. Enough to draw every project, and the same on every computer.
    pub fn new() -> Self {
        Self {
            built_in: Face::open(BUILT_IN, 0).map(Arc::new),
            computer: Database::new(),
            open: Mutex::default(),
            files: Vec::new(),
            stand_ins: Mutex::default(),
        }
    }

    /// Also the fonts that are installed. Takes a moment: do it on another thread and use the result when it is there.
    #[must_use]
    pub fn with_installed(mut self) -> Self {
        self.computer.load_system_fonts();
        self.open = Mutex::default();
        self.stand_ins = Mutex::default();
        self
    }

    /// Opens a font file. Gives the fonts in it, none when it is no font.
    pub fn add_file(&mut self, bytes: Vec<u8>) -> Vec<Font> {
        let count = Format::new(&bytes).map_or(0, |f| f.num_fonts());
        let blob: Blob = bytes.into();
        let faces: Vec<_> = (0..count).filter_map(|i| Face::open(blob.clone(), i)).map(Arc::new).collect();
        self.files.retain(|old| faces.iter().all(|new| new.font.key != old.font.key));
        self.files.extend(faces.iter().cloned());
        self.stand_ins = Mutex::default();
        faces.iter().map(|f| f.font.clone()).collect()
    }

    fn own(&self) -> impl Iterator<Item = &Arc<Face>> {
        self.files.iter().chain(&self.built_in)
    }

    /// The names of all families, sorted.
    pub fn families(&self) -> Vec<String> {
        let own = self.own().map(|f| f.font.family.clone());
        let computer = self.computer.faces().filter_map(|f| f.families.first()).map(|(name, _)| name.clone());
        let all: BTreeMap<String, String> = own.chain(computer).map(|name| (name.to_lowercase(), name)).collect();
        all.into_values().collect()
    }

    /// Light to heavy, upright before slanted. A variable font gives its own styles.
    pub fn styles(&self, family: &str) -> Vec<FontStyle> {
        let own: Vec<_> = self.own().filter(|f| f.font.family == family).cloned().collect();
        let taken: BTreeSet<String> = own.iter().map(|f| f.font.key.clone()).collect();
        let is_family = |f: &&FaceInfo| f.families.iter().any(|(name, _)| name == family);
        let mut infos: Vec<_> = self.computer.faces().filter(is_family).collect();
        infos.retain(|i| !taken.contains(&i.post_script_name));
        infos.sort_by_key(|i| (i.weight.0, i.style != fontdb::Style::Normal, i.stretch.to_number()));
        let computer = infos.iter().filter_map(|i| self.find(&i.post_script_name));
        own.into_iter().chain(computer).flat_map(|face| styles_of(&face)).collect()
    }

    /// What picking a family gives: the plain style, else the closest to it.
    pub fn plain_style(&self, family: &str) -> Option<FontStyle> {
        let styles = self.styles(family);
        let called =
            |names: &[&str]| styles.iter().find(|s| names.iter().any(|n| s.name.eq_ignore_ascii_case(n))).cloned();
        called(&["regular", "normal", "book", "roman"])
            .or_else(|| called(&["medium"]))
            .or_else(|| styles.first().cloned())
    }

    /// The font, or the built-in one while it is not here. `None` only if the app itself is broken.
    pub fn face(&self, font: &Font) -> Option<Arc<Face>> {
        self.find(&font.key).or_else(|| self.built_in.clone())
    }

    pub fn is_missing(&self, font: &Font) -> bool {
        self.find(&font.key).is_none()
    }

    fn find(&self, key: &str) -> Option<Arc<Face>> {
        if let Some(own) = self.own().find(|f| f.font.key == key) {
            return Some(Arc::clone(own));
        }
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = open.get(key) {
            return known.clone();
        }
        let info = self.computer.faces().find(|f| f.post_script_name == key);
        let face = info.and_then(|info| self.read(info)).map(Arc::new);
        open.insert(key.to_owned(), face.clone());
        face
    }

    fn read(&self, info: &FaceInfo) -> Option<Face> {
        let bytes = self.computer.with_face_data(info.id, |data, _| data.to_vec())?;
        let mut face = Face::open(bytes, info.index)?;
        // One name for one font, also when the file spells it another way than the list.
        face.font.key.clone_from(&info.post_script_name);
        if let Some((family, _)) = info.families.first() {
            face.font.family.clone_from(family);
        }
        Some(face)
    }

    /// A font that has this letter, for when the chosen one does not.
    pub(crate) fn stand_in(&self, letter: char) -> Option<Arc<Face>> {
        let mut known = self.stand_ins.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(face) = known.get(&letter) {
            return face.clone();
        }
        let family = |i: &FaceInfo| i.families.first().map_or(String::new(), |(name, _)| name.clone());
        let rank = |i: &FaceInfo| STAND_INS.iter().position(|n| *n == family(i)).unwrap_or(STAND_INS.len());
        let mut plain: Vec<_> = self.computer.faces().filter(|i| i.style == fontdb::Style::Normal).collect();
        plain.retain(|i| i.weight == fontdb::Weight::NORMAL);
        plain.sort_by_key(|i| (rank(i), family(i)));
        let has = |i: &&FaceInfo| {
            let look = |data: &[u8], index| Some(ttf_has(data, index, letter));
            self.computer.with_face_data(i.id, look).flatten().unwrap_or(false)
        };
        let own = self.own().find(|f| f.has(letter)).cloned();
        let face = own.or_else(|| plain.into_iter().find(has).and_then(|i| self.find(&i.post_script_name)));
        known.insert(letter, face.clone());
        face
    }
}

fn ttf_has(data: &[u8], index: u32, letter: char) -> bool {
    use skrifa::MetadataProvider;
    skrifa::FontRef::from_index(data, index).is_ok_and(|f| f.charmap().map(letter).is_some())
}

fn styles_of(face: &Face) -> Vec<FontStyle> {
    let style =
        |name: &str, axes: Vec<(String, f64)>| FontStyle { name: name.to_owned(), font: face.font.clone(), axes };
    if face.styles.is_empty() {
        return vec![style(&face.font.style, Vec::new())];
    }
    face.styles.iter().map(|s| style(&s.name, s.axes.clone())).collect()
}
