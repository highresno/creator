//! He closes the app or leaves a project, and something would be lost or hard to find: he says what to do.

use app_commands::{FileRequest, Unsaved, WhyStay};
use app_labels::text as label;
use app_ui_kit::buttons::word_button;
use app_ui_kit::dialog::{Dialog, veil};
use app_ui_kit::paint::text_in;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, pos2, vec2};

const SIZE: [f32; 2] = [460.0, 128.0];
const SIZE_OF_THREE: [f32; 2] = [520.0, 128.0];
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

/// Before another project takes the place of one that has no file.
#[derive(Default)]
pub struct SaveWindow(Dialog);

impl SaveWindow {
    /// Closed with the cross or Esc: he stays in the project.
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        // He closes the app, and is asked about that first.
        if !desk.app.asks_to_save || desk.app.stays.is_some() {
            return;
        }
        let answers = [
            ("unsaved.save", true, Unsaved::Save),
            ("unsaved.let_go", false, Unsaved::LetGo),
            ("unsaved.stay", false, Unsaved::Stay),
        ];
        veil(ctx, "unsaved");
        let (chosen, open) = self.0.show(ctx, "unsaved", label("unsaved.title"), SIZE_OF_THREE.into(), |ui, body| {
            question(ui, body, "unsaved.question", &answers)
        });
        if let Some(answer) = chosen.or((!open).then_some(Unsaved::Stay)) {
            desk.app.asks_to_save = false;
            desk.app.file_requests.push(FileRequest::Unsaved(answer));
        }
    }
}

/// `Some(true)` = close whatever is lost, `Some(false)` = try once more.
fn inside(ui: &mut Ui, body: Rect, (why, goes_on): (WhyStay, bool)) -> Option<bool> {
    let (words, loses) = match why {
        WhyStay::NotSaved => ("closing.not_saved", "closing.anyway"),
        // Those of Render are gone on with when he opens the app again.
        WhyStay::MakingFilm if goes_on => ("closing.making_film", "closing.film_later"),
        WhyStay::MakingFilm => ("closing.making_film", "closing.stop_film"),
        WhyStay::MovingFiles => ("closing.moving_files", "closing.stop_moving"),
    };
    let answers = [("closing.try_again", true, false), (loses, false, true)];
    question(ui, body, words, if why == WhyStay::NotSaved { &answers } else { &answers[1..] })
}

/// A line, and the answers from the right: the label, whether it is the one he most likely wants, and what it gives.
fn question<T: Copy>(ui: &mut Ui, body: Rect, words: &str, answers: &[(&str, bool, T)]) -> Option<T> {
    let room = body.shrink(tokens::SPACE_2);
    let line = room.with_max_y(room.top() + tokens::CONTROL);
    text_in(ui.painter(), line, Align2::LEFT_CENTER, label(words), Type::Menu, tokens::TEXT);
    let last = room.with_min_y(room.bottom() - tokens::TILE);
    let mut right = last.right();
    let mut chosen = None;
    for &(name, strong, gives) in answers {
        let place = Rect::from_min_size(pos2(right - BUTTON, last.top()), vec2(BUTTON, last.height()));
        if word_button(ui, ui.scope_id().with(name), place, label(name), strong).clicked() {
            chosen = Some(gives);
        }
        right = place.left() - tokens::SPACE_2;
    }
    chosen
}
