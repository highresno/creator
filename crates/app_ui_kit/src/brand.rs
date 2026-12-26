use crate::tokens;
use egui::epaint::{PathShape, PathStroke};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2};

const BLADES: usize = 3;
/// From the middle, on a square of 16: how far out the blades go, and the corners of the hole.
const OUTER: f32 = 6.4;
const HOLE: f32 = 3.25;
/// Where between the two ends of a blade it has the colour in the middle.
const TURN: f32 = 0.45;

/// The sign in the top left corner: a shutter of three blades, and what is open between them is a play mark.
/// As `crates/video_app/icon/`.
pub fn brand(painter: &Painter, rect: Rect) {
    let scale = rect.width() / 16.0;
    let colors = tokens::brand();
    painter.rect_filled(rect, tokens::RADIUS, colors.tile);
    for (n, shades) in colors.blades.into_iter().enumerate() {
        let points: Vec<Pos2> = blade(n).into_iter().map(|p| rect.center() + p * scale).collect();
        let [edge, near, far] = [points[0], points[1], points[3]];
        painter.add(shaded(&points, [near, far], shades));
        painter.line_segment([edge, near], Stroke::new(scale / 8.0, tokens::faded(colors.edge, 0.55)));
    }
}

/// Out along one side of the hole, in to its corner, along the next side and out again, and back around.
fn blade(n: usize) -> Vec<Vec2> {
    let corner = |k: usize| Vec2::angled(std::f32::consts::TAU * k as f32 / BLADES as f32) * HOLE;
    let out = |k: usize| {
        let (from, to) = (corner(k), corner(k + 1));
        let way = (to - from).normalized();
        let along = to.dot(way);
        to + way * ((along * along - to.length_sq() + OUTER * OUTER).sqrt() - along)
    };
    let (start, end) = (out(n), out(n + 1));
    let turn = std::f32::consts::TAU / BLADES as f32;
    let around = (1..24).map(|i| Vec2::angled(end.angle() - turn * i as f32 / 24.0) * OUTER);
    [start, corner(n + 1), corner(n + 2), end].into_iter().chain(around).collect()
}

/// A convex shape that goes from the first colour to the last on the way between two points.
fn shaded(points: &[Pos2], [from, to]: [Pos2; 2], colors: [Color32; 3]) -> Shape {
    let way = (to - from) / (to - from).length_sq();
    let part = move |p: Pos2| (p - from).dot(way);
    let color = move |p: Pos2| match part(p).clamp(0.0, 1.0) {
        t if t < TURN => colors[0].lerp_to_gamma(colors[1], t / TURN),
        t => colors[1].lerp_to_gamma(colors[2], (t - TURN) / (1.0 - TURN)),
    };
    let mut mesh = Mesh::default();
    // Between two corners a mesh goes evenly, so it is cut where the colours turn.
    for [low, high] in [[f32::MIN, 0.0], [0.0, TURN], [TURN, 1.0], [1.0, f32::MAX]] {
        let piece = cut(&cut(points, |p| part(p) - low), |p| high - part(p));
        let first = mesh.vertices.len() as u32;
        piece.iter().for_each(|p| mesh.colored_vertex(*p, color(*p)));
        (2..piece.len() as u32).for_each(|i| mesh.add_triangle(first, first + i - 1, first + i));
    }
    // A mesh has hard edges. The line makes them soft.
    let stroke = PathStroke::new_uv(tokens::HAIRLINE, move |_, p| color(p)).with_kind(StrokeKind::Middle);
    let edge = PathShape { points: points.to_vec(), closed: true, fill: Color32::TRANSPARENT, stroke };
    Shape::Vec(vec![Shape::mesh(mesh), Shape::Path(edge)])
}

/// The part of a convex shape where `side` is not below zero.
fn cut(points: &[Pos2], side: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut kept = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        let next = points[(i + 1) % points.len()];
        let (here, there) = (side(p), side(next));
        if here >= 0.0 {
            kept.push(p);
        }
        if (here >= 0.0) != (there >= 0.0) {
            let t = here / (here - there);
            kept.push(pos2(egui::lerp(p.x..=next.x, t), egui::lerp(p.y..=next.y, t)));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blades_meet_around_a_play_mark() {
        let blades: Vec<Vec<Vec2>> = (0..BLADES).map(blade).collect();
        for (n, points) in blades.iter().enumerate() {
            let next = &blades[(n + 1) % BLADES];
            assert!((points[3] - next[0]).length() < 1e-3, "blade {n} ends where the next begins");
            assert!(points.iter().all(|p| p.length() < OUTER + 1e-3));
        }
        // The point of the play mark is to the right.
        assert!((blades[2][1] - Vec2::new(HOLE, 0.0)).length() < 1e-3);
    }

    #[test]
    fn a_cut_keeps_one_side() {
        let square = [pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 4.0), pos2(0.0, 4.0)];
        assert_eq!(cut(&square, |p| p.x - 1.0).iter().map(|p| p.x).fold(f32::MAX, f32::min), 1.0);
        assert!(cut(&square, |p| p.x - 9.0).is_empty());
    }
}
