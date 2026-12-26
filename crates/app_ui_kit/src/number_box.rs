//! A number to drag sideways or click and type in, wherever it comes from. Shift is finer, Ctrl goes in steps, Esc or
//! the right button takes it back.

use crate::paint::{across, text, text_in, width};
use crate::text_input::{self, Typing};
use crate::tokens::{self, Type};
use crate::{Desk, grade, keys, numbers, pointer};
use app_project::schema::ParamSpec;
use egui::{Align, Align2, Color32, Context, CursorIcon, Id, Rect, Response, Sense, Ui, pos2, vec2};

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

/// To the right of the number, and between it and its unit.
const EDGE: f32 = 5.0;
const UNIT_GAP: f32 = 3.0;

/// How wide a box must be for this number.
pub(crate) fn room_for(ui: &Ui, shown: f64, decimals: u8, unit: &str) -> f32 {
    let unit = if unit.is_empty() { 0.0 } else { width(ui.painter(), unit, Type::Number) + UNIT_GAP };
    width(ui.painter(), &numbers::shown(shown, decimals), Type::Number) + unit + 2.0 * EDGE
}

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
        let words = || numbers::shown(self.shown, self.spec.decimals);
        if response.clicked() || Tabbed::comes_to(ui, id, rect, &words()) {
            ui.ctx().data_mut(|d| d.insert_temp(id, words()));
        }
        // The mark of a slider goes as far as the pointer does. It is two points wide itself.
        let wide = self.slider.then(|| f64::from(slider_line(rect).width()) - f64::from(MARK));
        let change = self.scrub(ui, &response, wide);
        let slider = self.slider;
        let plain = if slider { Color32::TRANSPARENT } else { tokens::surface_raised() };
        ui.painter().rect_filled(rect, tokens::RADIUS, fill(response.hovered(), plain));
        if slider {
            ruler(ui, rect, self.spec.share(self.shown).unwrap_or(0.0), grade::track(self.spec));
        }
        let color = match change {
            Change::Dragged(_) => tokens::accent(),
            _ => self.ink.filter(|_| !response.hovered()).unwrap_or(tokens::TEXT),
        };
        let middle = if slider { rect.top() + 12.0 } else { rect.center().y };
        let mut right = pos2(rect.right() - EDGE, middle);
        if !self.unit.is_empty() {
            text(ui.painter(), right, Align2::RIGHT_CENTER, self.unit, Type::Number, tokens::TEXT_MUTED);
            right.x -= width(ui.painter(), self.unit, Type::Number) + UNIT_GAP;
        }
        // What is behind the point goes first. One that still has no room ends with ..., so it is never read as another number.
        let room = Rect::from_center_size(right, vec2(0.0, rect.height())).with_min_x(rect.left() + 1.0);
        let fits = |words: &str| width(ui.painter(), words, Type::Number) <= room.width();
        let words = numbers::shown_within(self.shown, self.spec.decimals, fits);
        text_in(ui.painter(), room, Align2::RIGHT_CENTER, &words, Type::Number, color);
        (Some(response), change)
    }

    /// While he types.
    fn type_over(&self, ui: &mut Ui, id: Id, rect: Rect) -> Option<Change> {
        let mut typed = ui.ctx().data(|d| d.get_temp::<String>(id))?;
        let opened = typed.clone();
        let typing = text_input::over(ui, id.with("typing"), rect, &mut typed, Type::Number, Align::RIGHT);
        // A number that is as before but was written again counts: it is for all that are picked.
        let is_written = id.with("is_written");
        if typing == Typing::Going {
            Tabbed::hears(ui);
            if typed != opened || text_input::is_written(ui) {
                ui.ctx().data_mut(|d| d.insert_temp(is_written, true));
            }
            if let Some(code) = typed.strip_prefix('=').filter(|_| self.spec.keyable) {
                text_input::leave(ui, id.with("typing"));
                ui.ctx().data_mut(|d| d.remove::<String>(id));
                return Some(Change::Code(code.to_owned()));
            }
            ui.ctx().data_mut(|d| d.insert_temp(id, typed));
            return Some(Change::Nothing);
        }
        ui.ctx().data_mut(|d| d.remove::<String>(id));
        if typing == Typing::Done {
            Tabbed::leaves(ui, id);
        }
        let was_written = ui.ctx().data_mut(|d| d.remove_temp::<bool>(is_written)).is_some() || typed != opened;
        if typing == Typing::Dropped || !was_written {
            return Some(Change::Nothing);
        }
        Some(
            match self.read.map_or_else(|| numbers::typed_in(&typed, self.shown, self.spec.unit), |read| read(&typed)) {
                Some(number) => Change::Typed(number),
                None => Change::Nonsense,
            },
        )
    }

    /// The drag, also by something else than the box: its name. `wide` = how far it is from one end of a slider to the
    /// other.
    pub(crate) fn scrub(&self, ui: &Ui, response: &Response, wide: Option<f64>) -> Change {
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
        let (by, fine) = (f64::from(pointer::pulled_sideways(ui, response)), keys::fine(ui.ctx()));
        let raw = match (wide.filter(|w| *w > 0.0), self.spec.min.zip(self.spec.max)) {
            // Past the end too: when he comes back, the mark waits until the pointer is over it again.
            (Some(wide), Some((min, max))) => raw + by * (max - min) / wide * if fine { 0.1 } else { 1.0 },
            _ => numbers::dragged(raw, by, self.spec, fine),
        };
        let to = numbers::rounded(self.spec.held(raw), self.spec, keys::in_steps(ui.ctx()));
        let moved = moved || to != start;
        ui.ctx().data_mut(|d| d.insert_temp(id, (start, raw, moved)));
        if moved { Change::Dragged(to - start) } else { Change::Nothing }
    }
}

/// A setting that is no value in the project: he drags it, types it or sets it back to the usual. `now` = it, and the
/// usual one. Gives what it is after that.
pub fn setting(
    ui: &mut Ui,
    desk: &mut Desk,
    id: Id,
    rect: Rect,
    spec: &ParamSpec,
    (shown, usual): (f64, f64),
    fill: impl Fn(bool, Color32) -> Color32,
) -> f64 {
    let slider = spec.min.is_some() && spec.max.is_some();
    let number = NumberBox { shown, spec, unit: numbers::unit(spec.unit), slider, read: None, ink: None };
    let (response, change) = number.show(ui, id, rect, fill);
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
    let to = spec.held(to);
    if !matches!(change, Change::Dragged(_)) {
        ui.ctx().data_mut(|d| d.insert_temp(id.with("before"), to));
    }
    to
}

/// Tab goes from the number he types in to the next one in the panel, with Shift to the one before.
#[derive(Clone, Default)]
pub(crate) struct Tabbed {
    /// The one drawn last, and what it shows.
    last: Option<(Id, String)>,
    /// The next one that is drawn is to open.
    goes_on: bool,
    /// Tab was pressed in the one he types in. `true` = with Shift.
    pressed: Option<bool>,
}

impl Tabbed {
    fn slot() -> Id {
        Id::unique("tab_between_numbers")
    }

    fn change<T>(ctx: &Context, change: impl FnOnce(&mut Self) -> T) -> T {
        ctx.data_mut(|d| change(d.get_temp_mut_or_default(Self::slot())))
    }

    /// Whether this one opens now.
    fn comes_to(ui: &Ui, id: Id, rect: Rect, shown: &str) -> bool {
        if !ui.is_enabled() {
            return false;
        }
        let opens = Self::change(ui.ctx(), |t| {
            t.last = Some((id, shown.to_owned()));
            std::mem::take(&mut t.goes_on)
        });
        if opens {
            ui.scroll_to_rect(rect, None);
            ui.ctx().request_repaint();
        }
        opens
    }

    /// With Shift the field first knows in the next picture that he has left it.
    fn hears(ui: &Ui) {
        if let Some(back) = keys::tabbed(ui.ctx()) {
            Self::change(ui.ctx(), |t| t.pressed = Some(back));
        }
    }

    /// He is done in this one.
    fn leaves(ui: &Ui, id: Id) {
        Self::hears(ui);
        let before = Self::change(ui.ctx(), |t| {
            let back = t.pressed.take()?;
            t.goes_on = !back;
            t.last.take().filter(|(last, _)| back && *last != id)
        });
        if let Some((before, words)) = before {
            // Shift+Tab has given it the keyboard already, but it is to open as if he had clicked.
            ui.ctx().memory_mut(|m| m.surrender_focus(before));
            ui.ctx().data_mut(|d| d.insert_temp(before, words));
            ui.ctx().request_repaint();
        }
    }
}

/// Tab goes past the number that is drawn next: something else decides it. Give what this gives to `pass_on` after it.
pub(crate) fn pass(ctx: &Context) -> Tabbed {
    Tabbed::change(ctx, std::mem::take)
}

pub(crate) fn pass_on(ctx: &Context, before: Tabbed) {
    Tabbed::change(ctx, |t| *t = before);
}

/// Another panel is drawn now: Tab never leaves the one he is in.
pub fn new_panel(ctx: &Context) {
    Tabbed::change(ctx, |t| (t.last, t.goes_on) = (None, false));
}

/// How wide the violet mark is.
const MARK: f32 = 2.0;

fn slider_line(rect: Rect) -> Rect {
    Rect::from_min_max(pos2(rect.left() + 5.0, rect.bottom() - 4.0), pos2(rect.right() - 5.0, rect.bottom() - 3.0))
}

/// A line with a tick for every tenth, a taller one in the middle, and the violet mark. The line may go from one
/// colour to another.
fn ruler(ui: &Ui, rect: Rect, along: f64, colors: Option<Vec<Color32>>) {
    let painter = ui.painter();
    let line = slider_line(rect);
    painter.rect_filled(line, tokens::SQUARE, tokens::BORDER_CONTROL);
    for tenth in 0..=10u8 {
        let x = line.left() + (line.width() - 1.0) * f32::from(tenth) / 10.0;
        let tall = if tenth == 5 { 7.0 } else { 4.0 };
        let tick = Rect::from_min_max(pos2(x, line.bottom() - tall), pos2(x + 1.0, line.bottom()));
        painter.rect_filled(tick, tokens::SQUARE, tokens::BORDER_CONTROL);
    }
    let x = line.left() + (line.width() - MARK) * along.clamp(0.0, 1.0) as f32;
    if let Some(colors) = colors {
        painter.add(across(line, &colors));
    }
    let mark = Rect::from_min_size(pos2(x, line.bottom() - 9.0), vec2(MARK, 9.0));
    painter.rect_filled(mark, tokens::SQUARE, tokens::accent());
}
