//! A place in the text and a place on the layer: for the caret, for clicks and for selecting. Places in the text are bytes
//! between two characters as he sees them.

use crate::layout::{Layout, Letter, Line};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caret {
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    /// Which of `Layout::lines`.
    pub line: usize,
}

fn letters<'a>(layout: &'a Layout, line: &Line) -> &'a [Letter] {
    layout.letters.get(line.letters.clone()).unwrap_or_default()
}

/// `share` = how far through the letter, in the direction it reads.
fn edge(letter: &Letter, share: f64) -> f64 {
    letter.x + letter.advance * if letter.level.is_rtl() { 1.0 - share } else { share }
}

pub fn caret(layout: &Layout, at: usize) -> Caret {
    let line = layout.lines.iter().rposition(|l| l.range.start <= at).unwrap_or(0);
    let Some(found) = layout.lines.get(line) else { return Caret { x: 0.0, top: 0.0, bottom: 0.0, line } };
    let mut x = found.x; // nothing before it
    let on_line = || letters(layout, found).iter().filter(|l| !l.is_break);
    if let Some(letter) = on_line().find(|l| l.range.contains(&at)) {
        // Inside a ligature it stands a share of the way.
        x = edge(letter, (at - letter.range.start) as f64 / letter.range.len() as f64);
    } else if let Some(before) = on_line().rfind(|l| l.range.end <= at) {
        x = edge(before, 1.0);
    }
    Caret { x, top: found.y - found.ascent, bottom: found.y + found.descent, line }
}

/// The place in the text closest to a spot on the layer. With `line` only the height of that line counts, as when the
/// arrow keys go up and down.
pub fn index_at(layout: &Layout, [x, y]: [f64; 2], line: Option<usize>) -> usize {
    let under = || layout.lines.iter().rposition(|l| y >= l.y - l.ascent).unwrap_or(0);
    let Some(line) = layout.lines.get(line.unwrap_or_else(under)) else { return 0 };
    let ends_open = letters(layout, line).last().is_none_or(|l| !l.is_break) && !line.is_wrapped;
    let text = &layout.text.text;
    let inside = text.get(line.range.clone()).unwrap_or_default().grapheme_indices(true);
    let places = inside.map(|(i, _)| line.range.start + i).chain(ends_open.then_some(line.range.end));
    let away = |at: &usize| (caret(layout, *at).x - x).abs();
    places.min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(line.range.start)
}

/// From where Home goes to where End goes.
pub fn line_range(layout: &Layout, line: usize) -> Range<usize> {
    let Some(found) = layout.lines.get(line) else { return 0..0 };
    let last = letters(layout, found).last().filter(|l| l.is_break || found.is_wrapped);
    found.range.start..last.map_or(found.range.end, |l| l.range.start)
}

/// What a double click takes.
pub fn word_at(text: &str, at: usize) -> Range<usize> {
    let mut words = text.split_word_bound_indices().map(|(i, word)| i..i + word.len());
    let last = text.len().saturating_sub(1);
    words.find(|w| w.contains(&at.min(last))).unwrap_or(at..at)
}

/// What a triple click takes.
pub fn paragraph_at(text: &str, at: usize) -> Range<usize> {
    let (before, after) = (text.get(..at).unwrap_or(text), text.get(at..).unwrap_or_default());
    before.rfind('\n').map_or(0, |i| i + 1)..after.find('\n').map_or(text.len(), |i| at + i)
}
