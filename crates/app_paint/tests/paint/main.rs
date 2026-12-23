#![cfg(test)]

mod drawings;
mod strokes;

use app_project::content::BrushStroke;

/// A sharp stroke, 10 pixels wide.
fn stroke(points: &[[f64; 3]]) -> BrushStroke {
    BrushStroke {
        erase: false,
        size: 10.0,
        hardness: 1.0,
        opacity: 1.0,
        flow: 1.0,
        color: [1.0; 4],
        points: points.to_vec(),
    }
}
