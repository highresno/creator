//! Where time and tracks are in the timeline. Only numbers, so it can be tested without a window.

use app_project::{Comp, Layer, Span};
use app_time::Frame;
use app_ui_kit::tokens;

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

    pub fn zoom(&mut self, times: f32, x: f32) {
        let at = self.frame(x);
        self.scale = (self.scale * f64::from(times)).clamp(SMALLEST, LARGEST);
        self.first = at - f64::from(x) / self.scale;
    }

    /// Shows a piece of time with a margin around it, and the rows in it. Time alone decides the zoom, the zoom how
    /// high the tracks are, and `rows` then says from where to where the rows reach, counted up from the lowest.
    pub fn show(&mut self, comp: &Comp, time: Span, [w, h]: Room, rows: impl Fn(f32) -> [f32; 2]) {
        let margin = tokens::TIME_MARGIN;
        let length = (time.end - time.start).0.max(1) as f64;
        self.scale = (f64::from((w - 2.0 * margin).max(1.0)) / length).clamp(SMALLEST, LARGEST);
        self.first = time.start.0 as f64 - f64::from(margin) / self.scale;
        self.row = row_height(comp, self.scale, [w, h]);
        let [low, high] = rows(self.row);
        let fits = high - low <= h - 2.0 * margin;
        self.base = if fits { (h + high + low) / 2.0 } else { h - margin + low };
    }

    /// Puts a time, and a place so far up from the lowest row, in the middle. It stops at a margin around everything:
    /// all time there is, and rows so high together.
    pub fn look_at(&mut self, [frame, up]: [f64; 2], all: Span, high: f32, [w, h]: Room) {
        let time = [all.start, all.end].map(|f| f.0 as f64 * self.scale);
        self.first = within(frame * self.scale, f64::from(w), time) / self.scale;
        self.base = within(up, f64::from(h), [0.0, f64::from(high)]) as f32 + h;
    }
}

/// Where a page begins that has `middle` in the middle, or all of it when there is room for that.
fn within(middle: f64, page: f64, [low, high]: [f64; 2]) -> f64 {
    let margin = f64::from(tokens::TIME_MARGIN);
    if high - low + 2.0 * margin <= page {
        return (low + high - page) / 2.0;
    }
    // Not `clamp`: where it only just does not fit, rounding may turn the two ends around.
    (middle - page / 2.0).min(high + margin - page).max(low - margin)
}

/// The whole comp and every clip.
pub fn extent<'a>(comp: &Comp, layers: impl Iterator<Item = &'a Layer>) -> Span {
    layers.fold(comp.range, |all, layer| Span {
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

    fn fit(view: &mut View, frames: i64) {
        let comp = comp(frames);
        view.show(&comp, comp.range, [1310.0, 216.0], |row| [0.0, row]);
    }

    #[test]
    fn fitting_leaves_the_same_margin_on_both_sides() {
        let mut view = View::default();
        fit(&mut view, 250);
        assert_eq!((view.x(0.0), view.x(250.0)), (24.0, 1286.0));
        assert_eq!((view.row, view.base), (48.0, 132.0));
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let mut view = View::default();
        let before = view.frame(300.0);
        view.zoom(1.7, 300.0);
        assert!((view.frame(300.0) - before).abs() < 1e-9);
    }

    #[test]
    fn looking_at_a_place_keeps_the_zoom_and_stops_at_a_margin_around_everything() {
        let (all, room) = (Span { start: Frame(0), end: Frame(1000) }, [400.0, 200.0]);
        let mut view = View { scale: 2.0, ..View::default() };
        view.look_at([500.0, 300.0], all, 600.0, room);
        assert_eq!((view.x(500.0), view.base - 300.0, view.scale), (200.0, 100.0, 2.0));
        view.look_at([0.0, 0.0], all, 600.0, room);
        assert_eq!((view.x(0.0), view.base), (24.0, 176.0));
        view.look_at([1000.0, 600.0], all, 600.0, room);
        assert_eq!((view.x(1000.0), view.base), (376.0, 624.0));
        // Where rounding says that it does not fit in the page it was fitted to.
        for start in (0..20_000).step_by(7) {
            let all = Span { start: Frame(start), end: Frame(start + 11_191) };
            let mut view = View { scale: (467.0 - 48.0) / 11_191.0, ..View::default() };
            view.look_at([start as f64, 0.0], all, 48.0, [467.0, 200.0]);
            assert!((view.x(start as f64) - 24.0).abs() < 0.1);
        }
        // With room for all of it, it stands as it does when it is fitted.
        let mut fitted = View::default();
        fit(&mut fitted, 250);
        let mut again = fitted;
        again.look_at([200.0, 0.0], Span { start: Frame(0), end: Frame(250) }, 48.0, [1310.0, 216.0]);
        assert_eq!((again.first, again.base), (fitted.first, fitted.base));
    }

    #[test]
    fn tracks_get_lower_for_a_long_film() {
        let height = |frames: i64| {
            let mut view = View::default();
            fit(&mut view, frames);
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
