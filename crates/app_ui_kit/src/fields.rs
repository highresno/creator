//! One value, shown and changed. The ONE place for it: Properties, the timeline and Nodes all use these. What a value
//! looks like follows from its `ParamSpec`; no panel chooses.

mod boxed;
mod choice;
pub mod code;
mod code_numbers;
mod color;
mod curves;
mod font;
mod in_words;
mod mask_slot;
mod number;
mod ramp;
mod stopwatch;
mod thing;
mod unfolded;
mod value_menu;
mod wheel;
mod words;

use crate::buttons::switch;
use crate::grip::Grip;
use crate::menu::Menu;
use crate::paint::{dashed, frame, text_in};
use crate::tokens::Type;
use crate::{Desk, keys, menu, picker, tokens};
use app_commands::Part;
use app_project::schema::{Control, ParamSpec, Unit};
use app_project::{Address, EditError, Thing, Value};
use choice::choice;
pub use choice::choice_name;
pub use color::{pick, pick_ink};
use egui::{Align2, Color32, CursorIcon, Id, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};
pub(crate) use font::style as font_style;
pub use mask_slot::{mask_picture, mask_slot};
pub use number::link_between;
use number::{link_button, needs, number};
pub use stopwatch::stopwatch;
use unfolded::small_picture;
pub(crate) use value_menu::plain as menu_row;
pub use words::folder_button;

/// What a field is about.
pub struct Field<'a> {
    pub at: &'a Address,
    pub spec: &'a ParamSpec,
    /// Two panels may show the same value: each has its own.
    pub id: Id,
    /// In a low row, as in the timeline: a number is always a box there, a curve is a small picture that opens.
    pub small: bool,
}

/// Draws the control the value has, to the right in `rect`. Gives where what he sees of it begins: a colour or a word is
/// smaller than its room.
pub fn control(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, columns: Columns) -> f32 {
    let wired = desk.app.wired(field.at).unwrap_or_default();
    if wired.parts != [false; 2] && (wired.pixels || wired.value.is_none()) {
        return rect.right();
    }
    if wired.parts == [true; 2] {
        return locked(ui, true, |ui| free(ui, desk, field, rect, columns, [false; 2]));
    }
    free(ui, desk, field, rect, columns, wired.parts)
}

/// A wire decides: it is seen, but he can not change it here.
fn locked<T>(ui: &mut Ui, on: bool, draw: impl FnOnce(&mut Ui) -> T) -> T {
    if !on {
        return draw(ui);
    }
    let mut still = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()).id_salt("wired"));
    still.visuals_mut().disabled_alpha = tokens::WIRED;
    still.disable();
    draw(&mut still)
}

/// `wired` = the numbers of a pair that a wire decides.
fn free(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, columns: Columns, wired: [bool; 2]) -> f32 {
    let Some(value) = now(desk, field.at) else { return rect.right() };
    let is_number = matches!(field.spec.control(), Control::Slider | Control::NumberField | Control::NumberPair);
    let was = ui.opacity();
    if !is_number && desk.app.is_mixed(field.at, None) {
        ui.multiply_opacity(tokens::MIXED);
    }
    let mut begins = rect.left();
    match field.spec.control() {
        Control::Slider if !field.small => number(ui, desk, field, Part::Whole, rect),
        Control::NumberField if field.spec.unit == Unit::Degrees => {
            let [left, _, right] = columns.pair(rect);
            number(ui, desk, field, Part::Turns, left);
            number(ui, desk, field, Part::Degrees, right);
            begins = left.left();
        }
        Control::Slider | Control::NumberField => {
            let one = columns.single(rect);
            number(ui, desk, field, Part::Whole, one);
            begins = one.left();
        }
        Control::NumberPair => {
            let [left, link, right] = columns.pair(rect);
            locked(ui, wired[0], |ui| number(ui, desk, field, Part::X, left));
            link_button(ui, desk, field, link);
            locked(ui, wired[1], |ui| number(ui, desk, field, Part::Y, right));
            begins = left.left();
        }
        Control::Switch => {
            let on = value == Value::Bool(true);
            let response = switch(ui, field.id, rect.right_center(), on);
            begins = response.rect.left();
            touched(ui, desk, field, &response, None);
            if response.clicked() {
                put(desk, field, false, Value::Bool(!on));
            }
        }
        Control::Dropdown => choice(ui, desk, field, rect, &value),
        Control::Color => begins = color::color(ui, desk, field, rect, &value),
        Control::Curves | Control::Curve | Control::Gradient | Control::Wheel => {
            with_room(ui, desk, field, rect, &value)
        }
        Control::Picker(_) => {
            if let Value::Ref(to) = value {
                thing::thing(ui, desk, field, rect, to);
            }
        }
        Control::Font => {
            if let Value::Font(font) = &value {
                font::font(ui, desk, field, rect, font);
            }
        }
        Control::Tags => {
            if let Value::Tags(on) = &value {
                font::features(ui, desk, field, rect, on);
            }
        }
        Control::StyledText => begins = written(ui, desk, field, rect, &value),
        Control::Text => {
            if let Value::Text(now) = &value {
                begins = words::words(ui, desk, field, rect, now);
            }
        }
        Control::Folder => {
            if let Value::Text(now) = &value {
                begins = words::folder(ui, desk, field, rect, now);
            }
        }
        Control::Path | Control::Drawing | Control::Hints | Control::Trace | Control::Survey => {
            begins = stopwatch::alone(ui, desk, field, rect)
        }
    }
    ui.set_opacity(was);
    begins
}

/// How high a value is that needs the whole width and has no name before it. `None` = an ordinary row.
pub fn tall(_ui: &Ui, _desk: &Desk, _at: &Address, spec: &ParamSpec, wide: f32) -> Option<f32> {
    match spec.control() {
        Control::Curves => Some(curves::height(wide, false)),
        Control::Curve => Some(curves::height(wide, true)),
        Control::Gradient => Some(ramp::height()),
        Control::Wheel => Some(wheel::height(wide)),
        _ => None,
    }
}

/// Over a field that takes the whole width.
const TOP: f32 = 2.0;

/// What needs the whole width: itself, or a small picture that opens it.
fn with_room(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let one = field.spec.control() == Control::Curve;
    match value {
        Value::Curves(now) if field.small => curves::small(ui, desk, field, rect, now, one),
        Value::Curves(now) => curves::curves(ui, desk, field, rect, now, one),
        Value::Gradient(now) if field.small => ramp::small(ui, desk, field, rect, now),
        Value::Gradient(now) => ramp::ramp(ui, desk, field, rect, now),
        Value::Pair(now) if field.small => wheel::small(ui, desk, field, rect, *now),
        Value::Pair(now) => wheel::wheel(ui, desk, field, rect, *now),
        _ => {}
    }
}

/// The first line of a text. A press lets him write in the picture, the one place for that.
fn written(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) -> f32 {
    let response = ui.interact(rect, field.id, Sense::click()).on_hover_cursor(CursorIcon::Text);
    let color = fill(desk, field, None, response.hovered(), Color32::TRANSPARENT);
    ui.painter().rect_filled(rect, tokens::RADIUS, color);
    let words = in_words::in_words(desk.app.store.project(), None, value);
    let first = words.lines().next().unwrap_or_default();
    let inside = rect.shrink2(vec2(tokens::SPACE_1, 0.0));
    let words = text_in(ui.painter(), inside, Align2::RIGHT_CENTER, first, Type::Menu, tokens::TEXT);
    touched(ui, desk, field, &response, None);
    if response.clicked()
        && let Thing::Layer(layer) = field.at.owner
    {
        if desk.app.session.active != Some(layer) {
            desk.app.pick_one(Some(layer), false);
        }
        desk.run("text.edit");
    }
    words.left()
}

/// After all panels: what floats over them because of a value.
pub fn floating(ui: &Ui, desk: &mut Desk) {
    code::floating(ui, desk);
    unfolded::show(ui, desk);
    picker::show(ui, desk);
    color::follow(ui.ctx(), desk);
}

impl Field<'_> {
    /// One number in a box, not two beside each other.
    pub fn is_one_number(&self) -> bool {
        match self.spec.control() {
            Control::NumberField => self.spec.unit != Unit::Degrees,
            Control::Slider => self.small,
            _ => false,
        }
    }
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

    /// Boxes wide enough for the numbers of `field`, as far as there is room for them in `block`.
    pub fn holding(self, ui: &Ui, desk: &Desk, field: &Field<'_>, block: f32) -> Self {
        let need = needs(ui, desk, field);
        let [usual, link] = self.pair.unwrap_or([tokens::FIELD_WIDTH, tokens::TILE]);
        if need <= usual {
            return self;
        }
        // One number leaves the room of the other for the name.
        let is_one = field.is_one_number();
        // Some letters of the name always have room.
        let least = tokens::NAME_LEAST;
        let most = if is_one { (block * 0.7).min(block - least) } else { (block - link - least) / 2.0 }.max(usual);
        Self { pair: Some([need.min(most), link]) }
    }

    /// The room sliders and pairs have.
    pub fn width(self) -> Option<f32> {
        self.pair.map(|[field, link]| 2.0 * field + link)
    }

    /// The first box, the link button and the second box.
    pub fn pair(self, rect: Rect) -> [Rect; 3] {
        let [field, link] = self.pair.unwrap_or([tokens::FIELD_WIDTH, tokens::TILE]);
        let right = rect.with_min_x(rect.right() - field);
        let between = Rect::from_min_max(pos2(right.left() - link, rect.top()), right.left_bottom());
        let left = Rect::from_min_max(pos2(between.left() - field, rect.top()), between.left_bottom());
        [left, between, right]
    }

    /// The box of a row with one number.
    pub(crate) fn single(self, rect: Rect) -> Rect {
        let field = self.pair.map_or(tokens::FIELD_WIDTH, |[field, _]| field);
        rect.with_min_x(rect.right() - field.max(0.0))
    }
}

pub(crate) fn now(desk: &Desk, at: &Address) -> Option<Value> {
    let wired = desk.app.wired(at).and_then(|w| w.value);
    wired.or_else(|| desk.app.value_now(at))
}

/// Backspace, I and the commands about one value work on the one under the pointer; the right button opens its menu.
/// `component` = the number of a pair.
fn touched(ui: &Ui, desk: &mut Desk, field: &Field<'_>, response: &Response, component: Option<u8>) {
    touched_with(ui, desk, field, response, component, |_, _| {});
    let (project, frame) = (desk.app.store.project(), desk.app.session.frame);
    if project.prop(field.at).is_some_and(|p| p.is_only_here(frame, component)) {
        // No key has it, so it goes when the playhead moves.
        dashed(ui.painter(), response.rect, tokens::KEY);
    }
}

/// Over its name, or the rest of its row, it is the whole value, not one of its numbers.
pub(crate) fn named(ui: &Ui, desk: &mut Desk, field: &Field<'_>, name: Rect) -> Response {
    let response = ui.interact(name, field.id.with("name"), Sense::click());
    touched_with(ui, desk, field, &response, None, |_, _| {});
    response
}

/// The same, and a single number can be dragged by its name.
pub(crate) fn named_and_dragged(ui: &Ui, desk: &mut Desk, field: &Field<'_>, name: Rect) -> Response {
    let is_number = matches!(field.spec.control(), Control::Slider | Control::NumberField);
    if !is_number || field.spec.unit == Unit::Degrees {
        return named(ui, desk, field, name);
    }
    let response = ui.interact(name, field.id.with("name"), Sense::click_and_drag());
    let response = number::by_name(ui, desk, field, response);
    touched_with(ui, desk, field, &response, None, |_, _| {});
    response
}

/// `more` = rows of its own, over those every value has.
fn touched_with(
    ui: &Ui,
    desk: &mut Desk,
    field: &Field<'_>,
    response: &Response,
    component: Option<u8>,
    more: impl FnOnce(&mut Menu<'_>, &mut Desk),
) {
    let pulled_to = desk.pulling && ui.rect_contains_pointer(response.rect);
    if pulled_to {
        frame(ui.painter(), response.rect, tokens::RADIUS, tokens::accent());
    }
    if pulled_to || (response.hovered() && !menu::any_open(ui.ctx())) {
        desk.app.session.pointed.value = Some(field.at.clone());
        desk.app.session.pointed.component = component;
    }
    let menu_id = response.id.with("value_menu");
    if let Some(at) = keys::menu_wanted(response) {
        menu::open(ui.ctx(), menu_id, at, tokens::MENU_MIN_WIDTH);
    }
    menu::show(ui.ctx(), menu_id, |m| {
        more(m, desk);
        value_menu::rows(m, desk, field, component);
    });
}

/// What it follows decides, not he.
fn follows(desk: &Desk, at: &Address) -> bool {
    desk.app.follows(at, None)
}

/// Opens the list of a dropdown under it.
fn open_list(ui: &Ui, desk: &mut Desk, at: &Address, list: Id, rect: Rect) {
    if follows(desk, at) {
        desk.say("reason.follows_another");
    } else {
        menu::open_below(ui, list, rect);
    }
}

/// He lets go of something in a field: one step. `false` = he took it back.
pub(crate) fn drag_is_kept(desk: &mut Desk, grip: Grip) -> Result<bool, EditError> {
    if !desk.app.store.is_dragging() {
        return Ok(true);
    }
    if grip == Grip::LetGo {
        desk.app.store.end_drag().map(|()| true)
    } else {
        desk.app.store.cancel_drag().map(|()| false)
    }
}

/// The same new value on all picked layers. `going` = he has not let go yet.
fn put(desk: &mut Desk, field: &Field<'_>, going: bool, new: Value) {
    if follows(desk, field.at) {
        desk.say("reason.follows_another");
        return;
    }
    let done = if going {
        desk.app.drag_value(field.at, |_| new.clone())
    } else {
        desk.app.set_value(field.at, |_| new.clone())
    };
    desk.check(done);
    if !going {
        desk.app.remember(field.at);
    }
}

/// Yellow when it has keys, stronger when one is on this frame. Violet when it follows something.
/// `component` = the number of a pair it is about.
fn fill(desk: &Desk, field: &Field<'_>, component: Option<u8>, hover: bool, plain: Color32) -> Color32 {
    let tinted = |color, amount| tokens::mix(color, amount, tokens::surface_raised());
    let Some(prop) = desk.app.store.project().prop(field.at) else { return plain };
    if desk.app.follows(field.at, component) || prop.expression.as_ref().is_some_and(|e| e.enabled) {
        return tinted(tokens::DRIVER, tokens::DRIVER_FILL);
    }
    if desk.app.has_key_here(field.at) == Some(true) {
        return tinted(tokens::KEY, tokens::KEY_HERE_FILL);
    }
    if prop.is_animated() {
        return tinted(tokens::KEY, tokens::KEY_FILL);
    }
    if hover { tokens::surface_overlay() } else { plain }
}
