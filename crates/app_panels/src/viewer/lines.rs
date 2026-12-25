//! Lines over the picture. Each has a dark edge, so it is seen on anything.

use app_ui_kit::paint::around;
use app_ui_kit::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, tokens};

/// How much wider the dark edge is than the line.
pub const EDGE: f32 = 2.0;
pub const DASH: [f32; 2] = [4.0, 4.0];

#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub width: f32,
    pub color: Color32,
    pub edge: f32,
}

impl Line {
    pub fn new(width: f32, color: Color32) -> Self {
        Self { width, color, edge: EDGE }
    }

    #[must_use]
    pub fn edge(self, edge: f32) -> Self {
        Self { edge, ..self }
    }

    fn strokes(self) -> [Stroke; 2] {
        [Stroke::new(self.width + self.edge, tokens::HALO), Stroke::new(self.width, self.color)]
    }

    pub fn open(self, painter: &Painter, points: &[Pos2]) {
        painter.extend(self.strokes().map(|s| Shape::line(points.to_vec(), s)));
    }

    pub fn closed(self, painter: &Painter, points: &[Pos2]) {
        painter.extend(self.strokes().map(|s| around(points, s)));
    }

    pub fn dashed(self, painter: &Painter, points: &[Pos2], dash: [f32; 2]) {
        self.strokes().into_iter().for_each(|s| dashes(painter, points, s, dash));
    }
}

pub fn dashes(painter: &Painter, points: &[Pos2], stroke: Stroke, [dash, gap]: [f32; 2]) {
    painter.extend(Shape::dashed_line(points, stroke, dash, gap));
}

/// Round again to where it began.
pub fn ring(points: &[Pos2]) -> Vec<Pos2> {
    points.iter().chain(points.first()).copied().collect()
}

pub fn box_points(rect: Rect) -> [Pos2; 4] {
    let Rect { min, max } = rect;
    [min, pos2(max.x, min.y), max, pos2(min.x, max.y)]
}
