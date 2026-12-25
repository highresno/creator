//! Taking hold of something and moving it: a point on a curve, a stop on a gradient. It begins when the button goes down
//! and not only when the pointer moves; Esc or the right button takes it back. The places are where the thing itself is
//! drawn, also on a board he has moved and zoomed.

use crate::keys;
use egui::{Id, Pos2, Response};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    No,
    Pressed(Pos2),
    /// It is somewhere else than where he pressed, or has been.
    Moved(Pos2),
    LetGo,
    Cancelled,
}

#[derive(Debug, Clone, Copy)]
struct Hold {
    from: Pos2,
    moved: bool,
    /// Taken back; the button is only not up yet.
    over: bool,
}

/// Once in each picture. `response` must feel clicks and drags.
pub fn grip(response: &Response) -> Grip {
    let ctx = &response.ctx;
    let slot = Id::unique("grip").with(response.id);
    let (at, pressed, down) =
        ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_pressed(), i.pointer.primary_down()));
    // The pointer is on the screen, and what he takes hold of may be on a board.
    let to_here = ctx.layer_transform_from_global(response.layer_id).unwrap_or_default();
    let at = at.map(|at| to_here * at);
    let Some(mut hold) = ctx.data(|d| d.get_temp::<Hold>(slot)) else {
        let Some(from) = at.filter(|_| pressed && response.is_pointer_button_down_on()) else { return Grip::No };
        ctx.data_mut(|d| d.insert_temp(slot, Hold { from, moved: false, over: false }));
        return Grip::Pressed(from);
    };
    let cancelled = !hold.over && keys::cancelled(ctx);
    let was_over = hold.over;
    hold.over |= cancelled;
    let now = at.unwrap_or(hold.from);
    hold.moved |= now != hold.from;
    ctx.data_mut(|d| {
        if down {
            d.insert_temp(slot, hold);
        } else {
            d.remove::<Hold>(slot);
        }
    });
    match (was_over, cancelled, down) {
        (true, ..) => Grip::No,
        (_, true, _) => Grip::Cancelled,
        (.., false) => Grip::LetGo,
        _ if hold.moved => Grip::Moved(now),
        _ => Grip::No,
    }
}
