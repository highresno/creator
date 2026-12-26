//! The screen has no end for what he pulls: at one side of the window the pointer comes in again at the other, and what he
//! holds goes on as if it had not. Only for what follows how far the hand goes. Where he points at a place, as with a brush
//! or a clip, the pointer stays where it is.

use egui::{Context, Id, Pos2, Rect, Vec2, ViewportCommand, pos2};

/// Which ways it goes round: across, down.
pub type Ways = [bool; 2];
pub const SIDEWAYS: Ways = [true, false];
pub const BOTH: Ways = [true, true];
const NONE: Ways = [false, false];

/// So far in from the side it comes in at.
const INSIDE: f32 = 4.0;

/// There is one pointer, so there is one of these, whoever pulls.
#[derive(Clone, Copy)]
struct Round {
    /// The picture this was last asked for in.
    picture: u64,
    /// Where the pointer was then, or last was before it left the window.
    at: Option<Pos2>,
    /// What he pulled between the last two pictures.
    by: Vec2,
    /// How far he has gone beyond where the pointer is.
    beyond: Vec2,
    /// It is sent this far, and has not come there yet.
    jump: Option<Vec2>,
}

/// How far he has pulled since the last picture. Ask in every picture while he pulls.
pub fn pulled(ctx: &Context, ways: Ways) -> Vec2 {
    follow(ctx, ways).by
}

/// Where the pointer would be if the screen had no end. Ask in every picture while he pulls.
pub fn place(ctx: &Context) -> Option<Pos2> {
    let round = follow(ctx, BOTH);
    ctx.pointer_latest_pos().map(|at| at + round.beyond)
}

/// The same for a place on the screen, where something begins or where the pointer is not to go round.
pub fn beyond(ctx: &Context, at: Pos2) -> Pos2 {
    at + follow(ctx, NONE).beyond
}

fn follow(ctx: &Context, ways: Ways) -> Round {
    let (slot, picture) = (Id::unique("pointer_goes_round"), ctx.cumulative_frame_nr());
    let at = ctx.pointer_latest_pos();
    let before = ctx.data(|d| d.get_temp::<Round>(slot)).filter(|r| r.picture + 1 >= picture);
    let mut round = match before {
        Some(round) if round.picture == picture => round,
        Some(round) => round.next(picture, at),
        None => Round { picture, at, by: ctx.input(|i| i.pointer.delta()), beyond: Vec2::ZERO, jump: None },
    };
    // A pen is where he holds it. Outside the window the pointer is only his to come back with when he works here and no
    // button keeps it.
    let (has_pen, may_be_gone) = ctx.input(|i| (i.any_touches(), i.focused && !i.pointer.any_down()));
    let from = at.or(round.at.filter(|_| may_be_gone && round.jump.is_none()));
    if let Some(from) = from.filter(|_| !has_pen)
        && let Some(to) = other_side(ctx.viewport_rect(), from, ways, at.is_none())
    {
        round.jump = Some(to - from);
        ctx.send_viewport_cmd(ViewportCommand::CursorPosition(to));
    }
    ctx.data_mut(|d| d.insert_temp(slot, round));
    round
}

impl Round {
    fn next(mut self, picture: u64, at: Option<Pos2>) -> Self {
        self.picture = picture;
        self.by = at.zip(self.at).map_or(Vec2::ZERO, |(now, was)| now - was);
        // The jump is not his. He may have moved a little more before it came.
        if let Some(jump) = self.jump.filter(|jump| self.by.dot(*jump) > jump.length_sq() / 2.0) {
            self.by -= jump;
            self.beyond -= jump;
            self.jump = None;
        }
        self.at = at.or(self.at);
        self
    }
}

/// Where it comes in again, when it is at a side. `is_gone` = it has left the window, over the side it was nearest to.
fn other_side(window: Rect, at: Pos2, [across, down]: Ways, is_gone: bool) -> Option<Pos2> {
    let sides = [
        (across, window.right() - 1.0 - at.x, pos2(window.left() + INSIDE, at.y)),
        (across, at.x - window.left(), pos2(window.right() - INSIDE, at.y)),
        (down, window.bottom() - 1.0 - at.y, pos2(at.x, window.top() + INSIDE)),
        (down, at.y - window.top(), pos2(at.x, window.bottom() - INSIDE)),
    ];
    let nearest = sides.into_iter().filter(|(may, ..)| *may).min_by(|a, b| a.1.total_cmp(&b.1));
    nearest.filter(|(_, left, _)| is_gone || *left <= 0.0).map(|(_, _, to)| to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput, vec2};

    /// One picture of a window of 800 x 600. Gives where it sent the pointer.
    fn picture(ctx: &Context, events: Vec<Event>, look: impl Fn(&Context)) -> Option<Pos2> {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let input = RawInput { screen_rect: Some(window), events, ..RawInput::default() };
        let mut out = ctx.run_ui(input, |ui| look(ui.ctx()));
        out.textures_delta.clear();
        let sent = out.viewport_output.values().flat_map(|v| v.commands.iter());
        sent.filter_map(|c| if let ViewportCommand::CursorPosition(to) = c { Some(*to) } else { None }).next_back()
    }

    fn at(x: f32, y: f32) -> Vec<Event> {
        vec![Event::PointerMoved(pos2(x, y))]
    }

    #[test]
    fn it_comes_in_at_the_other_side_and_what_he_pulls_goes_on() {
        let ctx = Context::default();
        let is = |x: f32, y: f32| move |ctx: &Context| assert_eq!(place(ctx), Some(pos2(x, y)));
        assert_eq!(picture(&ctx, at(700.0, 300.0), is(700.0, 300.0)), None);
        assert_eq!(picture(&ctx, at(799.0, 300.0), is(799.0, 300.0)), Some(pos2(4.0, 300.0)));
        // It is on its way, and he moves meanwhile.
        assert_eq!(picture(&ctx, at(798.0, 302.0), is(798.0, 302.0)), None);
        assert_eq!(picture(&ctx, at(10.0, 302.0), is(805.0, 302.0)), None);
        // Down and up as well.
        assert_eq!(picture(&ctx, at(10.0, 0.0), is(805.0, 0.0)), Some(pos2(10.0, 596.0)));
        assert_eq!(picture(&ctx, at(10.0, 590.0), is(805.0, -6.0)), None);
    }

    #[test]
    fn what_pulls_sideways_does_not_go_round_up_and_down() {
        let ctx = Context::default();
        picture(&ctx, at(700.0, 300.0), |ctx| _ = pulled(ctx, SIDEWAYS));
        assert_eq!(picture(&ctx, at(700.0, 599.0), |ctx| _ = pulled(ctx, SIDEWAYS)), None);
        assert!(picture(&ctx, at(799.0, 300.0), |ctx| assert_eq!(pulled(ctx, SIDEWAYS).x, 99.0)).is_some());
        // Asked twice in a picture it says the same.
        let twice = |ctx: &Context| (0..2).for_each(|_| assert_eq!(pulled(ctx, SIDEWAYS).x, 6.0));
        picture(&ctx, at(10.0, 300.0), twice);
    }

    #[test]
    fn it_is_fetched_back_when_it_left_the_window_with_no_button_held() {
        let ctx = Context::default();
        picture(&ctx, at(760.0, 300.0), |ctx| _ = place(ctx));
        let gone = || vec![Event::PointerGone];
        assert_eq!(picture(&ctx, gone(), |ctx| assert_eq!(place(ctx), None)), Some(pos2(4.0, 300.0)));
        assert_eq!(picture(&ctx, vec![], |ctx| _ = place(ctx)), None, "sent only once");
        picture(&ctx, at(4.0, 300.0), |ctx| assert_eq!(place(ctx), Some(pos2(760.0, 300.0))));
    }

    #[test]
    fn what_begins_later_begins_where_the_pointer_is() {
        let ctx = Context::default();
        picture(&ctx, at(799.0, 300.0), |ctx| _ = place(ctx));
        picture(&ctx, at(4.0, 300.0), |ctx| _ = place(ctx));
        picture(&ctx, vec![], |_| {});
        picture(&ctx, at(50.0, 300.0), |ctx| assert_eq!(place(ctx), Some(pos2(50.0, 300.0))));
    }
}
