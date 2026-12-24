//! A number to drag sideways or click and type in, wherever it comes from. Shift is finer, Ctrl goes in steps, Esc or
//! the right button takes it back.

use crate::paint::{text, width};
use crate::text_input::{self, Typing};
use crate::tokens::{self, Type};
use crate::{keys, numbers};
use app_project::schema::ParamSpec;
use egui::{Align, Align2, Color32, CursorIcon, Id, Rect, Response, Sense, Ui, pos2, vec2};

/// What he does with it now.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Nothing,
    /// It is dragged: how far from where it was when the drag began.
    Dragged(f64),
    LetGo,
    Cancelled,
    Typed(f64),
    /// Not a number.
    Nonsense,
    /// He began with `=`: he wants to write code for it.
    Code(String),
}

/// How to read what he types, when it is more than a number.
pub type Read<'a> = dyn Fn(&str) -> Option<f64> + 'a;

pub struct NumberBox<'a> {
    pub shown: f64,
    /// Its range, how it is dragged and how it is written.
    pub spec: &'a ParamSpec,
    pub unit: &'a str,
    /// Shows where it is between its ends.
    pub slider: bool,
    /// Reads what he typed, when it is more than a number: a time. `None` = as a number.
    pub read: Option<&'a Read<'a>>,
    /// The colour of the number until the pointer is on it. `None` = as other words.
    pub ink: Option<Color32>,
}

impl NumberBox<'_> {
    /// `fill` is asked for the colour under the number, with whether the pointer is on it.
    pub fn show(
        self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        fill: impl Fn(bool, Color32) -> Color32,
    ) -> (Option<Response>, Change) {
        if let Some(change) = self.type_over(ui, id, rect) {
            return (None, change);
        }
        let response =
            ui.interact(rect, id, Sense::click_and_drag()).on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
        if response.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(id, numbers::shown(self.shown, self.spec.decimals)));
        }
        let change = self.scrub(ui, &response);
        let slider = self.slider;
        let plain = if slider { Color32::TRANSPARENT } else { tokens::surface_raised() };
        ui.painter().rect_filled(rect, tokens::RADIUS, fill(response.hovered(), plain));
        if slider {
            let ends = self.spec.min.zip(self.spec.max);
            ruler(ui, rect, ends.map_or(0.0, |(min, max)| (self.shown - min) / (max - min)));
        }
        let color = match change {
            Change::Dragged(_) => tokens::ACCENT,
            _ => self.ink.filter(|_| !response.hovered()).unwrap_or(tokens::TEXT),
        };
        let middle = if slider { rect.top() + 12.0 } else { rect.center().y };
        let mut right = pos2(rect.right() - 5.0, middle);
        if !self.unit.is_empty() {
            text(ui.painter(), right, Align2::RIGHT_CENTER, self.unit, Type::Number, tokens::TEXT_MUTED);
            right.x -= width(ui.painter(), self.unit, Type::Number) + 3.0;
        }
        text(
            ui.painter(),
            right,
            Align2::RIGHT_CENTER,
            numbers::shown(self.shown, self.spec.decimals),
            Type::Number,
            color,
        );
        (Some(response), change)
    }

    /// While he types.
    fn type_over(&self, ui: &mut Ui, id: Id, rect: Rect) -> Option<Change> {
        let mut typed = ui.ctx().data(|d| d.get_temp::<String>(id))?;
        let typing = text_input::over(ui, id.with("typing"), rect, &mut typed, Type::Number, Align::RIGHT);
        if typing == Typing::Going {
            if let Some(code) = typed.strip_prefix('=').filter(|_| self.spec.keyable) {
                text_input::leave(ui, id.with("typing"));
                ui.ctx().data_mut(|d| d.remove::<String>(id));
                return Some(Change::Code(code.to_owned()));
            }
            ui.ctx().data_mut(|d| d.insert_temp(id, typed));
            return Some(Change::Nothing);
        }
        ui.ctx().data_mut(|d| d.remove::<String>(id));
        if typing == Typing::Dropped {
            return Some(Change::Nothing);
        }
        let written = |n: f64| numbers::shown(n, self.spec.decimals);
        Some(match self.read.map_or_else(|| numbers::typed(&typed, self.shown), |read| read(&typed)) {
            Some(number) if written(number) != written(self.shown) => Change::Typed(number),
            Some(_) => Change::Nothing,
            None => Change::Nonsense,
        })
    }

    /// The drag, also by something else than the box: its name.
    pub(crate) fn scrub(&self, ui: &Ui, response: &Response) -> Change {
        // From where it was when the drag began, where it is now before it is rounded, and whether it has moved.
        let id = response.id.with("drag");
        if response.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().data_mut(|d| d.insert_temp(id, (self.shown, self.shown, false)));
        }
        let Some((start, raw, moved)) = ui.ctx().data(|d| d.get_temp::<(f64, f64, bool)>(id)) else {
            return Change::Nothing;
        };
        let cancelled = keys::cancelled(ui.ctx());
        if cancelled || !response.dragged() {
            ui.ctx().data_mut(|d| d.remove::<(f64, f64, bool)>(id));
            // Esc also ends the drag for egui, so `dragged` can not say which of the two it was.
            return match (moved, cancelled) {
                (false, _) => Change::Nothing,
                (true, true) => Change::Cancelled,
                (true, false) => Change::LetGo,
            };
        }
        let raw = numbers::dragged(raw, f64::from(response.drag_delta().x), self.spec, keys::fine(ui.ctx()));
        let to = numbers::rounded(raw, self.spec, keys::in_steps(ui.ctx()));
        let moved = moved || to != start;
        ui.ctx().data_mut(|d| d.insert_temp(id, (start, raw, moved)));
        if moved { Change::Dragged(to - start) } else { Change::Nothing }
    }
}

/// A line with a tick for every tenth, a taller one in the middle, and the violet mark.
fn ruler(ui: &Ui, rect: Rect, along: f64) {
    let painter = ui.painter();
    let line =
        Rect::from_min_max(pos2(rect.left() + 5.0, rect.bottom() - 4.0), pos2(rect.right() - 5.0, rect.bottom() - 3.0));
    painter.rect_filled(line, tokens::SQUARE, tokens::BORDER_CONTROL);
    for tenth in 0..=10u8 {
        let x = line.left() + (line.width() - 1.0) * f32::from(tenth) / 10.0;
        let tall = if tenth == 5 { 7.0 } else { 4.0 };
        let tick = Rect::from_min_max(pos2(x, line.bottom() - tall), pos2(x + 1.0, line.bottom()));
        painter.rect_filled(tick, tokens::SQUARE, tokens::BORDER_CONTROL);
    }
    let x = line.left() + (line.width() - 2.0) * along.clamp(0.0, 1.0) as f32;
    let mark = Rect::from_min_size(pos2(x, line.bottom() - 9.0), vec2(2.0, 9.0));
    painter.rect_filled(mark, tokens::SQUARE, tokens::ACCENT);
}
