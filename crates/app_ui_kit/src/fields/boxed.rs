//! The small number boxes under a curve or a gradient: the point he has picked, as numbers. Empty when none is.

use crate::Desk;
use crate::number_box::{Change, NumberBox};
use crate::paint::{frame, text, width};
use crate::tokens::{self, Type};
use app_project::schema::ParamSpec;
use egui::{Align2, Color32, Id, Rect, Ui, pos2, vec2};

pub(super) struct Boxed<'a> {
    pub label: &'a str,
    pub shown: Option<f64>,
    pub most: f64,
    pub decimals: u8,
}

pub(super) enum To {
    /// He is still dragging.
    Going(f64),
    Typed(f64),
}

impl Boxed<'_> {
    /// `right` = the middle of its right side. Gives where its name begins, and what he did.
    pub fn show(&self, ui: &mut Ui, desk: &mut Desk, id: Id, right: egui::Pos2) -> (f32, Option<To>) {
        let rect = Rect::from_min_size(
            pos2(right.x - tokens::BOX_WIDTH, right.y - tokens::CONTROL_SMALL / 2.0),
            vec2(tokens::BOX_WIDTH, tokens::CONTROL_SMALL),
        );
        let words = app_labels::text(self.label);
        let end = rect.left() - tokens::SPACE_1;
        text(ui.painter(), pos2(end, right.y), Align2::RIGHT_CENTER, words, Type::Small, tokens::TEXT_MUTED);
        let left = end - width(ui.painter(), words, Type::Small);
        let to = self.shown.and_then(|shown| self.number(ui, desk, id, rect, shown));
        if self.shown.is_none() {
            ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
        }
        frame(ui.painter(), rect, tokens::RADIUS, tokens::BORDER_CONTROL);
        (left, to)
    }

    fn number(&self, ui: &mut Ui, desk: &mut Desk, id: Id, rect: Rect, shown: f64) -> Option<To> {
        let step = self.most / 100.0;
        let spec = ParamSpec::number("part_of_a_value", 0.0).range(0.0, self.most);
        let spec = spec.feel(step, 10.0 * step, self.decimals).not_keyable();
        let ground = |hover: bool, plain: Color32| if hover { tokens::surface_overlay() } else { plain };
        let (_, change) = NumberBox { shown, spec: &spec, unit: "", slider: false, read: None, quiet: false }
            .show(ui, id, rect, ground);
        // The box counts from where it was when he took hold of it.
        let start = id.with("start");
        let dragging = desk.app.store.is_dragging();
        let done = match change {
            Change::Nothing | Change::Code(_) => return None,
            Change::Typed(to) => return Some(To::Typed(to.clamp(0.0, self.most))),
            Change::Dragged(by) => {
                let start = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(start, || shown));
                return Some(To::Going((start + by).clamp(0.0, self.most)));
            }
            Change::LetGo if dragging => desk.app.store.end_drag(),
            Change::Cancelled if dragging => desk.app.store.cancel_drag(),
            Change::LetGo | Change::Cancelled => Ok(()),
            Change::Nonsense => {
                desk.say("message.not_a_number");
                Ok(())
            }
        };
        desk.check(done);
        ui.ctx().data_mut(|d| d.remove::<f64>(start));
        None
    }
}
