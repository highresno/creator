//! Rows in a menu with something to set: a number and a colour. The menu stays while he does it.

use crate::menu::Menu;
use crate::number_box::{Change, NumberBox};
use crate::picker::{self, Answer, Asked};
use crate::swatch::swatch;
use crate::{Desk, keys, numbers, tokens};
use app_project::schema::ParamSpec;
use egui::{Color32, Context, Id, Rect, pos2, vec2};

/// A number he drags, types or sets back to `usual`. Gives what it is now.
pub fn number(m: &mut Menu<'_>, desk: &mut Desk, id: Id, words: &str, spec: &ParamSpec, now: (f64, f64)) -> f64 {
    let (shown, usual) = now;
    let (ui, _, place) = m.with_field(words, tokens::MENU_FIELD);
    let ground = |hover: bool, plain: Color32| if hover { tokens::surface_overlay() } else { plain };
    let field = place.shrink2(vec2(0.0, (place.height() - tokens::CONTROL_SMALL) / 2.0));
    let slider = spec.min.is_some() && spec.max.is_some();
    let number = NumberBox { shown, spec, unit: numbers::unit(spec.unit), slider, read: None, quiet: false };
    let (response, change) = number.show(ui, id, field, ground);
    let before = ui.ctx().data_mut(|d| *d.get_temp_mut_or(id.with("before"), shown));
    let to = match change {
        Change::Dragged(by) => before + by,
        Change::Cancelled => before,
        Change::Typed(to) => to,
        Change::Nonsense => {
            desk.say("message.not_a_number");
            shown
        }
        Change::Nothing if response.is_some_and(|r| keys::default_wanted(&r)) => usual,
        Change::Nothing | Change::LetGo | Change::Code(_) => shown,
    };
    let to = to.max(spec.min.unwrap_or(f64::MIN)).min(spec.max.unwrap_or(f64::MAX));
    if !matches!(change, Change::Dragged(_)) {
        ui.ctx().data_mut(|d| d.insert_temp(id.with("before"), to));
    }
    to
}

/// A colour. A click opens the picker beside the menu; ask [`color_change`] for what he picks. `true` = he wants the
/// usual one back.
pub fn color(m: &mut Menu<'_>, id: Id, title: &str, now: [f64; 4]) -> bool {
    let [w, h] = tokens::SWATCH;
    let (ui, row, place) = m.with_field(title, w);
    let tile = Rect::from_min_size(pos2(place.left(), place.center().y - h / 2.0), vec2(w, h));
    let response = swatch(ui, id, tile, now, picker::is_open_for(ui.ctx(), id));
    if response.clicked() {
        // Beside the whole menu, so that both are seen.
        let anchor = Rect::from_min_max(pos2(row.left(), tile.top()), pos2(row.right(), tile.bottom()));
        ui.ctx().data_mut(|d| d.insert_temp(id.with("before"), now));
        picker::open(ui.ctx(), &Asked { id, title, anchor, color: now, alpha: false, bright: false });
    }
    keys::default_wanted(&response)
}

/// What the picker of this row has given since last, also after the menu is gone.
pub fn color_change(ctx: &Context, id: Id) -> Option<[f64; 4]> {
    let mut newest = None;
    while let Some(answer) = picker::answer(ctx, id) {
        match answer {
            Answer::Going(color) => newest = Some(color),
            Answer::Kept => {}
            Answer::Dropped => newest = ctx.data(|d| d.get_temp(id.with("before"))),
        }
    }
    newest
}
