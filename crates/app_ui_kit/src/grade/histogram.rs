//! How much there is of each tone in what comes out of the effect. He pulls at the part of it that he wants to move.

use crate::buttons::tip;
use crate::fields::{Field, named_and_dragged};
use crate::paint::{hairline, standing_line, text};
use crate::thumbs::counted;
use crate::tokens::{self, Type};
use crate::{Desk, numbers, rows};
use app_project::{Address, ItemId, Thing};
use egui::{Align2, Color32, CursorIcon, Mesh, Rect, Sense, Shape, Ui, pos2, vec2};

/// The parts from left to right: where each ends, and what is pulled there.
const PARTS: [(f32, &str); 5] = [
    (0.1, "grade_blacks"),
    (0.3, "grade_shadows"),
    (0.7, "exposure"),
    (0.9, "grade_highlights"),
    (1.0, "grade_whites"),
];
/// So much of the picture must have lost its tones before the corner lights up.
const SOME: f32 = 0.0005;

/// Red, green and blue from black to white, the most of them is 1, and whether some of it has become all black or white.
#[derive(Debug, Clone, PartialEq)]
pub struct Histogram {
    tones: [Vec<f32>; 3],
    lost: [bool; 2],
}

impl Histogram {
    /// `rgba` = 8 bits each, multiplied with alpha.
    pub fn count(rgba: &[u8]) -> Self {
        let ([_, red, green, blue], many) = counted(rgba);
        let all = [red, green, blue];
        let at_end = |end: usize| all.iter().any(|tones| tones.get(end).is_some_and(|n| *n > many * SOME));
        let lost = [at_end(0), at_end(255)];
        // The ends would else be so high that nothing between them is seen.
        let near = |tones: &[f32], i: usize, by: i32| {
            tones.get((i as i32 + by).clamp(1, 254) as usize).copied().unwrap_or(0.0)
        };
        let soft = |tones: &Vec<f32>| -> Vec<f32> {
            let of =
                |i| [(-2, 1.0), (-1, 4.0), (0, 6.0), (1, 4.0), (2, 1.0)].map(|(by, much)| near(tones, i, by) * much);
            (0..tones.len()).map(|i| of(i).iter().sum::<f32>() / 16.0).collect()
        };
        let mut tones = all.each_ref().map(soft);
        let mut sorted: Vec<f32> = tones.iter().flatten().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let top = sorted.get(sorted.len() * 985 / 1000).copied().unwrap_or(0.0) * 1.12;
        tones.iter_mut().flatten().for_each(|n| *n = (*n / top.max(1.0)).min(1.0));
        Self { tones, lost }
    }
}

pub(super) fn histogram(ui: &mut Ui, desk: &mut Desk, effect: ItemId, place: Rect) -> f32 {
    desk.grading.wanted.borrow_mut().insert(effect);
    let whole = Rect::from_min_size(
        pos2(place.left() + tokens::SPACE_2, place.top() + tokens::SPACE_1),
        vec2(place.width() - 2.0 * tokens::SPACE_2, tokens::HISTOGRAM),
    );
    ui.painter().rect_filled(whole, tokens::RADIUS, tokens::bg());
    let owner = Thing::Item(effect);
    let mut told = None;
    let mut left = whole.left();
    for (end, key) in PARTS {
        let part = Rect::from_x_y_ranges(left..=whole.left() + whole.width() * end, whole.y_range());
        left = part.right();
        let at = Address::new(owner, key);
        let Some(spec) = desk.app.store.project().spec(&at).map(|s| s.into_owned()) else { continue };
        let id = ui.scope_id().with(("histogram", &at));
        let response = named_and_dragged(ui, desk, &Field { at: &at, spec: &spec, id, small: false }, part);
        let response = response.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
        if response.dragged() || (response.hovered() && told.is_none()) {
            ui.painter().rect_filled(part, tokens::SQUARE, tokens::surface_raised());
            told = desk.app.value_now(&at).and_then(|v| v.numbers().first().copied()).map(|n| (spec, n));
        }
    }
    if let Some(histogram) = desk.grading.histograms.get(&effect) {
        for (tones, color) in histogram.tones.iter().zip(tokens::HISTOGRAM_COLORS) {
            ui.painter().add(standing(tones, whole, color));
        }
    }
    let under = Rect::from_min_size(whole.left_bottom(), vec2(whole.width(), tokens::CONTROL_TINY));
    let seen = desk.grading.after.get(&effect).zip(desk.grading.under);
    let seen = seen.and_then(|(after, at)| after.color(desk.app.before_effect(effect, at)?));
    for (n, color) in seen.iter().flatten().zip(tokens::COLOR_LINES) {
        let x = whole.left() + (whole.width() - tokens::HAIRLINE) * n / 255.0;
        standing_line(ui.painter(), x, whole.top(), whole.bottom(), color);
    }
    if let Some(color) = seen.filter(|_| told.is_none()) {
        let words = ["port.red", "port.green", "port.blue"].map(app_labels::text);
        let one = |(name, n): (&str, f32)| format!("{} {n}", name.chars().next().unwrap_or_default());
        let words = words.into_iter().zip(color).map(one).collect::<Vec<_>>().join("   ");
        text(ui.painter(), under.center(), Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::TEXT_MUTED);
    }
    if let Some((spec, n)) = told {
        let sign = if n > 0.0 { "+" } else { "" };
        let words = format!("{}  {sign}{}", rows::name_of(&spec), numbers::shown(n, spec.decimals));
        text(ui.painter(), under.center(), Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::TEXT_MUTED);
    }
    corners(ui, desk, effect, under);
    under.bottom() + tokens::SPACE_1 - place.top()
}

/// Lit when something is lost at that end; a press marks where in the picture it is.
fn corners(ui: &Ui, desk: &mut Desk, effect: ItemId, under: Rect) {
    let lost = desk.grading.histograms.get(&effect).map_or([false; 2], |h| h.lost);
    let mut on = desk.grading.clipped.get(&effect).copied().unwrap_or_default();
    let ends = [
        ("clipped_blacks", under.left(), "grade.show_clipped_blacks", tokens::LOST_BLACK),
        ("clipped_whites", under.right() - tokens::CONTROL_TINY, "grade.show_clipped_whites", tokens::LOST_WHITE),
    ];
    for (((name, left, words, lit), lost), on) in ends.into_iter().zip(lost).zip(&mut on) {
        let rect = Rect::from_min_size(pos2(left, under.top()), egui::Vec2::splat(tokens::CONTROL_TINY));
        let response = ui.interact(rect, ui.scope_id().with((name, effect)), Sense::click());
        let inside = Rect::from_center_size(rect.center(), egui::Vec2::splat(tokens::ICON_CROSS - 1.0));
        // The right angle is at the outer lower corner.
        let ends = [inside.left_bottom(), inside.right_bottom()];
        let top = if left > under.left() { inside.right_top() } else { inside.left_top() };
        let points = vec![top, ends[1], ends[0]];
        let (fill, edge) = match (lost, *on, response.hovered()) {
            (true, ..) => (lit, lit),
            (_, true, _) => (Color32::TRANSPARENT, tokens::accent()),
            (_, _, true) => (Color32::TRANSPARENT, tokens::TEXT),
            _ => (Color32::TRANSPARENT, tokens::BORDER_CONTROL),
        };
        if *on {
            ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
        }
        ui.painter().add(Shape::convex_polygon(points, fill, hairline(edge)));
        if response.clicked() {
            *on = !*on;
        }
        tip(response, app_labels::text(words), None);
    }
    desk.grading.clipped.insert(effect, on);
}

fn standing(tones: &[f32], rect: Rect, color: Color32) -> Shape {
    let mut mesh = Mesh::default();
    let step = rect.width() / (tones.len().max(2) - 1) as f32;
    for (i, much) in (0_u32..).zip(tones) {
        let x = rect.left() + step * i as f32;
        mesh.colored_vertex(pos2(x, rect.bottom() - rect.height() * tokens::HISTOGRAM_TOP * much), color);
        mesh.colored_vertex(pos2(x, rect.bottom()), color);
        if i > 0 {
            let at = 2 * i;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    mesh.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_lost_is_known_and_what_is_empty_does_not_count() {
        let grey = [100, 100, 100, 255].repeat(500);
        let plain = Histogram::count(&grey);
        assert_eq!(plain.lost, [false; 2]);
        assert!(plain.tones[0][100] > plain.tones[0][120]);
        let half_white = [128, 128, 128, 128];
        let lost = Histogram::count(&[grey.clone(), half_white.repeat(5)].concat()).lost;
        assert_eq!(lost, [false, true]);
        assert_eq!(Histogram::count(&[grey, vec![0; 400]].concat()), plain);
        assert_eq!(Histogram::count(&[]).lost, [false; 2]);
    }
}
