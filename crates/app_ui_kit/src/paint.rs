//! Text and lines, the same everywhere.

use crate::board::zoom_of;
use crate::tokens::{self, Type};
use egui::emath::TSTransform;
use egui::epaint::TextShape;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, FontId, Galley, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2};
use std::sync::Arc;

/// Lays out one line of text. On a board that is zoomed the letters are made as large as they are seen, so they are
/// sharp; `width` = where it is cut off.
fn line_of(painter: &Painter, words: &str, look: Type, color: Color32, width: Option<f32>) -> Arc<Galley> {
    let zoom = zoom_of(painter);
    let font = look.font();
    let mut job = LayoutJob::simple_singleline(words.to_owned(), FontId { size: font.size * zoom, ..font }, color);
    if let Some(width) = width {
        job.wrap = TextWrapping::truncate_at_width(width * zoom);
    }
    let galley = painter.layout_job(job);
    if zoom == 1.0 {
        return galley;
    }
    let mut shape = TextShape::new(Pos2::ZERO, galley, color);
    shape.transform(TSTransform::from_scaling(1.0 / zoom));
    shape.galley
}

/// Draws text and says where it is.
pub fn text(painter: &Painter, at: Pos2, align: Align2, text: impl ToString, look: Type, color: Color32) -> Rect {
    let galley = line_of(painter, &text.to_string(), look, color, None);
    let place = align.anchor_size(at, galley.size());
    put(painter, place, galley, look);
    place
}

/// Text that reads upwards. `align` counts along the text as it is read: its start is at the bottom.
pub fn turned_text(painter: &Painter, at: Pos2, align: Align2, words: &str, look: Type, color: Color32) {
    let galley = painter.layout_no_wrap(words.to_owned(), look.font(), color);
    let from = align.anchor_size(Pos2::ZERO, galley.size()).min;
    // A quarter to the left: right becomes up and down becomes right.
    let start = at + egui::vec2(from.y, -from.x);
    painter.add(TextShape::new(start, galley, color).with_angle(-std::f32::consts::FRAC_PI_2));
}

/// Text that ends with ... when it does not fit. In the middle of `rect` from top to bottom, to one side of it.
pub fn text_in(painter: &Painter, rect: Rect, align: Align2, words: &str, look: Type, color: Color32) -> Rect {
    if rect.width() <= 0.0 {
        return Rect::from_min_size(rect.min, egui::Vec2::ZERO);
    }
    let galley = line_of(painter, words, look, color, Some(rect.width()));
    let place = align.align_size_within_rect(galley.size(), rect);
    put(painter, place, galley, look);
    place
}

/// The end of a text that is too long for `width`: of a path the last part says the most.
pub fn end_of(painter: &Painter, words: &str, width: f32, look: Type) -> String {
    if self::width(painter, words, look) <= width {
        return words.to_owned();
    }
    let starts: Vec<usize> = words.char_indices().map(|(at, _)| at).collect();
    let short = |at: usize| format!("\u{2026}{}", words.get(at..).unwrap_or_default());
    // The first letter from where the rest fits.
    let first = starts.partition_point(|at| self::width(painter, &short(*at), look) > width);
    short(starts.get(first).copied().unwrap_or(words.len()))
}

/// The same, with the parts that were searched for in violet. `found` gives the places of the letters that are.
pub fn text_found(
    painter: &Painter,
    rect: Rect,
    align: Align2,
    words: &str,
    look: (Type, Color32),
    found: &[std::ops::Range<usize>],
) -> Rect {
    if found.is_empty() || rect.width() <= 0.0 {
        return text_in(painter, rect, align, words, look.0, look.1);
    }
    let plain = TextFormat::simple(look.0.font(), look.1);
    // On what is picked the words are violet already.
    let line = if look.1 == tokens::accent() { hairline(tokens::accent()) } else { Stroke::NONE };
    let marked = TextFormat { underline: line, ..TextFormat::simple(look.0.font(), tokens::accent()) };
    let mut job = LayoutJob { wrap: TextWrapping::truncate_at_width(rect.width()), ..LayoutJob::default() };
    let mut at = 0;
    for part in found {
        job.append(words.get(at..part.start).unwrap_or_default(), 0.0, plain.clone());
        job.append(words.get(part.clone()).unwrap_or_default(), 0.0, marked.clone());
        at = part.end;
    }
    job.append(words.get(at..).unwrap_or_default(), 0.0, plain);
    let galley = painter.layout_job(job);
    let place = align.align_size_within_rect(galley.size(), rect);
    put(painter, place, galley, look.0);
    place
}

/// The letters stand on a whole pixel, as high in their row as a browser puts them.
pub(crate) fn put(painter: &Painter, place: Rect, galley: Arc<Galley>, look: Type) {
    let size = look.font().size;
    let above = |part: f32| (part * size).round();
    let zoom = zoom_of(painter);
    let line = place.center().y + (above(tokens::ASCENT) - above(tokens::DESCENT)) / 2.0;
    let line = (line * zoom).floor() / zoom;
    // The letters themselves are not made smaller again with the line they stand on (`line_of`).
    let own_line = galley.rows.first().and_then(|r| Some(r.pos.y + r.row.glyphs.first()?.pos.y / zoom)).unwrap_or(0.0);
    painter.galley(egui::pos2(place.left(), line - own_line), galley, tokens::TEXT);
}

pub fn width(painter: &Painter, words: &str, look: Type) -> f32 {
    line_of(painter, words, look, tokens::TEXT, None).size().x
}

/// The lines the words take when none may be wider than `room`. A word alone is never cut.
pub fn lines_of(painter: &Painter, words: &str, room: f32, look: Type) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split(' ') {
        let longer = lines.last().map(|l| format!("{l} {word}")).filter(|l| width(painter, l, look) <= room);
        match (lines.last_mut(), longer) {
            (Some(last), Some(longer)) => *last = longer,
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// Words on a small plate of their own, over anything.
pub fn tag(painter: &Painter, center: Pos2, words: &str) {
    let wide = width(painter, words, Type::NumberSmall) + 2.0 * tokens::SPACE_2;
    let plate = Rect::from_center_size(center, egui::vec2(wide, tokens::TAG));
    painter.rect_filled(plate, tokens::RADIUS_FLOATING, tokens::floating());
    frame(painter, plate, tokens::RADIUS_FLOATING, tokens::border());
    text(painter, center, Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::TEXT);
}

/// A line all the way round. It begins in the middle of a side: egui cuts sharp corners off on open lines, but draws them
/// without an end on closed ones, right across the window.
pub fn around(points: &[Pos2], stroke: Stroke) -> egui::Shape {
    let [first, second, ..] = points else { return egui::Shape::Noop };
    let middle = *first + (*second - *first) / 2.0;
    let rest = points.iter().skip(1).chain([first]).copied();
    egui::Shape::line(std::iter::once(middle).chain(rest).chain([middle]).collect(), stroke)
}

/// How a square to take hold of looks.
#[derive(Debug, Clone, Copy)]
pub struct Knot {
    /// From the middle to the middle of its edge.
    pub half: f32,
    pub fill: Color32,
    pub edge: Stroke,
    /// Lies under all of it and reaches a little outside, so it is seen on anything.
    pub under: Option<Color32>,
}

/// How far what is under a square to take hold of reaches outside it.
const UNDER: f32 = 0.75;

/// A square to take hold of, over a picture. All of it is counted in whole pixels from the pixel its place is in, so
/// it is the same on every side and equally large wherever it is moved. Rectangles that egui lays on the pixels one by
/// one are not: their edges then jump from side to side.
pub fn knot(painter: &Painter, at: Pos2, look: Knot) {
    painter.add(knot_mesh(painter.ctx().pixels_per_point(), at, look));
}

fn knot_mesh(pixels: f32, at: Pos2, look: Knot) -> Mesh {
    let middle = (at.to_vec2() * pixels).floor() + egui::Vec2::splat(0.5);
    // Half of an odd number of pixels.
    let reach = |half: f32| (half * pixels - 0.5).round().max(0.0) + 0.5;
    let square =
        |reach: f32| Rect::from_center_size((middle / pixels).to_pos2(), egui::Vec2::splat(2.0 * reach / pixels));
    let outer = reach(look.half + look.edge.width / 2.0);
    let inner = reach(look.half - look.edge.width / 2.0).min((outer - 1.0).max(0.5));
    let (whole, within) = (square(outer), square(inner));
    let mut mesh = Mesh::default();
    if let Some(under) = look.under {
        let reach = reach(look.half + look.edge.width / 2.0 + UNDER).max(outer + 1.0);
        mesh.add_colored_rect(square(reach), under);
    }
    let sides = [
        Rect::from_min_max(whole.min, pos2(whole.right(), within.top())),
        Rect::from_min_max(pos2(whole.left(), within.bottom()), whole.max),
        Rect::from_min_max(pos2(whole.left(), within.top()), within.left_bottom()),
        Rect::from_min_max(within.right_top(), pos2(whole.right(), within.bottom())),
    ];
    sides.into_iter().for_each(|side| mesh.add_colored_rect(side, look.edge.color));
    mesh.add_colored_rect(within, look.fill);
    mesh
}

pub fn hairline(color: Color32) -> Stroke {
    Stroke::new(tokens::HAIRLINE, color)
}

pub fn frame(painter: &Painter, rect: Rect, radius: impl Into<egui::CornerRadius>, color: Color32) {
    painter.rect_stroke(rect, radius, hairline(color), StrokeKind::Inside);
}

/// A line along the bottom, inside `rect`.
pub fn bottom_line(painter: &Painter, rect: Rect, color: Color32) {
    let line = Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - tokens::HAIRLINE), rect.max);
    painter.rect_filled(line, tokens::SQUARE, color);
}

/// A standing line, one pixel wide.
pub fn standing_line(painter: &Painter, x: f32, top: f32, bottom: f32, color: Color32) {
    let line = Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + tokens::HAIRLINE, bottom));
    painter.rect_filled(line, tokens::SQUARE, color);
}

/// How much of something is done, 0 to 1.
pub fn progress(painter: &Painter, rect: Rect, part: f32) {
    let line = Rect::from_center_size(rect.center(), egui::vec2(rect.width(), tokens::PROGRESS));
    painter.rect_filled(line, tokens::RADIUS_SMALL, tokens::surface_overlay());
    let done = line.with_max_x(line.left() + line.width() * part.clamp(0.0, 1.0));
    painter.rect_filled(done, tokens::RADIUS_SMALL, tokens::accent());
}

/// The pattern under everything see-through.
pub fn checker(painter: &Painter, rect: Rect) {
    let seen = rect.intersect(painter.clip_rect());
    if !seen.is_positive() {
        return;
    }
    let [light, dark] = tokens::checker();
    painter.rect_filled(seen, tokens::SQUARE, light);
    let size = tokens::CHECKER_SIZE;
    let cells = |from: f32, to: f32, start: f32| {
        (((from - start) / size).floor() as i32)..(((to - start) / size).ceil() as i32)
    };
    let mut mesh = egui::Mesh::default();
    for row in cells(seen.top(), seen.bottom(), rect.top()) {
        for column in cells(seen.left(), seen.right(), rect.left()).filter(|c| (c + row) % 2 != 0) {
            let min = rect.min + egui::vec2(column as f32, row as f32) * size;
            mesh.add_colored_rect(Rect::from_min_size(min, egui::vec2(size, size)).intersect(seen), dark);
        }
    }
    painter.add(mesh);
}

/// Slanting lines over a part where there is nothing.
pub fn hatch(painter: &Painter, rect: Rect) {
    let seen = rect.intersect(painter.clip_rect());
    if !seen.is_positive() {
        return;
    }
    painter.rect_filled(seen, tokens::SQUARE, tokens::HATCH_DIM);
    let (inside, high) = (painter.with_clip_rect(seen), rect.height());
    // Counted from the edge of the whole part, so they stand still when he goes sideways.
    let first = ((seen.left() - rect.left()) / tokens::HATCH_STEP).floor();
    let mut x = rect.left() + first * tokens::HATCH_STEP;
    while x < seen.right() + high {
        inside.line_segment([Pos2::new(x, rect.top()), Pos2::new(x - high, rect.bottom())], hairline(tokens::HATCH));
        x += tokens::HATCH_STEP;
    }
}

/// A small picture with the corners of what it stands in. `part` = what is seen of it, 0 to 1.
pub fn rounded_picture(painter: &Painter, rect: Rect, picture: egui::TextureId, part: Rect) {
    let shape = egui::epaint::RectShape::filled(rect, tokens::RADIUS, tokens::AS_IT_IS);
    painter.add(shape.with_texture(picture, part));
}

/// The sign for a keyframe.
pub fn diamond(painter: &Painter, center: Pos2, size: f32, fill: Color32, edge: Stroke) {
    let far = size * std::f32::consts::FRAC_1_SQRT_2;
    let corners = [(0.0, -far), (far, 0.0), (0.0, far), (-far, 0.0)];
    let points = corners.map(|(x, y)| center + egui::vec2(x, y));
    painter.add(egui::Shape::convex_polygon(points.to_vec(), fill, edge));
}

/// Where something will land, or was: the ONE look for that, everywhere.
pub fn ghost(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
    dashed(painter, rect, tokens::accent());
}

/// A dashed frame: something can be there.
pub fn dashed(painter: &Painter, rect: Rect, color: Color32) {
    let line = rect.shrink(tokens::HAIRLINE / 2.0);
    let corners = [line.left_top(), line.right_top(), line.right_bottom(), line.left_bottom(), line.left_top()];
    let [dash, gap] = tokens::DASH;
    painter.extend(egui::Shape::dashed_line(&corners, hairline(color), dash, gap));
}

/// Points along a part of a circle, from one direction to another in degrees, clockwise from the right.
pub fn arc(center: Pos2, radius: f32, [from, to]: [f32; 2]) -> Vec<Pos2> {
    let steps = ((to - from).abs() / 3.0).ceil().max(1.0);
    let at = |i: i32| center + egui::Vec2::angled((from + (to - from) * i as f32 / steps).to_radians()) * radius;
    (0..=steps as i32).map(at).collect()
}

/// The colours from left to right, the same way apart.
pub fn across(rect: Rect, colors: &[Color32]) -> Shape {
    let mut mesh = Mesh::default();
    let last = (colors.len().max(2) - 1) as f32;
    for (i, color) in colors.iter().enumerate() {
        let x = rect.left() + rect.width() * i as f32 / last;
        mesh.colored_vertex(pos2(x, rect.top()), *color);
        mesh.colored_vertex(pos2(x, rect.bottom()), *color);
        if i > 0 {
            let first = 2 * i as u32 - 2;
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 2, first + 3);
        }
    }
    Shape::mesh(mesh)
}

/// A shape without hollows, with a colour in each corner that goes over into the next.
pub fn shaded(corners: impl IntoIterator<Item = (Pos2, Color32)>) -> Shape {
    let mut mesh = Mesh::default();
    corners.into_iter().for_each(|(at, color)| mesh.colored_vertex(at, color));
    for i in 2..mesh.vertices.len() as u32 {
        mesh.add_triangle(0, i - 1, i);
    }
    Shape::mesh(mesh)
}

/// All from a line up to this height. The line goes from left to right.
pub fn above(line: &[Pos2], top: f32, color: Color32) -> Shape {
    let mut mesh = Mesh::default();
    for (i, at) in line.iter().enumerate() {
        mesh.colored_vertex(pos2(at.x, top), color);
        mesh.colored_vertex(*at, color);
        if i > 0 {
            let first = 2 * i as u32 - 2;
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 2, first + 3);
        }
    }
    Shape::mesh(mesh)
}

/// Takes the corners off what was drawn in `rect`: a mesh has none of its own. `around` = what is beside it.
pub fn rounded(painter: &Painter, rect: Rect, corners: egui::CornerRadius, around: Color32) {
    let wide = f32::from(corners.nw) / 2.0;
    painter.rect_stroke(rect, corners, Stroke::new(wide, around), StrokeKind::Outside);
}

/// Dashes as long as the gaps between them, straight down or straight across.
pub fn dashes(painter: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    let seen = painter.clip_rect().expand(stroke.width);
    let line = Rect::from_two_pos(from, to);
    if !seen.intersects(line) {
        return;
    }
    // Only what is seen: a clip can be a million pixels long.
    let step = 2.0 * tokens::DASH[0];
    let skipped = |start: f32, edge: f32| ((edge - start) / step).floor().max(0.0) * step;
    let from = line.min + egui::vec2(skipped(line.left(), seen.left()), skipped(line.top(), seen.top()));
    let to = line.max.min(seen.max).max(from);
    painter.extend(egui::Shape::dashed_line(&[from, to], stroke, tokens::DASH[0], tokens::DASH[0]));
}

/// Around a panel where only some layers are shown.
pub fn solo_frame(painter: &Painter, rect: Rect) {
    let rect = rect.shrink(tokens::HAIRLINE / 2.0);
    let sides = [
        (rect.left_top(), rect.right_top()),
        (rect.left_bottom(), rect.right_bottom()),
        (rect.left_top(), rect.left_bottom()),
        (rect.right_top(), rect.right_bottom()),
    ];
    sides.iter().for_each(|(from, to)| dashes(painter, *from, *to, hairline(tokens::accent())));
}

/// How much room the cap of a key takes.
pub fn key_size(painter: &Painter, key: &str) -> egui::Vec2 {
    egui::vec2(width(painter, key, Type::NumberSmall).ceil() + 10.0, 18.0)
}

/// A key as a cap, ending at `right`. Gives where it is.
pub fn key_badge(painter: &Painter, right: Pos2, key: &str) -> Rect {
    let size = key_size(painter, key);
    let cap = Rect::from_min_size(right - egui::vec2(size.x, size.y / 2.0), size);
    painter.rect_filled(cap, tokens::RADIUS_SMALL, tokens::surface_overlay());
    text(painter, cap.center(), Align2::CENTER_CENTER, key, Type::NumberSmall, tokens::TEXT);
    cap
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far from the points the line reaches, as it is drawn.
    fn reach(shape: egui::Shape) -> f32 {
        let options = egui::epaint::TessellationOptions::default();
        let mut mesh = egui::Mesh::default();
        let mut tessellator = egui::epaint::Tessellator::new(1.0, options, [1, 1], Vec::new());
        tessellator.tessellate_shape(shape, &mut mesh);
        mesh.vertices.iter().map(|v| v.pos.to_vec2().length()).fold(0.0, f32::max)
    }

    #[test]
    fn a_needle_does_not_reach_across_the_window() {
        let needle = [pos2(0.0, 0.0), pos2(100.0, 0.05), pos2(0.0, 0.1)];
        let stroke = Stroke::new(2.0, crate::tokens::accent());
        assert!(reach(around(&needle, stroke)) < 110.0);
        assert!(reach(egui::Shape::closed_line(needle.to_vec(), stroke)) > 110.0, "or egui does it by itself now");
    }

    /// How far each of its rectangles reaches from the pixel its place is in, in pixels.
    fn sides(pixels: f32, at: Pos2, look: Knot) -> Vec<[i32; 4]> {
        let from = (at.to_vec2() * pixels).floor();
        let mesh = knot_mesh(pixels, at, look);
        let corners = mesh.vertices.chunks(4).map(|c| {
            let rect = Rect::from_points(&c.iter().map(|v| v.pos).collect::<Vec<_>>());
            [
                rect.left() * pixels - from.x,
                rect.top() * pixels - from.y,
                rect.right() * pixels - from.x,
                rect.bottom() * pixels - from.y,
            ]
        });
        let whole = |n: f32| {
            assert!((n - n.round()).abs() < 0.01, "{n} is between two pixels");
            n.round() as i32
        };
        corners.map(|c| c.map(whole)).collect()
    }

    #[test]
    fn a_square_to_take_hold_of_looks_the_same_wherever_it_is() {
        for pixels in [1.0, 1.25, 1.5, 1.75, 2.0] {
            for (half, under) in [(3.5, None), (5.0, Some(crate::tokens::HALO)), (6.5, Some(crate::tokens::HALO))] {
                let edge = Stroke::new(1.5, crate::tokens::TEXT);
                let look = Knot { half, fill: crate::tokens::accent(), edge, under };
                let first = sides(pixels, pos2(300.0, 200.0), look);
                let (outer, inner) = (first[0], first[first.len() - 1]);
                for [left, top, right, bottom] in [outer, inner].into_iter().filter(|_| under.is_some()) {
                    // The pixel in the middle reaches from 0 to 1.
                    assert_eq!([-left, -top, bottom - 1], [right - 1; 3], "as far to every side at {pixels}");
                }
                for n in 0..40 {
                    let at = pos2(300.0 + n as f32 * 0.13, 200.0 + n as f32 * 0.09);
                    assert_eq!(sides(pixels, at, look), first, "at {at:?}, {pixels}");
                }
            }
        }
    }
}
