//! The same movement as a row of dots, one for each frame, and a ball that runs along it while the pointer is here.

use super::way::{Picture, Way};
use app_ui_kit::{Rect, Ui, pos2, tokens};

/// So long the ball rests at the end.
const REST: f64 = 0.6;
/// Closer than this they are one line.
const MOST: usize = 80;

pub fn show(ui: &Ui, rect: Rect, picture: Option<&Picture>) {
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::bg());
    let Some(picture) = picture else { return };
    let [first, last] = picture.ends();
    let long = (last - first).max(1.0);
    let value = |part: f64| {
        let frame = first + long * part;
        let is_on = |w: &&Way| frame <= w.frames[1].0 as f64 + 1e-6;
        let way = picture.ways.iter().find(is_on).or(picture.ways.last());
        way.map_or(0.0, |w| w.value(w.ease.at(((frame - w.frames[0].0 as f64) / w.long()).clamp(0.0, 1.0))))
    };
    let count = (long as usize).clamp(1, MOST);
    let values: Vec<_> = (0..=count).map(|i| value(i as f64 / count as f64)).collect();
    let (lo, hi) = values.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let inside = rect.shrink2(app_ui_kit::vec2(tokens::SPACE_4, 0.0));
    let place = |v: f64| {
        let part = if hi > lo { (v - lo) / (hi - lo) } else { 0.0 };
        pos2(inside.left() + inside.width() * part as f32, rect.center().y)
    };
    let quiet = tokens::faded(tokens::accent(), tokens::EASE_DOT_FILL);
    for v in &values {
        ui.painter().circle_filled(place(*v), tokens::EASE_DOT, quiet);
    }
    // Nothing moves by itself while he works somewhere else.
    if ui.ctx().pointer_latest_pos().is_some_and(|at| ui.clip_rect().contains(at)) {
        let seconds = long / picture.fps.per_second();
        let time = ui.input(|i| i.time).rem_euclid(seconds + REST);
        ui.painter().circle_filled(place(value((time / seconds).min(1.0))), tokens::EASE_DOT + 1.0, tokens::accent());
        ui.ctx().request_repaint();
    }
}
