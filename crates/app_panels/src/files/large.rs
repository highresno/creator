//! One file as large as the window.

use super::{FilesWindow, face};
use crate::media::grid::{scrub, time_along};
use crate::media::thumbs::has_time;
use app_commands::browse::Face;
use app_commands::media::{bytes, short_time};
use app_time::Fps;
use app_ui_kit::buttons::Button;
use app_ui_kit::panel::small_button;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Ui, paint, vec2};

impl FilesWindow {
    /// `false` = there is none to show.
    pub(super) fn large(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) -> bool {
        let now = desk.app.browse.at();
        let Some(item) = now.and_then(|n| desk.app.browse.reader.items.get(n)).cloned() else { return false };
        let (line, rest) = room.split_top_bottom_at_y(room.top() + tokens::TILE);
        let known = desk.app.browse.faces.of(&item);
        let entry = if let Face::Known(entry) = &known { Some(entry.clone()) } else { None };
        let shape = entry.as_ref().map(|e| e.size).filter(|size| !size.contains(&0));
        let shape = shape.map_or(16.0 / 9.0, |[w, h]| w as f32 / h as f32);
        let most = rest.shrink(tokens::SPACE_3);
        let size = vec2(most.width().min(most.height() * shape), most.height().min(most.width() / shape));
        let picture = Rect::from_center_size(most.center(), size).round();
        let along = entry.as_ref().and_then(|e| scrub(ui, has_time(e), picture));
        face::draw(ui.painter(), desk, &item, &known, picture, along, true);
        let mut facts = vec![bytes(item.bytes)];
        if let Some(entry) = &entry {
            facts.push(entry.size_text());
            facts.push(along.map_or_else(
                || short_time(entry.seconds),
                |t| time_along(entry.seconds, entry.fps.unwrap_or(Fps::FPS_25), t),
            ));
        }
        facts.retain(|fact| !fact.is_empty());
        let mut right = line.right() - tokens::SPACE_1;
        let mut button = |ui: &Ui, icon: &str| {
            let place = small_button(line, right - tokens::CONTROL_SMALL);
            right = place.left() - 2.0;
            Button::new(icon).show(ui, ui.scope_id().with(("large", icon)), place).clicked()
        };
        if button(ui, "close") {
            self.is_large = false;
        }
        for (icon, x) in [("chevron_right", 1), ("chevron_left", -1)] {
            if button(ui, icon)
                && let Some(next) = self.next(&desk.app.browse, x, 0)
            {
                desk.app.browse.walk_to(next);
            }
        }
        let words = line.with_min_x(line.left() + tokens::SPACE_3).with_max_x(right - tokens::SPACE_2);
        let facts = facts.join(" \u{b7} ");
        let end = words.right_center();
        let facts = paint::text(ui.painter(), end, Align2::RIGHT_CENTER, facts, Type::Number, tokens::TEXT_MUTED);
        let name = words.with_max_x(facts.left() - tokens::SPACE_3);
        paint::text_in(ui.painter(), name, Align2::LEFT_CENTER, &item.name, Type::Menu, tokens::TEXT);
        true
    }
}
