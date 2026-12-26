//! Numbers of the project: a slider when both ends are known, else a box (`NumberBox`).

use super::value_menu::where_it_is;
use super::{Field, code, fill, now, touched};
use crate::buttons::{Button, tip};
use crate::number_box::{self, Change, NumberBox, Read, room_for};
use crate::tokens;
use crate::{Desk, numbers};
use app_commands::Part;
use app_project::schema::{Control, ParamSpec, Unit};
use app_project::{Address, Value};
use egui::{CursorIcon, Id, Rect, Response, Ui, vec2};
use std::cell::RefCell;

pub(super) fn number(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, part: Part, rect: Rect) {
    let id = field.id.with(part);
    let spec = part_spec(field.spec, part);
    let Some(shown) = now(desk, field.at).and_then(|v| part.read(&v)) else { return };
    let unit = part_unit(field.spec, part);
    let slider = field.spec.control() == Control::Slider && !field.small;
    let ink = desk.app.is_changed_by_hand(field.at).then_some(tokens::accent());
    let ink = ink.or_else(|| desk.app.is_mixed(field.at, component(part)).then_some(tokens::TEXT_MUTED));
    // A place in the picture can be written as a part of it.
    let whole = desk
        .app
        .comp()
        .filter(|_| field.spec.key == "position")
        .and_then(|c| c.size.get(usize::from(part == Part::Y)).copied());
    let from = |typed: &str, was: f64| match whole {
        Some(whole) => numbers::typed_place(typed, was, f64::from(whole)),
        None => numbers::typed_in(typed, was, spec.unit),
    };
    // `+10` is said of each layer's own number.
    let sum = RefCell::new(None);
    let read: &Read<'_> = &|typed: &str| {
        sum.replace(numbers::is_from_now(typed).then(|| typed.to_owned()));
        from(typed, shown)
    };
    let number = NumberBox { shown, spec: &spec, unit, slider, read: Some(read), ink };
    let passed = desk.app.follows(field.at, component(part)).then(|| number_box::pass(ui.ctx()));
    let (response, change) = number.show(ui, id, rect, |hover, plain| fill(desk, field, component(part), hover, plain));
    passed.into_iter().for_each(|p| number_box::pass_on(ui.ctx(), p));
    if let Some(response) = response {
        marked(ui, desk, field, &response, component(part));
    }
    let sum = sum.into_inner();
    let each = |was: f64| sum.as_ref().and_then(|typed| from(typed, was));
    took(ui, desk, field, part, change, &each);
}

/// He drags the number by the name in front of it.
pub(super) fn by_name(ui: &Ui, desk: &mut Desk, field: &Field<'_>, response: Response) -> Response {
    let response = response.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
    if let Some(shown) = now(desk, field.at).and_then(|v| Part::Whole.read(&v)) {
        let change = NumberBox { shown, spec: field.spec, unit: "", slider: false, read: None, ink: None }
            .scrub(ui, &response, None);
        took(ui, desk, field, Part::Whole, change, &|_| None);
    }
    response
}

/// `each` = what a layer gets by its own number, when he wrote what to do with it.
fn took(ui: &Ui, desk: &mut Desk, field: &Field<'_>, part: Part, change: Change, each: &dyn Fn(f64) -> Option<f64>) {
    let follows = desk.app.follows(field.at, component(part));
    let link = desk.app.link_to_change(field.at);
    let done = match change {
        Change::Nothing => Ok(()),
        // What it follows decides.
        Change::Dragged(_) | Change::Typed(_) if follows => {
            desk.say("reason.follows_another");
            Ok(())
        }
        Change::Dragged(by) => {
            desk.app.drag_value(field.at, |was| part.write(was, part.read(was).unwrap_or(0.0) + by, link))
        }
        Change::LetGo if desk.app.store.is_dragging() => {
            let done = desk.app.store.end_drag();
            desk.app.remember(field.at);
            done
        }
        Change::Cancelled if desk.app.store.is_dragging() => desk.app.store.cancel_drag(),
        Change::LetGo | Change::Cancelled => Ok(()),
        Change::Typed(number) => {
            let own = |was: &Value| part.read(was).and_then(each).unwrap_or(number);
            desk.app.set_value(field.at, |was| part.write(was, own(was), link))
        }
        Change::Nonsense => {
            desk.say("message.not_a_number");
            Ok(())
        }
        Change::Code(typed) => {
            code::open(ui.ctx(), desk, field.at, &typed);
            Ok(())
        }
    };
    desk.check(done);
}

/// A dot when others follow this number. When it follows one itself: which, while the pointer is on it.
fn marked(ui: &Ui, desk: &mut Desk, field: &Field<'_>, response: &Response, component: Option<u8>) {
    touched(ui, desk, field, response, component);
    let prop = desk.app.store.project().prop(field.at);
    let driver = prop.and_then(|p| p.drivers.iter().find(|d| d.component.is_none() || d.component == component));
    if let Some(driver) = driver {
        let from = where_it_is(desk, &driver.source, driver.source_component);
        tip(response.clone(), &format!("{} {from}", app_labels::text("value.driven_by")), None);
    } else if desk.app.leads(field.at) {
        let at = response.rect.left_center() + vec2(tokens::SPACE_1 + tokens::DRIVER_DOT / 2.0, 0.0);
        ui.painter().circle_filled(at, tokens::DRIVER_DOT / 2.0, tokens::DRIVER);
    }
}

/// How wide the boxes of a value must be to hold its numbers.
pub(super) fn needs(ui: &Ui, desk: &Desk, field: &Field<'_>) -> f32 {
    let parts: &[Part] = match field.spec.control() {
        Control::NumberPair => &[Part::X, Part::Y],
        Control::NumberField if field.spec.unit == Unit::Degrees => &[Part::Turns, Part::Degrees],
        Control::NumberField => &[Part::Whole],
        // In a small row a slider is a number in a box.
        Control::Slider if field.small => &[Part::Whole],
        _ => return 0.0,
    };
    let Some(value) = now(desk, field.at) else { return 0.0 };
    let room = |part: &Part| {
        let decimals = part_spec(field.spec, *part).decimals;
        Some(room_for(ui, part.read(&value)?, decimals, part_unit(field.spec, *part)))
    };
    parts.iter().filter_map(room).fold(0.0, f32::max)
}

/// Turns are whole numbers and need a slow hand.
fn part_spec(spec: &ParamSpec, part: Part) -> ParamSpec {
    if part == Part::Turns { spec.clone().feel(0.02, 1.0, 0) } else { spec.clone() }
}

fn part_unit(spec: &ParamSpec, part: Part) -> &'static str {
    match part {
        Part::Turns => "\u{d7}",
        Part::X | Part::Y => "",
        Part::Whole | Part::Degrees => numbers::unit(spec.unit),
    }
}

fn component(part: Part) -> Option<u8> {
    match part {
        Part::X => Some(0),
        Part::Y => Some(1),
        Part::Whole | Part::Turns | Part::Degrees => None,
    }
}

pub(super) fn link_button(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect) {
    let Some((key, _)) = field.spec.linked_by else { return };
    let on = desk.app.link_of(field.at).is_some();
    if link_between(ui, field.id, rect, on) {
        let done = desk.app.set_value(&Address::new(field.at.owner, key), |_| Value::Bool(!on));
        desk.check(done);
    }
}

/// The link button in the room between two numbers. Pressed?
pub fn link_between(ui: &Ui, id: Id, rect: Rect, on: bool) -> bool {
    let button = Button::new(if on { "link" } else { "unlink" }).icon_size(tokens::ICON_SMALL);
    let button = button.color(if on { tokens::accent() } else { tokens::TEXT });
    let rect = Rect::from_center_size(rect.center(), vec2(rect.width().min(tokens::CONTROL), tokens::CONTROL));
    button.show(ui, id.with("link"), rect).clicked()
}
