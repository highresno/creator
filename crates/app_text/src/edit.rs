//! Typing, and styles on a part of the text. Text is never changed in place: every function gives a new one.

use app_project::content::{StyledText, TextRun};
use app_project::{ParamKey, Value};
use std::collections::BTreeMap;
use std::ops::Range;

type Style = BTreeMap<ParamKey, Value>;

/// The runs with where they are. A text without runs has one, without a style of its own.
fn runs(text: &StyledText) -> Vec<(Range<usize>, Style)> {
    let mut start = 0;
    let own = text.runs.iter().map(|run| {
        start += run.length;
        (start - run.length..start, run.style.clone())
    });
    let mut own: Vec<_> = own.collect();
    if own.is_empty() {
        own.push((0..text.text.len(), Style::new()));
    }
    own
}

/// Neighbours with the same style become one; without any style of their own there are no runs at all.
fn put_together(text: String, runs: Vec<(Range<usize>, Style)>) -> StyledText {
    let mut out: Vec<TextRun> = Vec::new();
    for (range, style) in runs.into_iter().filter(|(range, _)| !range.is_empty()) {
        match out.last_mut().filter(|last| last.style == style) {
            Some(last) => last.length += range.len(),
            None => out.push(TextRun { length: range.len(), style }),
        }
    }
    if out.iter().all(|run| run.style.is_empty()) {
        out.clear();
    }
    StyledText { text, runs: out }
}

/// The nearest place that does not split a character.
fn on_border(text: &str, at: usize) -> usize {
    let at = at.min(text.len());
    (0..=at).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0)
}

fn on_borders(text: &str, range: Range<usize>) -> Range<usize> {
    let (a, b) = (on_border(text, range.start), on_border(text, range.end));
    a.min(b)..a.max(b)
}

/// Types over a part of the text. New letters take the style of what they replace, else of the letter before them.
pub fn replace(text: &StyledText, range: Range<usize>, typed: &str) -> StyledText {
    let range = on_borders(&text.text, range);
    let (mut new, was) = (text.text.clone(), runs(text));
    new.replace_range(range.clone(), typed);
    let from = if range.is_empty() { range.start.saturating_sub(1) } else { range.start };
    let style = was.iter().find(|(r, _)| r.contains(&from)).or(was.last()).map(|(_, s)| s.clone());
    let cut = |r: &Range<usize>, by: Range<usize>| r.start.max(by.start)..r.end.min(by.end).max(r.start.max(by.start));
    let mut all: Vec<_> = was.iter().map(|(r, s)| (cut(r, 0..range.start), s.clone())).collect();
    all.push((range.start..range.start + typed.len(), style.unwrap_or_default()));
    all.extend(was.iter().map(|(r, s)| (cut(r, range.end..usize::MAX), s.clone())));
    put_together(new, all)
}

/// Gives a part of the text its own value. `None` = as the layer. When it is all of the text, set the value of the layer
/// instead and call this with `None`, so there is one place that says it.
pub fn set_style(text: &StyledText, range: Range<usize>, param: &str, value: Option<&Value>) -> StyledText {
    let range = on_borders(&text.text, range);
    let mut all = Vec::new();
    for (run, style) in runs(text) {
        let (start, end) = (range.start.clamp(run.start, run.end), range.end.clamp(run.start, run.end));
        let mut inside = style.clone();
        match value {
            Some(value) => inside.insert(ParamKey::new(param), value.clone()),
            None => inside.remove(param),
        };
        all.push((run.start..start, style.clone()));
        all.push((start..end, inside));
        all.push((end..run.end, style));
    }
    put_together(text.text.clone(), all)
}

/// What the letter at `at` has of its own. `None` = as the layer.
pub fn style_value<'a>(text: &'a StyledText, at: usize, param: &str) -> Option<&'a Value> {
    let mut end = 0;
    let run = text.runs.iter().find(|run| {
        end += run.length;
        at < end
    });
    run.and_then(|run| run.style.get(param))
}
