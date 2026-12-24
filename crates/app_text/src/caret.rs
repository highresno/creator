//! A place in the text and a place on the layer: for the caret, for clicks and for selecting. Places in the text are bytes
//! between two characters as he sees them.

use crate::layout::{Layout, Letter, Line};
use kurbo::Rect;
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

/// How much of a marked line break is seen, as a part of the size of the letters.
const BREAK: f64 = 0.2;

/// What there is to colour behind marked letters.
pub fn marked_areas(layout: &Layout, marked: &Range<usize>) -> Vec<Rect> {
    let on_line = |line| on_line(layout, line, marked).into_iter().map(move |ends| (line, ends));
    let area = |(line, [x0, x1]): (&Line, [f64; 2])| Rect::new(x0, line.y - line.ascent, x1, line.y + line.descent);
    layout.lines.iter().flat_map(on_line).map(area).collect()
}

/// From where to where on this line, each stretch in one piece: letters that read the other way can split it.
fn on_line(layout: &Layout, line: &Line, marked: &Range<usize>) -> Vec<[f64; 2]> {
    let inside = letters(layout, line).iter().filter(|l| l.range.start < marked.end && l.range.end > marked.start);
    let mut parts: Vec<_> = inside
        .map(|l| {
            if l.is_break {
                return [l.x, l.x + line.size * BREAK];
            }
            // Only the marked part of letters that are joined.
            let [a, b] = [marked.start, marked.end].map(|at| {
                let at = at.clamp(l.range.start, l.range.end);
                (at - l.range.start) as f64 / l.range.len().max(1) as f64
            });
            let [a, b] = if l.level.is_rtl() { [1.0 - b, 1.0 - a] } else { [a, b] };
            [l.x + l.advance * a, l.x + l.advance * b]
        })
        .collect();
    parts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for [from, to] in parts {
        match out.last_mut().filter(|last| from <= last[1] + 0.01) {
            Some(last) => last[1] = last[1].max(to),
            None => out.push([from, to]),
        }
    }
    out
}

/// Where an arrow key goes from here: past one character as he sees them, or with `by_word` to where a word begins.
pub fn step_from(text: &str, at: usize, forward: bool, by_word: bool) -> usize {
    let (before, after) = (text.get(..at).unwrap_or(text), text.get(at..).unwrap_or_default());
    let is_word = |word: &str| !word.trim().is_empty();
    match (forward, by_word) {
        (true, false) => at + after.graphemes(true).next().map_or(0, str::len),
        (false, false) => at - before.graphemes(true).next_back().map_or(0, str::len),
        (true, true) => {
            let next = after.split_word_bound_indices().find(|(i, word)| *i > 0 && is_word(word));
            next.map_or(text.len(), |(i, _)| at + i)
        }
        (false, true) => before.split_word_bound_indices().rfind(|(_, word)| is_word(word)).map_or(0, |(i, _)| i),
    }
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
