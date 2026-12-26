//! Between the frames of a film and those of the comp it is shown in. For everything that is worked out for each frame of a
//! film: cutouts and traces.

use crate::App;
use app_project::content::HintWay;
use app_project::{Comp, Layer, LayerKind, MediaItem};
use app_time::Frame;

/// A clip that nearly stands still shows one frame of its film for very long.
const MOST_LOOKED: usize = 1000;

impl App {
    /// The first frame of the comp that shows this frame of a film. `None` = the clip never does.
    pub(crate) fn film_shown_at(&self, comp: &Comp, film: &Layer, frame: i64) -> Option<f64> {
        let media = self.film_media(film)?;
        let fps = media.facts.fps?.per_second();
        let [a, b] = [frame, frame + 1].map(|f| film.frame_showing(f as f64 / fps, comp.fps));
        // Around that moment the same is asked as when he paints, so he comes to the frame he painted on.
        let shows = |at: &i64| media.frame_at(film.picture_time(*at as f64, comp.fps)).is_some_and(|f| f.0 == frame);
        let near = (a.min(b).floor() as i64 - 1).max(film.span.start.0)..film.span.end.0;
        let own = near.take_while(|at| (*at as f64) <= a.max(b) + 1.0).take(MOST_LOOKED).find(shows);
        // One that the comp skips stands where it would have been.
        let at = own.map_or_else(|| a.ceil(), |at| at as f64);
        film.span.contains(Frame(at as i64)).then_some(at)
    }

    /// He means the way of the comp. Where the film goes backwards that is the other way in the film.
    pub(crate) fn in_film(&self, film: &Layer, way: HintWay) -> HintWay {
        let Some(comp) = self.comp() else { return way };
        let now = self.session.frame.0 as f64;
        let [a, b] = [now, now + 1.0].map(|at| film.picture_time(at, comp.fps));
        // On its last frame it is how it came there.
        let is_last = self.session.frame + Frame(1) >= film.span.end;
        let is_back = if is_last { a < film.picture_time(now - 1.0, comp.fps) } else { b < a };
        match way {
            HintWay::Forward if is_back => HintWay::Back,
            HintWay::Back if is_back => HintWay::Forward,
            way => way,
        }
    }

    /// Frames of the film, from the first to the last of them, on the comp. `None` = as far as the clip goes.
    pub(crate) fn film_stretch(&self, comp: &Comp, film: &Layer, [first, last]: [Option<i64>; 2]) -> Option<[f64; 2]> {
        let fps = self.film_media(film)?.facts.fps?.per_second();
        let ends = [film.span.start, film.span.end].map(|f| f.0 as f64);
        let shown = |frame: i64| film.frame_showing(frame as f64 / fps, comp.fps);
        // Of a clip that goes backwards the film begins at its end.
        let [begins, finishes] = ends.map(|at| film.picture_time(at, comp.fps));
        let of_film = if finishes < begins { [ends[1], ends[0]] } else { ends };
        let (from, to) = (first.map_or(of_film[0], shown), last.map_or(of_film[1], |last| shown(last + 1)));
        // The clip may go backwards.
        let [from, to] = [from.min(to), from.max(to)].map(|f| f.clamp(ends[0], ends[1]));
        (from < to).then_some([from, to])
    }

    pub(crate) fn film_media(&self, layer: &Layer) -> Option<&MediaItem> {
        if let LayerKind::Video { media } = layer.kind {
            self.store.project().media_item(media).map(|m| &**m)
        } else {
            None
        }
    }
}
