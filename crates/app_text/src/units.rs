//! What an animator moves as one piece: letters, words, lines or all of it.

use crate::layout::{Layout, Letter};
use kurbo::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Letter,
    Word,
    Line,
    All,
}

/// One unit: which of `Layout::letters`, and the box its anchor is counted in, from the left edge of the first letter to
/// the right edge of the last and from the top of the capitals to the line they stand on.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitBox {
    pub letters: Vec<usize>,
    pub bounds: Rect,
}

impl Unit {
    pub fn from_code(code: &str) -> Self {
        match code {
            "word" => Self::Word,
            "line" => Self::Line,
            "all" => Self::All,
            _ => Self::Letter,
        }
    }
}

/// Spaces belong to a line or to all of it, never to a letter or a word.
pub fn unit_boxes(layout: &Layout, unit: Unit) -> Vec<UnitBox> {
    let mut found: Vec<Vec<usize>> = Vec::new();
    let mut last: Option<&Letter> = None;
    for (i, letter) in layout.letters.iter().enumerate() {
        let is_same_line = last.is_some_and(|l| l.line == letter.line);
        let goes_on = match unit {
            Unit::Letter => false,
            Unit::Word => is_same_line && last.is_some_and(|l| !l.is_space),
            Unit::Line => is_same_line,
            Unit::All => true,
        };
        if letter.is_break {
            continue;
        }
        if letter.is_space && matches!(unit, Unit::Letter | Unit::Word) {
            last = Some(letter);
            continue;
        }
        match found.last_mut().filter(|_| goes_on) {
            Some(letters) => letters.push(i),
            None => found.push(vec![i]),
        }
        last = Some(letter);
    }
    found.into_iter().map(|letters| UnitBox { bounds: bounds(layout, &letters), letters }).collect()
}

pub(crate) fn bounds(layout: &Layout, letters: &[usize]) -> Rect {
    let boxes = letters.iter().filter_map(|i| {
        let letter = layout.letters.get(*i)?;
        let line = layout.lines.get(letter.line)?;
        Some(Rect::new(letter.x, line.y - line.cap_height, letter.x + letter.advance - letter.tracking, line.y))
    });
    boxes.reduce(|a, b| a.union(b)).unwrap_or_default()
}
