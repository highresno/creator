//! Letters in lines: where a line ends, how far down it is, and where its letters start.

use crate::layout::{Layout, Letter, Line};
use crate::style::{Align, TextBox, TextValues};
use std::collections::BTreeSet;
use unicode_bidi::BidiInfo;

pub(crate) fn place(values: &TextValues, mut letters: Vec<Letter>, shrink: f64) -> Layout {
    let paragraph = &values.paragraph;
    let mut lines = break_lines(values, &letters, paragraph.indent * shrink);
    for (i, line) in lines.iter().enumerate() {
        letters.get_mut(line.letters.clone()).into_iter().flatten().for_each(|l| l.line = i);
    }
    let mut y = 0.0;
    for (i, line) in lines.iter_mut().enumerate() {
        measure(values, &letters, line, shrink);
        y = if i == 0 { line.ascent } else { y + line.size * paragraph.line_height };
        if i > 0 && line.is_first {
            y += paragraph.paragraph_spacing * shrink;
        }
        line.y = y;
    }
    let mut height = y + lines.last().map_or(0.0, |l| l.descent);
    let mut out = Layout { letters, lines, text: values.text.clone(), left: 0.0, size: [0.0; 2], shrink };
    let widest = out.lines.iter().map(|l| ink_end(&out, l)).fold(1.0, f64::max);
    let width = paragraph.text_box.width().unwrap_or(widest);
    if paragraph.text_box.width().is_none() {
        out.left = -width * lean(paragraph.align);
    }
    if let TextBox::Fixed { height: room, lift, .. } | TextBox::Shrink { height: room, lift, .. } = paragraph.text_box {
        // A text that has to shrink is asked for its own height until it fits; only then does it get its place.
        let down = (room - height) * lift;
        if matches!(paragraph.text_box, TextBox::Fixed { .. }) || height <= room {
            out.lines.iter_mut().for_each(|l| l.y += down);
            height = room.max(1.0);
        }
    }
    out.size = [width, height];
    flow(values, &mut out);
    out
}

fn break_lines(values: &TextValues, letters: &[Letter], indent: f64) -> Vec<Line> {
    let width = values.paragraph.text_box.width();
    let keeps_words = matches!(values.paragraph.text_box, TextBox::Shrink { .. });
    let ends: BTreeSet<usize> = match width {
        Some(_) => unicode_linebreak::linebreaks(&values.text.text).map(|(i, _)| i).collect(),
        None => BTreeSet::new(),
    };
    let open = |byte: usize, letter: usize, is_first: bool| Line {
        range: byte..byte,
        letters: letter..letter,
        is_first,
        indent: if is_first { indent } else { 0.0 },
        ..Line::default()
    };
    let mut lines = Vec::new();
    let mut line = open(0, 0, true);
    let mut wide = 0.0;
    let mut i = 0;
    // The last place on the line where it may end.
    let mut last_end = None;
    while let Some(letter) = letters.get(i) {
        let end = wide + line.indent + letter.advance - letter.tracking;
        // Spaces hang outside the box, and a line always has at least one letter.
        let is_over = !letter.is_break && !letter.is_space && width.is_some_and(|width| end > width + 0.01);
        if line.letters.start < i && ends.contains(&letter.range.start) {
            last_end = Some(i);
        }
        if is_over && line.letters.start < i {
            // A word wider than the box ends where it must, unless the letters can get smaller.
            let at = last_end.or((!keeps_words).then_some(i));
            if let Some((at, next)) = at.and_then(|at| Some((at, letters.get(at)?))) {
                let start = next.range.start;
                let (range, on_line) = (line.range.start..start, line.letters.start..at);
                lines.push(Line { range, letters: on_line, is_wrapped: true, ..line });
                line = open(start, at, false);
                (wide, i, last_end) = (0.0, at, None);
                continue;
            }
        }
        i += 1;
        line.letters.end = i;
        line.range.end = letter.range.end.max(line.range.end);
        wide += letter.advance;
        if letter.is_break {
            let next = open(letter.range.end, i, true);
            lines.push(std::mem::replace(&mut line, next));
            (wide, last_end) = (0.0, None);
        }
    }
    lines.push(line);
    lines
}

/// The biggest letter on the line says how high it is. An empty line is as high as the letter before it.
fn measure(values: &TextValues, letters: &[Letter], line: &mut Line, shrink: f64) {
    let on_line = letters.get(line.letters.clone()).unwrap_or_default();
    let mut add = |face: &crate::face::Face, size: f64| {
        line.ascent = line.ascent.max(face.ascent * size);
        line.descent = line.descent.max(face.descent * size);
        line.cap_height = line.cap_height.max(face.cap_height * size);
        line.size = line.size.max(size);
    };
    on_line.iter().for_each(|l| add(&l.style.face, l.size));
    if on_line.is_empty() {
        let before = line.range.start.saturating_sub(1);
        let run = values.runs.iter().find(|(range, _)| range.contains(&before)).or(values.runs.last());
        run.iter().for_each(|(_, style)| add(&style.face, style.size * shrink));
    }
}

/// How much of the room left on a line goes before it.
fn lean(align: Align) -> f64 {
    match align {
        Align::Left | Align::Justify => 0.0,
        Align::Center => 0.5,
        Align::Right => 1.0,
    }
}

/// The letters of a line that count for its width: spaces at the end hang outside.
fn inked<'a>(letters: &'a [Letter], line: &Line) -> &'a [Letter] {
    let on_line = letters.get(line.letters.clone()).unwrap_or_default();
    let end = on_line.iter().rposition(|l| !l.is_space && !l.is_break).map_or(0, |i| i + 1);
    on_line.get(..end).unwrap_or_default()
}

fn ink_width(letters: &[Letter], line: &Line) -> f64 {
    let ink = inked(letters, line);
    ink.iter().map(|l| l.advance).sum::<f64>() - ink.last().map_or(0.0, |l| l.tracking)
}

/// From the left edge to the end of the ink, for text aligned left.
pub(crate) fn ink_end(layout: &Layout, line: &Line) -> f64 {
    ink_width(&layout.letters, line) + line.indent
}

/// Where every letter starts, from how wide they are now. Asked again on every frame that moves the widths; the lines
/// themselves never change then.
pub(crate) fn flow(values: &TextValues, layout: &mut Layout) {
    let (align, lean) = (values.paragraph.align, lean(values.paragraph.align));
    let is_boxed = values.paragraph.text_box.width().is_some();
    for line in &mut layout.lines {
        let room = layout.size[0] - line.indent - ink_width(&layout.letters, line);
        let ink = inked(&layout.letters, line);
        let seen = ink.len();
        let spaces = ink.iter().filter(|l| l.is_space).count();
        let is_spread = align == Align::Justify && is_boxed && line.is_wrapped && spaces > 0;
        let gap = if is_spread { room / spaces as f64 } else { 0.0 };
        // With a lean the indent only takes its share, so the line stays in the middle of what is left.
        line.x = layout.left + line.indent * (1.0 - lean) + room * lean;
        let on_line = layout.letters.get_mut(line.letters.clone()).unwrap_or_default();
        // Spaces at the end go with the paragraph, whatever is before them.
        let level = |(i, l): (usize, &Letter)| if i < seen { l.level } else { l.base_level };
        let levels: Vec<_> = on_line.iter().enumerate().map(level).collect();
        let order = BidiInfo::reorder_visual(&levels);
        let hanging = order.iter().take_while(|i| **i >= seen).filter_map(|i| on_line.get(*i));
        let mut x = if seen == 0 { line.x } else { line.x - hanging.map(|l| l.advance).sum::<f64>() };
        for i in order {
            let Some(letter) = on_line.get_mut(i) else { continue };
            letter.x = x;
            x += letter.advance + if letter.is_space && i < seen { gap } else { 0.0 };
        }
    }
}
