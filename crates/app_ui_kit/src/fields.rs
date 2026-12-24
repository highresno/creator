//! One value, shown and changed. The ONE place for it: Properties, the timeline and Nodes all use these. What a value
//! looks like follows from its `ParamSpec`; no panel chooses.

use crate::buttons::{Button, dropdown, switch};
use crate::menu::{self, Pointed, Row};
use crate::paint::{frame, text, width};
use crate::text_input::{self, Typing};
use crate::tokens::{self, Type};
use crate::{Desk, keys, numbers};
use app_commands::{Link, Part};
use app_project::schema::{Choices, Control, ParamSpec, Unit};
use app_project::{Address, Value};
use egui::{Align, Align2, Color32, CursorIcon, Id, Rect, Response, Sense, Ui, pos2, vec2};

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
            touched(ui, desk, field, &response);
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

/// Backspace and I work on the value under the pointer; the right button opens its menu.
fn touched(ui: &Ui, desk: &mut Desk, field: &Field<'_>, response: &Response) {
    if response.hovered() {
        desk.value_under_pointer = Some(field.at.clone());
    }
    let menu_id = field.id.with("value_menu");
    if let Some(at) = keys::menu_wanted(response) {
        menu::open(ui.ctx(), menu_id, at, tokens::MENU_MIN_WIDTH);
    }
    value_menu(ui, desk, field, menu_id);
}

fn value_menu(ui: &Ui, desk: &mut Desk, field: &Field<'_>, id: Id) {
    menu::show(ui.ctx(), id, |m| {
        let key = desk.app.has_key_here(field.at);
        let animated = desk.app.store.project().prop(field.at).is_some_and(|p| p.is_animated());
        let mut row = |label: &str, key: Option<&str>, grey: bool| {
            m.row(&Row { words: app_labels::text(label), key, grey, ..Row::default() }) == Pointed::Chosen
        };
        let done = if row("menu.reset", Some(keys::RESET), false) {
            desk.app.reset_value(field.at)
        } else if row("menu.add_key", Some(keys::KEY_HERE), key != Some(false))
            || row("menu.delete_key", None, key != Some(true))
        {
            desk.app.toggle_key(field.at)
        } else if row("menu.clear_keys", None, !animated) {
            desk.app.clear_keys(field.at)
        } else {
            Ok(())
        };
        desk.check(done);
    });
}

/// Yellow when it has keys, stronger when one is on this frame. Violet when it follows something.
fn fill(desk: &Desk, field: &Field<'_>, hover: bool, plain: Option<Color32>) -> Option<Color32> {
    let prop = desk.app.store.project().prop(field.at)?;
    if !prop.drivers.is_empty() || prop.expression.as_ref().is_some_and(|e| e.enabled) {
        return Some(tokens::mix(tokens::DRIVER, tokens::DRIVER_FILL, tokens::SURFACE_RAISED));
    }
    if desk.app.has_key_here(field.at) == Some(true) {
        return Some(tokens::mix(tokens::KEY, tokens::KEY_HERE_FILL, tokens::SURFACE_RAISED));
    }
    if prop.is_animated() {
        return Some(tokens::mix(tokens::KEY, tokens::KEY_FILL, tokens::SURFACE_RAISED));
    }
    if hover { Some(tokens::SURFACE_OVERLAY) } else { plain }
}

/// A number to drag sideways or click and type in. Shift is finer, Ctrl goes in steps, Esc or the right button takes it
/// back. A slider shows where it is between its ends.
fn number(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, part: Part, rect: Rect) {
    let id = field.id.with(part);
    let spec = part_spec(field.spec, part);
    let Some(shown) = now(desk, field.at).and_then(|v| part.read(&v)) else { return };
    if type_over(ui, desk, field, part, (id, rect), (shown, &spec)) {
        return;
    }
    let response =
        ui.interact(rect, id, Sense::click_and_drag()).on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
    touched(ui, desk, field, &response);
    if response.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id, numbers::shown(shown, spec.decimals)));
    }
    let dragging = scrub(ui, desk, field, part, (&response, shown), &spec);
    let slider = field.spec.control() == Control::Slider;
    let plain = (!slider).then_some(tokens::SURFACE_RAISED);
    if let Some(color) = fill(desk, field, response.hovered(), plain) {
        ui.painter().rect_filled(rect, tokens::RADIUS, color);
    }
    if slider {
        ruler(ui, rect, spec.min.zip(spec.max).map_or(0.0, |(min, max)| (shown - min) / (max - min)));
    }
    let color = if dragging { tokens::ACCENT } else { tokens::TEXT };
    let middle = if slider { rect.top() + 12.0 } else { rect.center().y };
    let mut right = pos2(rect.right() - 5.0, middle);
    let unit = if matches!(part, Part::X | Part::Y) { "" } else { part_unit(field.spec, part) };
    if !unit.is_empty() {
        text(ui.painter(), right, Align2::RIGHT_CENTER, unit, Type::Number, tokens::TEXT_MUTED);
        right.x -= width(ui.painter(), unit, Type::Number) + 3.0;
    }
    text(ui.painter(), right, Align2::RIGHT_CENTER, numbers::shown(shown, spec.decimals), Type::Number, color);
}

/// Turns are whole numbers and need a slow hand.
fn part_spec(spec: &ParamSpec, part: Part) -> ParamSpec {
    if part == Part::Turns { spec.clone().feel(0.02, 1.0, 0) } else { spec.clone() }
}

fn part_unit(spec: &ParamSpec, part: Part) -> &'static str {
    if part == Part::Turns { "\u{d7}" } else { numbers::unit(spec.unit) }
}

/// `true` while he types.
fn type_over(
    ui: &mut Ui,
    desk: &mut Desk,
    field: &Field<'_>,
    part: Part,
    (id, rect): (Id, Rect),
    (now, spec): (f64, &ParamSpec),
) -> bool {
    let Some(mut typed) = ui.ctx().data(|d| d.get_temp::<String>(id)) else { return false };
    match text_input::over(ui, id.with("typing"), rect, &mut typed, Type::Number, Align::RIGHT) {
        Typing::Going => {
            ui.ctx().data_mut(|d| d.insert_temp(id, typed));
        }
        Typing::Dropped => ui.ctx().data_mut(|d| d.remove::<String>(id)),
        Typing::Done => {
            ui.ctx().data_mut(|d| d.remove::<String>(id));
            match numbers::typed(&typed, now) {
                Some(number) if numbers::shown(number, spec.decimals) != numbers::shown(now, spec.decimals) => {
                    let link = desk.app.link_of(field.at);
                    let done = desk.app.set_value(field.at, |was| part.write(was, number, link));
                    desk.check(done);
                }
                Some(_) => {}
                None => desk.say("message.not_a_number"),
            }
        }
    }
    true
}

/// `true` while it is dragged.
fn scrub(
    ui: &Ui,
    desk: &mut Desk,
    field: &Field<'_>,
    part: Part,
    (response, shown): (&Response, f64),
    spec: &ParamSpec,
) -> bool {
    // From where it was when the drag began, and where it is now before it is rounded.
    let id = response.id.with("drag");
    if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().data_mut(|d| d.insert_temp(id, (shown, shown)));
    }
    let Some((start, raw)) = ui.ctx().data(|d| d.get_temp::<(f64, f64)>(id)) else { return false };
    if keys::cancelled(ui.ctx()) || !response.dragged() {
        ui.ctx().data_mut(|d| d.remove::<(f64, f64)>(id));
        if desk.app.store.is_dragging() {
            let done = if response.dragged() { desk.app.store.cancel_drag() } else { desk.app.store.end_drag() };
            desk.check(done);
        }
        return false;
    }
    let raw = numbers::dragged(raw, f64::from(response.drag_delta().x), spec, keys::fine(ui.ctx()));
    ui.ctx().data_mut(|d| d.insert_temp(id, (start, raw)));
    let (to, link) = (numbers::rounded(raw, spec, keys::in_steps(ui.ctx())), desk.app.link_of(field.at));
    if to != start || desk.app.store.is_dragging() {
        let by = to - start;
        let done = desk.app.drag_value(field.at, |was| part.write(was, part.read(was).unwrap_or(0.0) + by, link));
        desk.check(done);
    }
    true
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

fn link_button(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect) {
    let Some(key) = field.spec.linked_by else { return };
    let on = desk.app.link_of(field.at) != Link::Off;
    let button = Button::new(if on { "link" } else { "unlink" }).icon_size(tokens::ICON_SMALL);
    let button = button.color(if on { tokens::ACCENT } else { tokens::TEXT });
    let rect = Rect::from_center_size(rect.center(), vec2(rect.width().min(tokens::CONTROL), tokens::CONTROL));
    if button.show(ui, field.id.with("link"), rect).clicked() {
        let done = desk.app.set_value(&Address::new(field.at.owner, key), |_| Value::Bool(!on));
        desk.check(done);
    }
}

/// A list. The picture shows each choice while the pointer is on it; nothing is kept before he clicks.
fn choice(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let Value::Choice(chosen) = value else { return };
    let chosen = chosen.to_string();
    let all = choices(field.spec);
    let name = all.iter().find(|(code, _)| *code == chosen).map_or(chosen.as_str(), |(_, name)| name.as_str());
    let wide = width(ui.painter(), name, Type::LabelStrong) + tokens::ICON + tokens::SPACE_1;
    let button = rect.with_min_x((rect.right() - wide).max(rect.left()));
    let response = dropdown(ui, field.id, button, name);
    touched(ui, desk, field, &response);
    // While the list is open it remembers what was chosen before; the store holds the rest, as in any drag.
    let list = field.id.with("choices");
    if response.clicked() {
        menu::open(ui.ctx(), list, rect.left_bottom() + vec2(0.0, tokens::SPACE_1), rect.width());
        ui.ctx().data_mut(|d| d.insert_temp(list, chosen.clone()));
    }
    let Some(before) = ui.ctx().data(|d| d.get_temp::<String>(list)) else { return };
    let mut pointed = (None, false);
    menu::show(ui.ctx(), list, |m| {
        for (code, name) in &all {
            let row = Row { words: name, current: *code == before, to_the_right: true, ..Row::default() };
            match m.row(&row) {
                Pointed::No => {}
                Pointed::Over => pointed = (Some(code), false),
                Pointed::Chosen => pointed = (Some(code), true),
            }
        }
    });
    let open = menu::is_open(ui.ctx(), list);
    let (code, picked) = pointed;
    let done = match code {
        Some(code) => desk.app.drag_value(field.at, |_| Value::choice(code)),
        None if desk.app.store.is_dragging() => desk.app.drag_value(field.at, Value::clone),
        None => Ok(()),
    };
    desk.check(done);
    if open {
        return;
    }
    ui.ctx().data_mut(|d| d.remove::<String>(list));
    if desk.app.store.is_dragging() {
        let done = if picked { desk.app.store.end_drag() } else { desk.app.store.cancel_drag() };
        desk.check(done);
    }
}

/// Code and name of everything a dropdown can be.
fn choices(spec: &ParamSpec) -> Vec<(String, String)> {
    match &spec.choices {
        Choices::Fixed(list) => {
            let name = |code: &str| app_labels::text(&format!("enum.{}.{code}", spec.key)).to_owned();
            list.iter().map(|code| ((*code).to_owned(), name(code))).collect()
        }
        Choices::Own(list) => {
            list.iter().map(|(code, name)| (code.as_str().to_owned(), app_labels::name(name, None))).collect()
        }
    }
}

fn color(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let Value::Color(color) = value else { return };
    let [w, h] = tokens::SWATCH;
    let swatch = Rect::from_min_size(pos2(rect.right() - w, rect.center().y - h / 2.0), vec2(w, h));
    let response = ui.interact(swatch, field.id, Sense::click());
    touched(ui, desk, field, &response);
    crate::paint::checker(ui.painter(), swatch);
    ui.painter().rect_filled(swatch, tokens::RADIUS, tokens::picked(*color));
    let edge = if response.hovered() { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL };
    frame(ui.painter(), swatch, tokens::RADIUS, edge);
}
