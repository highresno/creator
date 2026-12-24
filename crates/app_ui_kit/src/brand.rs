use crate::tokens::{self, BRAND};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

/// The film reel in the top left corner: six parts of a ring around a play mark. On a square of 16.
pub fn brand(painter: &Painter, rect: Rect) {
    const PARTS: usize = 6;
    let scale = rect.width() / 16.0;
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) * scale;
    let [tile, strong, middle, light] = BRAND;
    painter.rect_filled(rect, tokens::RADIUS, tile);
    let colors = [strong, middle, light];
    for (i, color) in (0..PARTS).zip(colors.into_iter().cycle()) {
        let turn = (i as f32 * 60.0 - 60.0).to_radians();
        let arc = |radius: f32, half: f32, steps: i32| {
            (-steps..=steps).map(move |n| {
                let angle = turn + half * n as f32 / steps as f32;
                at(8.0 + radius * angle.cos(), 8.0 + radius * angle.sin())
            })
        };
        // From the middle of the outer edge every other point is in sight, so the fill is right.
        let outer: Vec<Pos2> = arc(6.9, 24.9_f32.to_radians(), 6).collect();
        let inner = arc(4.35, 21.9_f32.to_radians(), 4).rev();
        let (first, second) = outer.split_at(outer.len() / 2);
        let around = second.iter().copied().chain(inner).chain(first.iter().copied());
        painter.add(Shape::convex_polygon(around.collect(), color, Stroke::NONE));
    }
    play(painter, [at(6.7, 5.7), at(10.5, 8.0), at(6.7, 10.3)], strong, scale / 2.0);
}

fn play(painter: &Painter, corners: [Pos2; 3], color: Color32, width: f32) {
    painter.add(Shape::convex_polygon(corners.to_vec(), color, Stroke::new(width, color)));
}
