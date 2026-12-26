use super::Edit;
use crate::{Comp, EditError, End, Fade, LayerId, Thing};
use app_time::Frame;

/// Fades at the ends of clips, and clips that go over into the next.
impl Edit<'_> {
    /// The fade at this end becomes so long, as far as the other one leaves room.
    pub fn set_fade(&mut self, id: LayerId, end: End, long: Frame) -> Result<(), EditError> {
        let other = if end == End::Start { End::Finish } else { End::Start };
        let layer = self.layer(id)?;
        let fades = layer.fades_now();
        let most = layer.span.end - layer.span.start - fades.at(other).long;
        layer.fades = fades;
        let fade = layer.fades.at_mut(end);
        fade.long = long.clamp(Frame(0), most.max(Frame(0)));
        if fade.long == Frame(0) {
            *fade = Fade::default();
        }
        Ok(())
    }

    pub fn bend_fade(&mut self, id: LayerId, end: End, bend: f64) -> Result<(), EditError> {
        let fade = self.layer(id)?.fades.at_mut(end);
        if fade.long > Frame(0) {
            fade.bend = bend.clamp(-1.0, 1.0);
        }
        Ok(())
    }

    /// `from` goes over into `to` for so many frames, about the same on both sides of the cut. Both are let out over the
    /// cut for it, as far as they have more to show; where one has none, the other does more. 0 = a plain cut again.
    pub fn set_cross(&mut self, from: LayerId, to: LayerId, long: Frame) -> Result<(), EditError> {
        let home = self.home_comp(Thing::Layer(from))?;
        let gone = EditError::Missing("the layer");
        let comp = self.project.comp(home).ok_or(gone.clone())?;
        let (Some(a), Some(b)) = (comp.layer(from), comp.layer(to)) else { return Err(gone) };
        if a.track != b.track || a.span.start >= b.span.start || a.span.end < b.span.start || a.span.end > b.span.end {
            return Ok(());
        }
        let cut = b.span.start.0 + (a.span.end - b.span.start).0 / 2;
        let begins = comp.cross_into(a).map_or(a.span.start + a.fades_now().start.long, |c| c.span.end);
        let ends = comp.cross_out_of(b).map_or(b.span.end - b.fades_now().finish.long, |c| c.span.start);
        let after = self.project.longest(a, comp.fps).map_or(ends, |s| s.end.min(ends)).0 - cut;
        let before = cut - self.project.longest(b, comp.fps).map_or(begins, |s| s.start.max(begins)).0;
        let (after, before, long) = (after.max(0), before.max(0), long.0.max(0));
        let left = (long - (long + 1) / 2).max(long - after).min(before);
        let right = (long - left).min(after);
        let bend = b.fades.start.bend;
        let stack = comp.stack(b.track);
        let mut order: Vec<_> = stack.iter().map(|l| l.id).collect();
        self.trim_end(from, Frame(cut + right))?;
        self.trim_start(to, Frame(cut - left))?;
        let long = Frame(left + right);
        self.layer(from)?.fades.finish = Fade::default();
        self.layer(to)?.fades.start = if long > Frame(0) { Fade { long, bend } } else { Fade::default() };
        // The one that comes lies in front.
        let place = |id| order.iter().position(|l| *l == id);
        if let (Some(a), Some(b)) = (place(from), place(to))
            && b < a
        {
            order.remove(b);
            order.insert(a, to);
            self.order_layers(&order)?;
        }
        Ok(())
    }

    /// After clips were moved or trimmed: those that went over into each other still do, for as long as they now lie over
    /// each other. Clips that came apart have a plain cut again.
    pub(super) fn keep_crosses(&mut self, before: &Comp) -> Result<(), EditError> {
        for cross in before.crosses() {
            let was = [cross.from, cross.to].map(|l| before.layer(l));
            let now = [cross.from, cross.to].map(|l| self.project.layer(l));
            let ([Some(a_was), Some(b_was)], [Some(a), Some(b)]) = (was, now) else { continue };
            if a.track != b.track || (a.span, b.span) == (a_was.span, b_was.span) {
                continue;
            }
            // It has another fade already, or a piece of the first one goes over into it now.
            let home = self.project.comp(before.id).and_then(|c| c.cross_into(b));
            if b.fades.start != b_was.fades.start || home.is_some_and(|c| c.from != cross.from) {
                continue;
            }
            let over = a.span.end - b.span.start;
            let lies_over = a.span.start < b.span.start && over > Frame(0) && a.span.end <= b.span.end;
            let length = |s: crate::Span| s.end - s.start;
            let is_cut = length(a.span) != length(a_was.span) || length(b.span) != length(b_was.span);
            let was_long = length(cross.span);
            let to = cross.to;
            let fade = &mut self.layer(to)?.fades.start;
            match lies_over {
                true => fade.long = if is_cut { over } else { over.min(was_long) },
                false => *fade = Fade::default(),
            }
        }
        Ok(())
    }
}
