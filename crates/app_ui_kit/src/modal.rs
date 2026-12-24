//! Something in the timeline follows the pointer with no button held, as after G or S: a click or Enter keeps it, Esc or
//! the right button puts it back, X and Y hold it to one direction, and digits say exactly how far.

use crate::keys::{self, Moving};
use app_project::Axis;
use egui::{Context, PointerButton};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Going,
    Keep,
    Drop,
}

/// What he has said with the keys so far.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Modal {
    pub axis: Option<Axis>,
    pub typed: String,
}

impl Modal {
    /// Once for each picture while it goes on.
    pub fn listen(&mut self, ctx: &Context) -> Step {
        keys::hold(ctx);
        if keys::cancelled(ctx) {
            return Step::Drop;
        }
        let click = ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary));
        let keep = keys::moving(ctx).into_iter().any(|key| self.press(key));
        if click || keep { Step::Keep } else { Step::Going }
    }

    /// `true` = it stays where it is.
    fn press(&mut self, key: Moving) -> bool {
        match key {
            Moving::Keep => return true,
            // There is no way out of a panel.
            Moving::Along(way) => {
                if let Some(axis) = way.axis() {
                    self.axis = Some(axis).filter(|a| self.axis != Some(*a));
                }
            }
            Moving::Figure(figure) => self.typed.push(figure),
            Moving::Erase => _ = self.typed.pop(),
            Moving::Instead(_) => {}
        }
        false
    }

    /// What he typed, once it is a number.
    pub fn number(&self) -> Option<f64> {
        self.typed.parse().ok().filter(|n: &f64| n.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::Way;

    #[test]
    fn he_can_type_a_number_and_change_his_mind() {
        let mut modal = Modal::default();
        "-1.5".chars().for_each(|c| _ = modal.press(Moving::Figure(c)));
        assert_eq!(modal.number(), Some(-1.5));
        (0..3).for_each(|_| _ = modal.press(Moving::Erase));
        assert_eq!(modal.number(), None);
        assert!(!modal.press(Moving::Along(Way::Y)));
        assert_eq!(modal.axis, Some(Axis::Y));
        modal.press(Moving::Along(Way::Y));
        assert_eq!(modal.axis, None);
        assert!(modal.press(Moving::Keep));
    }
}
