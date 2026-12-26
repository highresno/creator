//! He closes the app, and something would be lost: he says what to do.

use app_commands::{FileRequest, WhyStay};
use app_labels::text as label;
use app_ui_kit::buttons::word_button;
use app_ui_kit::dialog::Dialog;
use app_ui_kit::paint::text_in;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, pos2, vec2};

const SIZE: [f32; 2] = [460.0, 128.0];
const BUTTON: f32 = 160.0;

#[derive(Default)]
pub struct ClosingWindow(Dialog);

impl ClosingWindow {
    /// Closed with the cross or Esc: the app stays open.
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        let Some(why) = desk.app.stays else { return };
        let goes_on = !desk.app.export.is_working();
        let (chosen, open) = self
            .0
            .show(ctx, "closing", label("closing.title"), SIZE.into(), |ui, body| inside(ui, body, (why, goes_on)));
        if let Some(anyway) = chosen {
            desk.app.file_requests.push(FileRequest::Close { anyway });
        }
        if chosen.is_some() || !open {
            desk.app.stays = None;
        }
    }
}

/// `Some(true)` = close whatever is lost, `Some(false)` = try once more.
fn inside(ui: &mut Ui, body: Rect, (why, goes_on): (WhyStay, bool)) -> Option<bool> {
    let room = body.shrink(tokens::SPACE_2);
    let (words, loses) = match why {
        WhyStay::NotSaved => ("closing.not_saved", "closing.anyway"),
        // Those of Render are gone on with when he opens the app again.
        WhyStay::MakingFilm if goes_on => ("closing.making_film", "closing.film_later"),
        WhyStay::MakingFilm => ("closing.making_film", "closing.stop_film"),
        WhyStay::MovingFiles => ("closing.moving_files", "closing.stop_moving"),
    };
    let line = room.with_max_y(room.top() + tokens::CONTROL);
    text_in(ui.painter(), line, Align2::LEFT_CENTER, label(words), Type::Menu, tokens::TEXT);
    let last = room.with_min_y(room.bottom() - tokens::TILE);
    let place = |n: f32| {
        let right = last.right() - n * (BUTTON + tokens::SPACE_2);
        Rect::from_min_size(pos2(right - BUTTON, last.top()), vec2(BUTTON, last.height()))
    };
    let press = |n, name: &str, strong| word_button(ui, ui.scope_id().with(name), place(n), label(name), strong);
    if why == WhyStay::NotSaved && press(0.0, "closing.try_again", true).clicked() {
        return Some(false);
    }
    let at = if why == WhyStay::NotSaved { 1.0 } else { 0.0 };
    press(at, loses, false).clicked().then_some(true)
}
