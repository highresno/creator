use crate::color_glyph::is_emoji;
use crate::face::{Face, known};
use app_project::content::Font;
use fontdb::{Database, FaceInfo};
use skrifa::font::{Blob, Format};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

static BUILT_IN: &[u8] = include_bytes!("../assets/google-sans-flex.ttf");
/// What a new text begins with. Never what a text gets that has no font of its own: old projects look as they did.
static FOR_NEW: &[u8] = include_bytes!("../assets/magnus-sans.ttf");

/// Looked through first for a letter the chosen font does not have.
const STAND_INS: &[&str] = &["Segoe UI", "Segoe UI Symbol", "Segoe UI Historic", "Noto Sans", "DejaVu Sans", "Arial"];

/// Before those, for a sign that is a picture in colours.
const IN_COLOR: &[&str] = &["Segoe UI Emoji", "Twemoji Mozilla"];

const MOST_STAND_INS: usize = 4096;

/// All fonts that can be used: the one in the app, those on this computer, and files he opened. Projects only name
/// fonts, so a font that is not here keeps its name and values, and the built-in one stands in until it is back.
#[derive(Debug)]
pub struct Fonts {
    built_in: Option<Arc<Face>>,
    for_new: Option<Arc<Face>>,
    computer: Database,
    /// By key. `None` = there is no such font.
    open: Mutex<HashMap<String, Option<Arc<Face>>>>,
    /// From files, always at hand.
    files: Vec<Arc<Face>>,
    stand_ins: Mutex<HashMap<String, Option<Arc<Face>>>>,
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
    /// Only the fonts in the app. Enough to draw every project, and the same on every computer.
    pub fn new() -> Self {
        Self {
            built_in: Face::open(BUILT_IN, 0).map(Arc::new),
            for_new: Face::open(FOR_NEW, 0).map(Arc::new),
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

    /// These and the fonts in one more file, and what those are. Letters that are drawn with the old ones go on.
    pub fn with_file(&self, bytes: Vec<u8>) -> (Self, Vec<Font>) {
        let mut all = Self {
            built_in: self.built_in.clone(),
            for_new: self.for_new.clone(),
            computer: self.computer.clone(),
            open: Mutex::default(),
            files: self.files.clone(),
            stand_ins: Mutex::default(),
        };
        let new = all.add_file(bytes);
        (all, new)
    }

    fn own(&self) -> impl Iterator<Item = &Arc<Face>> {
        self.files.iter().chain(&self.built_in).chain(&self.for_new)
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

    /// What a new text begins with when he has not chosen another.
    pub fn for_new_text(&self) -> Option<Arc<Font>> {
        self.for_new.as_ref().map(|f| Arc::new(f.font.clone()))
    }

    pub fn is_missing(&self, font: &Font) -> bool {
        self.find(&font.key).is_none()
    }

    fn find(&self, key: &str) -> Option<Arc<Face>> {
        if let Some(own) = self.own().find(|f| f.font.key == key) {
            return Some(Arc::clone(own));
        }
        known(&self.open, usize::MAX, key.to_owned(), |key| {
            let info = self.computer.faces().find(|f| f.post_script_name == *key)?;
            self.read(info).map(Arc::new)
        })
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

    /// A font for a letter the chosen one lacks: one that has all of it, also its accents, else what is missing.
    pub(crate) fn stand_in(&self, letter: &str, chosen: &Face) -> Option<Arc<Face>> {
        let missing = || letter.chars().find(|c| !is_unseen(*c) && !chosen.has(*c));
        self.having(letter).or_else(|| self.having(missing()?.encode_utf8(&mut [0; 4])))
    }

    fn having(&self, letter: &str) -> Option<Arc<Face>> {
        known(&self.stand_ins, MOST_STAND_INS, letter.to_owned(), |letter| {
            let wanted: Vec<char> = letter.chars().filter(|c| !is_unseen(*c)).collect();
            // Not `for_new`: texts from before it was here keep the letters they had.
            if let Some(own) = self.files.iter().chain(&self.built_in).find(|f| wanted.iter().all(|c| f.has(*c))) {
                return Some(Arc::clone(own));
            }
            let family = |i: &FaceInfo| i.families.first().map_or(String::new(), |(name, _)| name.clone());
            let first = if is_emoji(letter) { IN_COLOR } else { &[] };
            let order: Vec<&str> = first.iter().chain(STAND_INS).copied().collect();
            let rank = |i: &FaceInfo| order.iter().position(|n| *n == family(i)).unwrap_or(order.len());
            let mut plain: Vec<_> = self.computer.faces().filter(|i| i.style == fontdb::Style::Normal).collect();
            plain.retain(|i| i.weight == fontdb::Weight::NORMAL);
            plain.sort_by_key(|i| (rank(i), family(i)));
            let has = |i: &&FaceInfo| {
                let look = |data: &[u8], index| ttf_has(data, index, &wanted);
                self.computer.with_face_data(i.id, look).unwrap_or(false)
            };
            plain.into_iter().find(has).and_then(|i| self.find(&i.post_script_name))
        })
    }
}

/// Says how the character before it looks, or joins two; no font has to have it.
fn is_unseen(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{200c}' | '\u{200d}')
}

fn ttf_has(data: &[u8], index: u32, letters: &[char]) -> bool {
    use skrifa::MetadataProvider;
    skrifa::FontRef::from_index(data, index).is_ok_and(|f| letters.iter().all(|c| f.charmap().map(*c).is_some()))
}

fn styles_of(face: &Face) -> Vec<FontStyle> {
    let style =
        |name: &str, axes: Vec<(String, f64)>| FontStyle { name: name.to_owned(), font: face.font.clone(), axes };
    if face.styles.is_empty() {
        return vec![style(&face.font.style, Vec::new())];
    }
    face.styles.iter().map(|s| style(&s.name, s.axes.clone())).collect()
}
