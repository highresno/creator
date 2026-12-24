//! One value, shown and changed. The ONE place for it: Properties, the timeline and Nodes all use these. What a value
//! looks like follows from its `ParamSpec`; no panel chooses.

mod choice;
pub mod code;
mod in_words;
mod number;
mod value_menu;

use crate::buttons::switch;
use crate::paint::frame;
use crate::{Desk, keys, menu, tokens};
use app_commands::Part;
use app_project::schema::{Control, ParamSpec, Unit};
use app_project::{Address, Value};
use choice::choice;
use egui::{Color32, Id, Rect, Response, Sense, Ui, pos2, vec2};
use number::{link_button, number};

/// What a field is about.
pub struct Field<'a> {
    pub at: &'a Address,
    pub spec: &'a ParamSpec,
    /// Two panels may show the same value: each has its own.
    pub id: Id,
}

/// Draws the control the value has, to the right in `rect`.
pub fn control(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, columns: Columns) {
    let Some(value) = now(desk, field.at) else { return };
    match field.spec.control() {
        Control::Slider => number(ui, desk, field, Part::Whole, rect),
        Control::NumberField if field.spec.unit == Unit::Degrees => {
            let [left, _, right] = columns.pair(rect);
            number(ui, desk, field, Part::Turns, left);
            number(ui, desk, field, Part::Degrees, right);
        }
        Control::NumberField => number(ui, desk, field, Part::Whole, columns.single(rect)),
        Control::NumberPair => {
            let [left, link, right] = columns.pair(rect);
            number(ui, desk, field, Part::X, left);
            link_button(ui, desk, field, link);
            number(ui, desk, field, Part::Y, right);
        }
        Control::Switch => {
            let on = value == Value::Bool(true);
            let response = switch(ui, field.id, rect.right_center(), on);
            touched(ui, desk, field, &response, None);
            if response.clicked() {
                let done = desk.app.set_value(field.at, |_| Value::Bool(!on));
                desk.check(done);
            }
        }
        Control::Dropdown => choice(ui, desk, field, rect, &value),
        Control::Color => color(ui, desk, field, rect, &value),
        Control::Text
        | Control::Picker(_)
        | Control::Path
        | Control::Gradient
        | Control::Curves
        | Control::StyledText
        | Control::Font
        | Control::Tags
        | Control::Drawing => {}
    }
}

/// How high a value is that needs the whole width and has no name before it. `None` = an ordinary row.
pub fn tall(_ui: &Ui, _desk: &Desk, _at: &Address, _spec: &ParamSpec, _wide: f32) -> Option<f32> {
    None
}

/// After all panels: what floats over them because of a value.
pub fn floating(ui: &Ui, desk: &mut Desk) {
    code::floating(ui, desk);
}

/// How the boxes of a block of rows stand under each other: two boxes with a link between them, and a single one under
/// the second box. They get narrower together when there is little room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    /// `None` = no row has two numbers: a slider then starts where the names end.
    pub pair: Option<[f32; 2]>,
}

impl Columns {
    pub fn of(block: f32, pairs: bool) -> Self {
        let field = ((block - 112.0) / 2.0).clamp(24.0, tokens::FIELD_WIDTH);
        Self { pair: pairs.then_some([field, (block - 190.0).clamp(20.0, tokens::TILE)]) }
    }

    /// The room sliders and pairs have.
    pub fn width(self) -> Option<f32> {
        self.pair.map(|[field, link]| 2.0 * field + link)
    }

    fn pair(self, rect: Rect) -> [Rect; 3] {
        let [field, link] = self.pair.unwrap_or([tokens::FIELD_WIDTH, tokens::TILE]);
        let right = rect.with_min_x(rect.right() - field);
        let between = Rect::from_min_max(pos2(right.left() - link, rect.top()), right.left_bottom());
        let left = Rect::from_min_max(pos2(between.left() - field, rect.top()), between.left_bottom());
        [left, between, right]
    }

    fn single(self, rect: Rect) -> Rect {
        let field = self.pair.map_or(tokens::FIELD_WIDTH, |[field, _]| field);
        rect.with_min_x(rect.right() - field.max(0.0))
    }
}

fn now(desk: &Desk, at: &Address) -> Option<Value> {
    desk.app.eval().value(at, desk.app.now()?)
}

/// Backspace, I and the commands about one value work on the one under the pointer; the right button opens its menu.
/// `component` = the number of a pair.
fn touched(ui: &Ui, desk: &mut Desk, field: &Field<'_>, response: &Response, component: Option<u8>) {
    let pulled_to = desk.pulling && ui.rect_contains_pointer(response.rect);
    if pulled_to {
        frame(ui.painter(), response.rect, tokens::RADIUS, tokens::ACCENT);
    }
    if pulled_to || (response.hovered() && !menu::any_open(ui.ctx())) {
        desk.app.session.pointed.value = Some(field.at.clone());
        desk.app.session.pointed.component = component;
    }
    let menu_id = response.id.with("value_menu");
    if let Some(at) = keys::menu_wanted(response) {
        menu::open(ui.ctx(), menu_id, at, tokens::MENU_MIN_WIDTH);
    }
    value_menu::show(ui, desk, field, menu_id);
}

/// Yellow when it has keys, stronger when one is on this frame. Violet when it follows something.
fn fill(desk: &Desk, field: &Field<'_>, hover: bool, plain: Color32) -> Color32 {
    let tinted = |color, amount| tokens::mix(color, amount, tokens::SURFACE_RAISED);
    let Some(prop) = desk.app.store.project().prop(field.at) else { return plain };
    if !prop.drivers.is_empty() || prop.expression.as_ref().is_some_and(|e| e.enabled) {
        return tinted(tokens::DRIVER, tokens::DRIVER_FILL);
    }
    if desk.app.has_key_here(field.at) == Some(true) {
        return tinted(tokens::KEY, tokens::KEY_HERE_FILL);
    }
    if prop.is_animated() {
        return tinted(tokens::KEY, tokens::KEY_FILL);
    }
    if hover { tokens::SURFACE_OVERLAY } else { plain }
}

fn color(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let Value::Color(color) = value else { return };
    let [w, h] = tokens::SWATCH;
    let swatch = Rect::from_min_size(pos2(rect.right() - w, rect.center().y - h / 2.0), vec2(w, h));
    let response = ui.interact(swatch, field.id, Sense::click());
    touched(ui, desk, field, &response, None);
    crate::paint::checker(ui.painter(), swatch);
    ui.painter().rect_filled(swatch, tokens::RADIUS, tokens::picked(*color));
    let edge = if response.hovered() { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL };
    frame(ui.painter(), swatch, tokens::RADIUS, edge);
}
