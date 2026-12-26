//! Which frames of a film a layer shows, for what is worked out for each of them before it is needed.

use crate::{Comp, CompId, Layer, LayerKind, MediaItem, Project, Span};
use app_time::Frame;
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct FilmUse<'a> {
    pub item: &'a Arc<MediaItem>,
    /// First and last, both with.
    pub frames: [i64; 2],
    /// The frame he looks at, when it is in the comp he works in.
    pub near: Option<i64>,
}

impl Project {
    /// What is used of a film from a file. `None` = the layer shows no such film, or nothing of it. `at` = where he is.
    pub fn film_use(&self, comp: &Comp, layer: &Layer, at: Option<(CompId, Frame)>) -> Option<FilmUse<'_>> {
        let LayerKind::Video { media } = layer.kind else { return None };
        let item = self.media_item(media).filter(|m| m.scene.is_none() && m.facts.fps.is_some())?;
        let shown = |seconds: f64| item.frame_at(seconds).map_or(0, |f| f.0);
        let at_here = at.filter(|(id, _)| *id == comp.id).map(|(_, frame)| frame);
        let span = used_of(layer.span, comp.range, at_here);
        let used = layer.source_between(span.start.0 as f64, (span.end.0 - 1) as f64, comp.fps);
        let frames @ [first, last] = used.map(shown);
        let near = at_here.map(|f| shown(layer.picture_time(f.0 as f64, comp.fps)).max(first).min(last));
        (first <= last).then_some(FilmUse { item, frames, near })
    }
}

/// The part of a clip that is in the film he makes. All of it when nothing of it is, or he looks at it outside.
pub fn used_of(clip: Span, range: Span, at: Option<Frame>) -> Span {
    let used = Span { start: clip.start.max(range.start), end: clip.end.min(range.end) };
    let is_outside = at.is_some_and(|at| clip.contains(at) && !range.contains(at));
    if used.start < used.end && !is_outside { used } else { clip }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_in_the_film_is_made_unless_he_looks_outside_it() {
        let span = |start, end| Span { start: Frame(start), end: Frame(end) };
        let used = |clip, at: Option<i64>| used_of(clip, span(0, 100), at.map(Frame));
        assert_eq!(used(span(-20, 9000), Some(50)), span(0, 100));
        assert_eq!(used(span(-20, 9000), None), span(0, 100));
        assert_eq!(used(span(-20, 9000), Some(500)), span(-20, 9000));
        assert_eq!(used(span(200, 300), Some(50)), span(200, 300));
        assert_eq!(used(span(20, 30), Some(500)), span(20, 30));
    }
}
