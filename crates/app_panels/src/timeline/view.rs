//! Where time and tracks are in the timeline. Only numbers, so it can be tested without a window.

use app_project::{Comp, Span};
use app_time::Frame;
use app_ui_kit::{Rect, tokens};

/// The size of the part with the clips.
pub type Room = [f32; 2];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The frame at the left edge.
    pub first: f64,
    /// Pixels for each frame.
    pub scale: f64,
    /// Pixels from the top of the room up to the bottom of the lowest track.
    pub base: f32,
    pub row: f32,
}

const SMALLEST: f64 = 1e-4;
const LARGEST: f64 = 120.0;

impl Default for View {
    fn default() -> Self {
        Self { first: 0.0, scale: 4.0, base: 0.0, row: tokens::TRACK }
    }
}

impl View {
    pub fn x(&self, frame: f64) -> f32 {
        ((frame - self.first) * self.scale) as f32
    }

    pub fn frame(&self, x: f32) -> f64 {
        f64::from(x) / self.scale + self.first
    }

    /// The top of a track, counted from the lowest.
    pub fn top(&self, track: usize) -> f32 {
        self.base - (track as f32 + 1.0) * self.row
    }

    /// The track at a height, `None` under the lowest.
    pub fn track(&self, y: f32) -> Option<usize> {
        (y < self.base).then(|| ((self.base - y) / self.row).floor() as usize)
    }

    pub fn zoom(&mut self, times: f32, x: f32) {
        let at = self.frame(x);
        self.scale = (self.scale * f64::from(times)).clamp(SMALLEST, LARGEST);
        self.first = at - f64::from(x) / self.scale;
    }

    /// Everything there is, with a margin around it.
    pub fn fit(&mut self, comp: &Comp, [w, h]: Room) {
        let all = extent(comp);
        let margin = tokens::TIME_MARGIN;
        let length = (all.end - all.start).0.max(1) as f64;
        self.scale = (f64::from((w - 2.0 * margin).max(1.0)) / length).clamp(SMALLEST, LARGEST);
        self.first = all.start.0 as f64 - f64::from(margin) / self.scale;
        self.row = row_height(comp, self.scale, [w, h]);
        let tracks = used_tracks(comp) as f32 * self.row;
        self.base = if tracks <= h - 2.0 * margin { (h + tracks) / 2.0 } else { h - margin };
    }

    /// The part of a clip that can be seen, and the whole of it.
    pub fn clip(&self, room: Rect, span: Span, track: usize) -> Rect {
        let top = room.top() + self.top(track) + tokens::CLIP_INSET;
        let left = room.left() + self.x(span.start.0 as f64);
        let right = room.left() + self.x(span.end.0 as f64);
        let bottom = top + self.row - 2.0 * tokens::CLIP_INSET - tokens::HAIRLINE;
        Rect::from_min_max(app_ui_kit::pos2(left, top), app_ui_kit::pos2(right.max(left + 2.0), bottom))
    }
}

fn extent(comp: &Comp) -> Span {
    comp.layers().fold(comp.range, |all, layer| Span {
        start: all.start.min(layer.span.start),
        end: all.end.max(layer.span.end),
    })
}

/// Up to the highest track with something on it.
pub fn used_tracks(comp: &Comp) -> usize {
    let used = |id| comp.layers().any(|l| l.track == id);
    comp.tracks.iter().rposition(|t| used(t.id)).map_or(1, |i| i + 1)
}

/// Tracks are lower the more time he sees, and never lower than a row of values. It follows from the zoom, the panel and
/// the number of tracks alone, so the same view always looks the same.
pub fn row_height(comp: &Comp, scale: f64, [w, h]: Room) -> f32 {
    let (tallest, lowest) = (tokens::TRACK, tokens::SUB_ROW);
    let margin = 2.0 * tokens::TIME_MARGIN;
    let all = ((h - margin) / used_tracks(comp) as f32).clamp(lowest, tallest);
    let length = (comp.range.end - comp.range.start).0.max(1) as f64;
    let fitted = f64::from((w - margin).max(1.0)) / length;
    let closer = (scale / fitted.max(1e-9)).log2().clamp(-1.0, 1.0) as f32;
    let goal = if closer < 0.0 { lowest } else { tallest };
    let by_zoom = all * (goal / all).powf(closer.abs());
    // Tallest up to a minute across the panel, lowest from ten.
    let minutes = f64::from(w) / scale / comp.fps.per_second() / 60.0;
    let by_time = tallest * (lowest / tallest).powf(minutes.max(1e-6).log10().clamp(0.0, 1.0) as f32);
    by_zoom.min(by_time)
}

/// Frames between two numbers on the ruler, and between two small lines.
pub fn ruler_steps(scale: f64, fps: i64) -> [i64; 2] {
    let seconds = [1, 2, 5, 10, 30, 60, 300, 600, 1800, 3600].map(|s| s * fps);
    let steps = [1, 2, 5, 10].into_iter().chain(seconds);
    let large = steps.clone().find(|s| *s as f64 * scale >= f64::from(tokens::TICK));
    let large = large.or(steps.last()).unwrap_or(1).max(1);
    let small = match large / fps {
        0 => large / 5,
        1 => large / 5,
        s if s >= 10 => large / 10,
        s => large / s,
    };
    [large, small.max(1)]
}

pub fn nearest(frame: f64) -> Frame {
    Frame(frame.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::{Name, Place, Store};
    use app_time::Fps;

    fn comp(frames: i64) -> Comp {
        let mut store = Store::default();
        let id = store
            .edit("test", Place::default(), |e| {
                Ok(e.add_comp(Name::Word("test".into()), [100, 100], Fps::FPS_25, Frame(frames)))
            })
            .unwrap();
        store.project().comp(id).unwrap().as_ref().clone()
    }

    #[test]
    fn fitting_leaves_the_same_margin_on_both_sides() {
        let mut view = View::default();
        view.fit(&comp(250), [1310.0, 216.0]);
        assert_eq!((view.x(0.0), view.x(250.0)), (24.0, 1286.0));
        assert_eq!((view.row, view.top(0)), (48.0, 84.0));
        assert_eq!((view.track(84.5), view.track(83.0), view.track(133.0)), (Some(0), Some(1), None));
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let mut view = View::default();
        let before = view.frame(300.0);
        view.zoom(1.7, 300.0);
        assert!((view.frame(300.0) - before).abs() < 1e-9);
    }

    #[test]
    fn tracks_get_lower_for_a_long_film() {
        let room = [1310.0, 216.0];
        let height = |frames: i64| {
            let mut view = View::default();
            view.fit(&comp(frames), room);
            view.row
        };
        assert_eq!(height(250), 48.0);
        assert!(height(25 * 60 * 5) < 40.0);
        assert_eq!(height(25 * 60 * 60), 22.0);
    }

    #[test]
    fn the_ruler_counts_frames_up_close_and_seconds_from_afar() {
        assert_eq!(ruler_steps(5.0, 25), [25, 5]);
        assert_eq!(ruler_steps(70.0, 25), [1, 1]);
        assert_eq!(ruler_steps(1.0, 25), [125, 25]);
    }
}
