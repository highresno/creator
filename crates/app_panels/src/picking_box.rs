//! The box he draws from empty ground around those he wants, in any list or grid.

use app_ui_kit::{PointerButton, Rect, Response, Ui, Vec2, keys, paint, tokens};
use std::collections::BTreeSet;

pub struct Boxed<T> {
    /// Counted from the corner of all of them.
    from: Vec2,
    /// What was picked before.
    was: BTreeSet<T>,
    adds: bool,
}

impl<T: Ord + Clone> Boxed<T> {
    /// He takes hold of the empty ground. `scrolled` = how far all of them have moved.
    pub fn begin(ui: &Ui, ground: &Response, scrolled: Vec2, picked: &BTreeSet<T>) -> Option<Self> {
        let from = ui.input(|i| i.pointer.press_origin()).filter(|_| ground.drag_started_by(PointerButton::Primary))?;
        let adds = keys::adds_to_pick(ui.ctx());
        Some(Self { from: from - ground.rect.min + scrolled, was: picked.clone(), adds })
    }

    /// Draws it. All it touches are picked. `inside` = those in a part of the list, counted from the corner of all of
    /// them. Gives itself back until he lets go.
    pub fn draw(
        self,
        ui: &Ui,
        rect: Rect,
        scrolled: Vec2,
        picked: &mut BTreeSet<T>,
        inside: impl FnOnce(Rect) -> Vec<T>,
    ) -> Option<Self> {
        if keys::cancelled(ui.ctx()) {
            *picked = self.was;
            return None;
        }
        let pointer = ui.ctx().pointer_latest_pos()?;
        // From the corner of all of them, so it stays around them when he scrolls.
        let to = pointer.clamp(rect.min, rect.max) - rect.min + scrolled;
        let drawn = Rect::from_two_pos(self.from.to_pos2(), to.to_pos2());
        *picked = if self.adds { self.was.clone() } else { BTreeSet::new() };
        picked.extend(inside(drawn));
        paint::dashed(ui.painter(), drawn.translate(rect.min.to_vec2() - scrolled), tokens::TEXT_MUTED);
        ui.input(|i| i.pointer.primary_down()).then_some(self)
    }
}
