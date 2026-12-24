//! Numbers of the project: a slider when both ends are known, else a box (`NumberBox`).

use super::{Field, code, fill, now, touched};
use crate::buttons::Button;
use crate::number_box::{Change, NumberBox};
use crate::{Desk, numbers, tokens};
use app_commands::{Link, Part};
use app_project::schema::{Control, ParamSpec};
use app_project::{Address, Value};
use egui::{Rect, Ui, vec2};

pub(super) fn number(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, part: Part, rect: Rect) {
    let id = field.id.with(part);
    let spec = part_spec(field.spec, part);
    let Some(shown) = now(desk, field.at).and_then(|v| part.read(&v)) else { return };
    let unit = if matches!(part, Part::X | Part::Y) { "" } else { part_unit(field.spec, part) };
    let slider = field.spec.control() == Control::Slider && !field.small;
    let number = NumberBox { shown, spec: &spec, unit, slider };
    let (response, change) = number.show(ui, id, rect, |hover, plain| fill(desk, field, hover, plain));
    if let Some(response) = response {
        touched(ui, desk, field, &response, component(part));
    }
    let follows = desk.app.store.project().prop(field.at).is_some_and(|p| !p.drivers.is_empty());
    let link = desk.app.link_of(field.at);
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
        Change::LetGo if desk.app.store.is_dragging() => desk.app.store.end_drag(),
        Change::Cancelled if desk.app.store.is_dragging() => desk.app.store.cancel_drag(),
        Change::LetGo | Change::Cancelled => Ok(()),
        Change::Typed(number) => desk.app.set_value(field.at, |was| part.write(was, number, link)),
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

/// Turns are whole numbers and need a slow hand.
fn part_spec(spec: &ParamSpec, part: Part) -> ParamSpec {
    if part == Part::Turns { spec.clone().feel(0.02, 1.0, 0) } else { spec.clone() }
}

fn part_unit(spec: &ParamSpec, part: Part) -> &'static str {
    if part == Part::Turns { "\u{d7}" } else { numbers::unit(spec.unit) }
}

fn component(part: Part) -> Option<u8> {
    match part {
        Part::X => Some(0),
        Part::Y => Some(1),
        Part::Whole | Part::Turns | Part::Degrees => None,
    }
}

pub(super) fn link_button(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect) {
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
