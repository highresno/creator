//! What is seen of the clips on a track that shows them all in one row: who is in front where, and who lies under.

use app_project::{Comp, Layer, Span};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};

/// A clip, and whether it is on. One that is off hides nothing.
pub type Lying = (Span, bool);

/// A piece of time in which the same clips are there. They are counted from the one at the back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub span: Span,
    pub top: usize,
    /// The nearest under it first.
    pub under: Vec<usize>,
}

/// All pieces from left to right. `clips` = from the back to the front.
pub fn pieces(clips: &[Lying]) -> Vec<Piece> {
    let mut turns: BTreeMap<Frame, Vec<usize>> = BTreeMap::new();
    for (i, (span, _)) in clips.iter().enumerate() {
        turns.entry(span.start).or_default().push(i);
        turns.entry(span.end).or_default().push(i);
    }
    let is_on = |i: &usize| clips.get(*i).is_some_and(|(_, on)| *on);
    let (mut here, mut out): (BTreeSet<usize>, Vec<Piece>) = Default::default();
    let mut frames = turns.iter().peekable();
    while let Some((start, turn)) = frames.next() {
        for i in turn {
            if !here.remove(i) {
                here.insert(*i);
            }
        }
        let Some((end, _)) = frames.peek() else { break };
        let Some(top) = here.iter().rev().find(|i| is_on(i)).or(here.last()).copied() else { continue };
        let under = here.iter().rev().filter(|i| is_on(i) && **i != top).copied().collect();
        out.push(Piece { span: Span { start: *start, end: **end }, top, under });
    }
    out
}

/// Pieces that touch and show the same clip are one: where it is seen without a break.
pub fn runs(pieces: &[Piece]) -> Vec<(Span, &[Piece])> {
    let is_one = |a: &Piece, b: &Piece| a.top == b.top && a.span.end == b.span.start;
    let run = |run: &'_ [Piece]| Some(Span { start: run.first()?.span.start, end: run.last()?.span.end });
    pieces.chunk_by(is_one).filter_map(|all| Some((run(all)?, all))).collect()
}

/// Nothing of it is seen on a closed track.
pub fn is_hidden(comp: &Comp, layer: &Layer) -> bool {
    let stack = comp.stack(layer.track);
    let clips: Vec<Lying> = stack.iter().map(|l| (l.span, !comp.is_muted(l))).collect();
    let pieces = pieces(&clips);
    !pieces.iter().any(|p| stack.get(p.top).is_some_and(|l| l.id == layer.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(clips: &[(i64, i64, bool)]) -> Vec<(i64, i64, usize, Vec<usize>)> {
        let clips: Vec<_> = clips.iter().map(|(a, b, on)| (Span { start: Frame(*a), end: Frame(*b) }, *on)).collect();
        pieces(&clips).into_iter().map(|p| (p.span.start.0, p.span.end.0, p.top, p.under)).collect()
    }

    #[test]
    fn the_one_in_front_is_seen_and_the_others_lie_under_it() {
        let three = [(0, 100, true), (20, 60, true), (50, 80, true)];
        let all = [
            (0, 20, 0, vec![]),
            (20, 50, 1, vec![0]),
            (50, 60, 2, vec![1, 0]),
            (60, 80, 2, vec![0]),
            (80, 100, 0, vec![]),
        ];
        assert_eq!(read(&three), all);
        assert_eq!(read(&[(0, 10, true), (10, 20, true), (30, 40, true)]).len(), 3);
    }

    #[test]
    fn one_that_is_off_hides_nothing_but_is_seen_where_it_is_alone() {
        let found = read(&[(0, 50, true), (30, 80, false)]);
        assert_eq!(found, [(0, 30, 0, vec![]), (30, 50, 0, vec![]), (50, 80, 1, vec![])]);
    }

    #[test]
    fn a_run_goes_on_as_long_as_the_same_clip_is_in_front() {
        let clips = [(0, 100), (20, 60), (30, 40)].map(|(a, b)| (Span { start: Frame(a), end: Frame(b) }, true));
        let pieces = pieces(&clips);
        let found: Vec<_> = runs(&pieces).iter().map(|(s, all)| (s.start.0, s.end.0, all.len())).collect();
        assert_eq!(found, [(0, 20, 1), (20, 30, 1), (30, 40, 1), (40, 60, 1), (60, 100, 1)]);
        let pieces = super::pieces(&clips[..2]);
        assert_eq!(runs(&pieces).len(), 3);
    }
}
