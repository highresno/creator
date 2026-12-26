//! The lower edges of the rows with values, by which he makes them higher.

use super::rows::{self, Holds};
use super::sight::{Hit, Sight};
use super::view::View;
use super::{Timeline, under_each};
use app_commands::value_rows::{ValueRow, has_speaker};
use app_project::{Comp, LayerId};
use app_ui_kit::panel::{divider, pulled_down};
use app_ui_kit::{Desk, PointerButton, Rect, Ui, keys, menu, tokens};
use std::collections::BTreeMap;

/// How high he had made the rows of values, and where they stood.
pub struct Heights {
    sound: BTreeMap<LayerId, f32>,
    time: BTreeMap<LayerId, f32>,
    values: Option<f32>,
    base: f32,
}

impl Heights {
    fn of(desk: &Desk, view: &View) -> Self {
        let now = &desk.app.session.timeline;
        Self { sound: now.heights.clone(), time: now.time_heights.clone(), values: now.values_height, base: view.base }
    }

    fn give_back(self, desk: &mut Desk, view: &mut View) {
        let now = &mut desk.app.session.timeline;
        (now.heights, now.time_heights, now.values_height) = (self.sound, self.time, self.values);
        view.base = self.base;
    }
}

impl Timeline {
    /// The lower edge of each row with a value or with a time, which makes it higher. The row he drags stays where it is,
    /// with those over and under it moving away, so that its edge follows the pointer.
    pub(super) fn heights(&mut self, ui: &Ui, desk: &mut Desk, sight: &Sight) {
        // Asked last: it takes the right button, which would else open a menu.
        if let Some(before) = self.heights.take_if(|_| keys::cancelled(ui.ctx())) {
            before.give_back(desk, &mut self.view);
            self.stand_still(desk, &sight.comp);
        }
        let mut held = false;
        // Where he pressed, as long as he holds the button: it is only a drag a little later.
        let pointer = ui.ctx().input(|i| i.pointer.press_origin().or(i.pointer.latest_pos()));
        // A keyframe near the edge of a low row is still his to take.
        let on_key =
            pointer.is_some_and(|at| sight.room.contains(at) && matches!(sight.hit(&desk.app, at), Hit::Key { .. }));
        for row in &sight.rows.all {
            let Holds::Values { layer, row: value, height, .. } = &row.holds else { continue };
            let [least, most] = match value {
                ValueRow::Time => [tokens::TIME_ROW_LEAST, tokens::TIME_ROW_MOST],
                ValueRow::Value { at, .. } => {
                    let project = desk.app.store.project();
                    let has_own = sight.comp.layer(*layer).is_some_and(|l| has_speaker(project, l, at));
                    [tokens::SUB_ROW, if has_own { tokens::SOUND_ROW_MOST } else { tokens::VALUES_ROW_MOST }]
                }
                ValueRow::Group { .. } => continue,
            };
            let (across, bottom) = (ui.clip_rect().x_range(), sight.strip(row).bottom());
            // In a low row the fields and the keyframes need the room.
            let is_low = *height < tokens::LEVEL_LEAST;
            let half = if is_low { tokens::HAIRLINE } else { tokens::SPACE_1 } / 2.0;
            let id = ui.scope_id().with(("height", layer, format!("{value:?}")));
            let is_held = ui.ctx().is_being_dragged(id);
            if is_low && on_key && !is_held {
                continue;
            }
            let line = Rect::from_x_y_ranges(across, bottom - half..=bottom + half);
            let response = divider(ui, id, line, is_held);
            if response.hovered() && !menu::any_open(ui.ctx()) {
                desk.app.session.pointed.edge = Some((*layer, value.clone()));
            }
            if response.drag_started_by(PointerButton::Primary) {
                self.heights = Some(Heights::of(desk, &self.view));
            }
            let new = pulled_down(&response, *height);
            if response.dragged() {
                held = true;
                if self.heights.is_some() {
                    desk.app.set_row_height(*layer, value, Some(new.round().clamp(least, most)));
                    self.view.base += row.top - self.top_of(desk, &sight.comp, &row.holds).unwrap_or(row.top);
                    self.stand_still(desk, &sight.comp);
                }
            }
        }
        if !held {
            self.heights = None;
        }
    }

    /// Where this row is now, from the top of the room.
    fn top_of(&self, desk: &Desk, comp: &Comp, wanted: &Holds) -> Option<f32> {
        let list = rows::list(&desk.app, comp);
        let is_it = |h: &Holds| match (h, wanted) {
            (Holds::Values { layer, row, .. }, Holds::Values { layer: of, row: value, .. }) => {
                (layer, row) == (of, value)
            }
            _ => h == wanted,
        };
        let n = list.iter().position(is_it)?;
        Some(self.view.base - list.iter().take(n + 1).map(|h| h.height(self.view.row)).sum::<f32>())
    }

    /// The rows have the heights they have now, and nothing more is moved because of it.
    fn stand_still(&mut self, desk: &Desk, comp: &Comp) {
        self.open = under_each(&rows::list(&desk.app, comp), comp);
    }
}
