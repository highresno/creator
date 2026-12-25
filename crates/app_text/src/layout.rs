//! Text with a style becomes letters with a place.

use crate::face::{Cluster, Face, Instance, Placed, Setting};
use crate::fonts::Fonts;
use crate::lines;
use crate::style::{LetterCase, LetterStyle, Script, TextBox, TextValues};
use std::ops::Range;
use std::sync::Arc;
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

/// Small capitals made from big ones, when the font has none of its own.
const SMALL_CAPS: f64 = 0.78;
const SCRIPT_SIZE: f64 = 0.6;
const SUPER_UP: f64 = 0.34;
const SUB_DOWN: f64 = 0.16;

/// What is seen as one letter: a character with its accents, or a ligature.
#[derive(Debug, Clone)]
pub struct Letter {
    /// What it stands for, in bytes of the text.
    pub range: Range<usize>,
    pub style: Arc<LetterStyle>,
    /// The font it is drawn with: another one when the font of the style lacks the letter.
    pub(crate) face: Arc<Face>,
    pub(crate) setting: Setting,
    pub(crate) instance: Arc<Instance>,
    pub(crate) glyphs: Vec<Placed>,
    /// Of the letter itself, in shares of `pixels`.
    pub(crate) em: f64,
    /// The size the glyphs are drawn at: small capitals and raised letters are smaller than the style says.
    pub(crate) pixels: f64,
    /// The size of the style, after shrinking.
    pub(crate) size: f64,
    /// How far above the line it stands.
    pub(crate) up: f64,
    /// The left edge, on its line.
    pub x: f64,
    /// To the next letter, with the room after it.
    pub advance: f64,
    /// How much of the advance is tracking.
    pub(crate) tracking: f64,
    /// Which of `Layout::lines`.
    pub line: usize,
    pub is_space: bool,
    /// He pressed Enter here: takes no room.
    pub is_break: bool,
    /// How deep it is in text of another direction: odd = from right to left.
    pub(crate) level: Level,
    /// The same for the paragraph.
    pub(crate) base_level: Level,
}

#[derive(Debug, Clone, Default)]
pub struct Line {
    /// In bytes of the text.
    pub range: Range<usize>,
    /// Which of `Layout::letters`.
    pub letters: Range<usize>,
    /// Starts a paragraph.
    pub is_first: bool,
    /// Ends because the box did, not because he pressed Enter.
    pub is_wrapped: bool,
    pub indent: f64,
    /// The line the letters stand on.
    pub y: f64,
    pub ascent: f64,
    pub descent: f64,
    pub cap_height: f64,
    pub size: f64,
    /// The left edge of what is on it, also when there is nothing.
    pub x: f64,
}

/// In pixels of the layer. Text without a box has x = 0 where it is aligned: at the left, in the middle or at the right.
/// So typing never moves what was there. A box starts at 0, 0. The top of the first line is y = 0.
#[derive(Debug, Clone)]
pub struct Layout {
    pub letters: Vec<Letter>,
    pub lines: Vec<Line>,
    pub text: Arc<app_project::content::StyledText>,
    pub left: f64,
    pub size: [f64; 2],
    /// What the letters were made smaller by, for `TextBox::Shrink`.
    pub shrink: f64,
}

/// `apart` = the letters move one by one, so none are joined.
pub fn layout(values: &TextValues, fonts: &Fonts, apart: bool) -> Layout {
    let whole = lay_out(values, fonts, apart, 1.0);
    let TextBox::Shrink { width, height, .. } = values.paragraph.text_box else { return whole };
    let fits = |l: &Layout| l.size[1] <= height && l.lines.iter().all(|line| lines::ink_end(l, line) <= width + 0.5);
    let mut best = whole;
    if !fits(&best) {
        let (mut low, mut high) = (0.02, 1.0);
        for _ in 0..12 {
            let middle = f64::midpoint(low, high);
            let next = lay_out(values, fonts, apart, middle);
            if fits(&next) {
                (low, best) = (middle, next);
            } else {
                high = middle;
                // Too small a box for any size: the smallest that was tried.
                if low <= 0.02 {
                    best = next;
                }
            }
        }
    }
    best
}

fn lay_out(values: &TextValues, fonts: &Fonts, apart: bool, shrink: f64) -> Layout {
    let is_tracked = values.runs.iter().any(|(_, style)| style.tracking != 0.0);
    let directions = BidiInfo::new(&values.text.text, None);
    let run = Run { text: &values.text.text, directions, fonts, joins: !apart && !is_tracked, shrink };
    let mut letters = Vec::new();
    for (range, style) in &values.runs {
        run.add(range.clone(), style, &mut letters);
    }
    for letter in &mut letters {
        letter.tracking = letter.style.tracking / 1000.0 * letter.size;
        let word = if letter.is_space { values.paragraph.word_spacing * letter.size } else { 0.0 };
        letter.advance = if letter.is_break { 0.0 } else { letter.em * letter.pixels + letter.tracking + word };
        if letter.is_break {
            letter.tracking = 0.0;
        }
    }
    lines::place(values, letters, shrink)
}

struct Run<'a> {
    text: &'a str,
    directions: BidiInfo<'a>,
    fonts: &'a Fonts,
    joins: bool,
    shrink: f64,
}

/// A piece of a run that is shaped in one go, in one direction, with the place in the text each byte of it came from.
struct Part {
    text: String,
    from: Vec<usize>,
    end: usize,
    scale: f64,
    level: Level,
}

impl Run<'_> {
    /// Paragraphs are shaped one by one: a letter never joins one on another line.
    fn add(&self, range: Range<usize>, style: &Arc<LetterStyle>, out: &mut Vec<Letter>) {
        let mut start = range.start;
        let text = self.text.get(range.clone()).unwrap_or_default();
        for (i, _) in text.match_indices('\n') {
            let at = range.start + i;
            self.add_paragraph(start..at, style, out);
            let end = Letter { is_break: true, ..self.letter(at..at + 1, style) };
            out.push(end);
            start = at + 1;
        }
        self.add_paragraph(start..range.end, style, out);
    }

    fn letter(&self, range: Range<usize>, style: &Arc<LetterStyle>) -> Letter {
        let size = style.size * self.shrink;
        let level = self.level(range.start);
        let paragraph = self.directions.paragraphs.iter().find(|p| p.range.contains(&range.start));
        Letter {
            range,
            style: Arc::clone(style),
            face: Arc::clone(&style.face),
            setting: style.setting.clone(),
            instance: Arc::clone(&style.instance),
            glyphs: Vec::new(),
            em: 0.0,
            pixels: size,
            size,
            up: 0.0,
            x: 0.0,
            advance: 0.0,
            tracking: 0.0,
            line: 0,
            is_space: false,
            is_break: false,
            level,
            base_level: paragraph.map_or(level, |p| p.level),
        }
    }

    fn level(&self, at: usize) -> Level {
        self.directions.levels.get(at).copied().unwrap_or_else(Level::ltr)
    }

    fn add_paragraph(&self, range: Range<usize>, style: &Arc<LetterStyle>, out: &mut Vec<Letter>) {
        if range.is_empty() {
            return;
        }
        let has_small = style.letter_case == LetterCase::Small && style.face.features.contains("smcp");
        let mut features: Vec<(Arc<str>, bool)> = Vec::new();
        if !self.joins || !style.ligatures {
            features.extend([("liga".into(), false), ("clig".into(), false)]);
        }
        if !style.kerning {
            features.push(("kern".into(), false));
        }
        if has_small {
            features.push(("smcp".into(), true));
        }
        features.extend(style.features.iter().filter(|f| style.face.features.contains(*f)).map(|f| (f.clone(), true)));
        let size = style.size * self.shrink;
        let (scale, shift) = match style.script {
            Script::Normal => (1.0, 0.0),
            Script::Super => (SCRIPT_SIZE, SUPER_UP),
            Script::Sub => (SCRIPT_SIZE, -SUB_DOWN),
        };
        let first = out.len();
        for part in self.parts(range, style, has_small) {
            let start = part.from.first().copied().unwrap_or(part.end);
            let blank = Letter {
                pixels: size * scale * part.scale,
                up: style.baseline * self.shrink + shift * size,
                ..self.letter(start..part.end, style)
            };
            self.shape(&part, &features, &blank, first, out);
        }
    }

    /// Capitals are made letter by letter, so each one still knows its place in the text.
    fn parts(&self, range: Range<usize>, style: &LetterStyle, has_small: bool) -> Vec<Part> {
        let mut parts: Vec<Part> = Vec::new();
        for (i, typed) in self.text.get(range.clone()).unwrap_or_default().grapheme_indices(true) {
            let mut scale = 1.0;
            let shown = match style.letter_case {
                LetterCase::Upper => typed.to_uppercase(),
                LetterCase::Lower => typed.to_lowercase(),
                LetterCase::Small if !has_small => {
                    let capital = typed.to_uppercase();
                    scale = if capital == typed { 1.0 } else { SMALL_CAPS };
                    capital
                }
                LetterCase::Small | LetterCase::AsTyped => typed.to_owned(),
            };
            let start = range.start + i;
            let level = self.level(start);
            if parts.last().is_none_or(|p| p.scale != scale || p.level != level) {
                parts.push(Part { text: String::new(), from: Vec::new(), end: start, scale, level });
            }
            if let Some(part) = parts.last_mut() {
                part.from.extend(std::iter::repeat_n(start, shown.len()));
                part.text.push_str(&shown);
                part.end = start + typed.len();
            }
        }
        parts
    }

    fn shape(&self, part: &Part, features: &[(Arc<str>, bool)], blank: &Letter, first: usize, out: &mut Vec<Letter>) {
        let clusters = blank.style.instance.shape(&part.text, features, part.level.is_rtl());
        let ends = |i: usize| clusters.get(i + 1).map_or(part.text.len(), |n| n.start);
        let mut i = 0;
        while let Some(cluster) = clusters.get(i) {
            let Some(face) = self.stand_in(part, cluster, ends(i), blank) else {
                self.add_letter(part, cluster, ends(i), blank, first, out);
                i += 1;
                continue;
            };
            // Letters beside each other that the font lacks are shaped together: in Arabic they are joined.
            let mut last = i;
            while let Some(next) = clusters.get(last + 1) {
                let same = self.stand_in(part, next, ends(last + 1), blank).is_some_and(|f| Arc::ptr_eq(&f, &face));
                if !same {
                    break;
                }
                last += 1;
            }
            let setting = face.setting(|_| None);
            let blank = Letter { instance: face.at(&setting), setting, face, ..blank.clone() };
            let piece = part.text.get(cluster.start..ends(last)).unwrap_or_default();
            let borrowed = blank.instance.shape(piece, &[], part.level.is_rtl());
            for (n, own) in borrowed.iter().enumerate() {
                let end = cluster.start + borrowed.get(n + 1).map_or(piece.len(), |next| next.start);
                let own = Cluster { start: cluster.start + own.start, ..own.clone() };
                self.add_letter(part, &own, end, &blank, first, out);
            }
            i = last + 1;
        }
    }

    /// The font a letter comes from when the chosen one lacks it, in the same size and colour. The line stays as high as
    /// it is.
    fn stand_in(&self, part: &Part, cluster: &Cluster, end: usize, blank: &Letter) -> Option<Arc<Face>> {
        let shown = part.text.get(cluster.start..end).filter(|_| cluster.missing)?;
        self.fonts.stand_in(shown, &blank.style.face)
    }

    fn add_letter(
        &self,
        part: &Part,
        cluster: &Cluster,
        end: usize,
        blank: &Letter,
        first: usize,
        out: &mut Vec<Letter>,
    ) {
        let place = |i: usize| part.from.get(i).copied().unwrap_or(part.end);
        let (start, end) = (place(cluster.start), place(end));
        let known = out.len() > first;
        // One typed character that became two letters is still one: a German sharp s in capitals.
        if let Some(last) = out.last_mut().filter(|l| known && l.range.start == start && !l.is_break) {
            last.glyphs.extend(cluster.glyphs.iter().map(|g| Placed { x: g.x + last.em, ..*g }));
            last.em += cluster.advance;
            last.range.end = last.range.end.max(end);
            return;
        }
        let typed = self.text.get(start..end.max(start)).unwrap_or_default();
        out.push(Letter {
            range: start..end.max(start),
            glyphs: cluster.glyphs.clone(),
            em: cluster.advance,
            is_space: !typed.is_empty() && typed.chars().all(char::is_whitespace),
            ..blank.clone()
        });
    }
}
