//! The easing panel: the curve between the keyframes he has picked, large enough to pull in, the same movement as dots,
//! its numbers, and the easings he keeps. What it works on is `App::eased`; nothing here changes a key itself.

mod fields;
mod graph;
mod kept;
pub mod small;
mod strip;
mod way;

use app_commands::eases::EasePart;
use app_project::{Ease, Swing, SwingKind};
use app_ui_kit::buttons::{Button, command_button, word_tab};
use app_ui_kit::icons::of_command;
use app_ui_kit::panel::small_button;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Context, Desk, Rect, Ui, keys, paint, pos2, scroll, vec2};
use graph::Graph;

#[derive(Default)]
pub struct Easing {
    /// It shows how fast it goes, and not how far it has come.
    speed: bool,
    graph: Graph,
}

/// The next click in the timeline takes the easing there. Esc or the right button and it does not.
pub fn stop_picking(ctx: &Context, desk: &mut Desk) {
    if desk.app.session.eased.picking && keys::cancelled(ctx) {
        desk.app.session.eased.picking = false;
    }
}

pub fn head(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let eased = &desk.app.session.eased;
    let (picking, joined) = (eased.picking, eased.joined);
    let mut all = vec![("ease.reverse", false), ("ease.copy", false), ("ease.paste", false), ("ease.pick", picking)];
    if desk.app.has_two_sides() {
        all.push(("ease.join", joined));
    }
    let mut left = rect.left();
    for (id, on) in all {
        command_button(ui, desk, Button::new(&of_command(id)).on(on), id, small_button(rect, left));
        left += tokens::CONTROL_SMALL + tokens::SPACE_1;
    }
}

impl Easing {
    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        scroll::down(ui, "easing", |ui| {
            let all = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
            let mut top = ui.cursor().top() + tokens::SPACE_1;
            let mut next = |tall: f32| {
                let row = Rect::from_min_size(pos2(all.left(), top), vec2(all.width(), tall));
                top = row.bottom() + tokens::SPACE_1;
                row
            };
            let words = self.words(ui, desk, next(tokens::CONTROL_SMALL));
            if words {
                self.rest_of_words(ui, desk, next(tokens::CONTROL_SMALL));
            }
            let [least, most] = tokens::EASE_GRAPH;
            let graph = next((rect.height() * tokens::EASE_GRAPH_PART).clamp(least, most).round());
            let picture = way::look(&desk.app);
            self.graph.show(ui, desk, graph, picture.as_ref(), self.speed);
            strip::show(ui, next(tokens::EASE_STRIP), picture.as_ref());
            let lines = if all.width() >= tokens::EASE_WIDE { 1.0 } else { 2.0 };
            let room = next(lines * tokens::CONTROL + (lines - 1.0) * tokens::SPACE_1);
            fields::show(ui, desk, room, picture.as_ref().map(|p| p.ease()));
            let room = next(0.0);
            let bottom = kept::show(ui, desk, room);
            ui.advance_cursor_after_rect(Rect::from_min_max(rect.left_top(), pos2(rect.right(), bottom)));
        });
    }

    /// Curve, Spring, Bounce, Hold to the left. `true` = the others have no room beside them.
    fn words(&mut self, ui: &Ui, desk: &mut Desk, row: Rect) -> bool {
        let shown = way::look(&desk.app).map(|p| p.ease().0);
        let kinds = [
            ("easing.curve", None),
            ("easing.spring", Some(Ease::Swing(Swing::new(SwingKind::Spring)))),
            ("easing.bounce", Some(Ease::Swing(Swing::new(SwingKind::Bounce)))),
            ("easing.hold", Some(Ease::Hold)),
        ];
        let mut left = row.left();
        for (label, new) in kinds {
            let on = match (shown, new) {
                (Some(Ease::Curve(_)), None) | (Some(Ease::Hold), Some(Ease::Hold)) => true,
                (Some(Ease::Swing(now)), Some(Ease::Swing(new))) => now.kind == new.kind,
                _ => false,
            };
            let place = tab_place(ui, row, &mut left, label);
            if word_tab(ui, ui.scope_id().with(label), place, app_labels::text(label), on).clicked() && !on {
                let new = new.unwrap_or(app_commands::SOFT_EASE);
                give(desk, &[new]);
            }
        }
        // Also when there is no pair, so that nothing jumps when he picks another value.
        let others = self.tabs_of_views().map(|(label, _)| label).into_iter().chain(NUMBERS.map(|(label, _)| label));
        let wide: f32 = others.map(|label| tab_width(ui, label)).sum::<f32>() + 2.0 * tokens::SPACE_4;
        let fits = left + wide <= row.right();
        if fits {
            self.rest_of_words(ui, desk, row.with_min_x(row.right() - wide + tokens::SPACE_4));
        }
        !fits
    }

    fn tabs_of_views(&self) -> [(&'static str, bool); 2] {
        [("easing.value", !self.speed), ("easing.speed", self.speed)]
    }

    /// Both numbers of a pair or one of them, and what the curve shows.
    fn rest_of_words(&mut self, ui: &Ui, desk: &mut Desk, row: Rect) {
        let mut left = row.left();
        for (i, (label, on)) in numbers_of(desk).into_iter().enumerate() {
            let place = tab_place(ui, row, &mut left, label);
            if word_tab(ui, ui.scope_id().with(label), place, app_labels::text(label), on).clicked() {
                desk.app.session.eased.only = u8::try_from(i).ok().and_then(|i| i.checked_sub(1));
            }
        }
        let views = self.tabs_of_views();
        let mut left = row.right() - views.iter().map(|(label, _)| tab_width(ui, label)).sum::<f32>();
        for (label, on) in views {
            let place = tab_place(ui, row, &mut left, label);
            if word_tab(ui, ui.scope_id().with(label), place, app_labels::text(label), on).clicked() {
                self.speed = label == "easing.speed";
            }
        }
    }
}

const NUMBERS: [(&str, Option<u8>); 3] = [("easing.both", None), ("easing.x", Some(0)), ("easing.y", Some(1))];

/// XY, X and Y, when the value is a pair.
fn numbers_of(desk: &Desk) -> Vec<(&'static str, bool)> {
    let count = desk.app.eases_now().map_or(0, |eases| eases.len());
    let only = desk.app.session.eased.only;
    if count == 2 { NUMBERS.map(|(label, which)| (label, only == which)).to_vec() } else { Vec::new() }
}

fn tab_width(ui: &Ui, label: &str) -> f32 {
    paint::width(ui.painter(), app_labels::text(label), Type::Menu) + 2.0 * tokens::SPACE_2
}

fn tab_place(ui: &Ui, row: Rect, left: &mut f32, label: &str) -> Rect {
    let place = Rect::from_min_size(pos2(*left, row.top()), vec2(tab_width(ui, label), row.height()));
    *left = place.right();
    place
}

/// To all that is picked, or the reason why not.
fn give(desk: &mut Desk, eases: &[Ease]) {
    if let Some(why) = desk.why_not("ease.copy") {
        return desk.refuse(&why);
    }
    let done = desk.app.give_ease(eases, false);
    desk.check(done);
}

/// The drag that changes the easing is over.
fn end(desk: &mut Desk, keeps: bool) {
    if desk.app.store.is_dragging() {
        let done = if keeps { desk.app.store.end_drag() } else { desk.app.store.cancel_drag() };
        desk.check(done);
    }
}

/// The whole way, or this side of a single key.
fn has(part: EasePart, leaving: bool) -> bool {
    part == EasePart::Whole || (part == EasePart::Leaving) == leaving
}
