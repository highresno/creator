//! What the layer has: its own sections, its shapes and animators, and under a line its effects in the order they are
//! drawn. Dragging a row changes the order.

use super::{Properties, Section, Shown};
use app_project::{Address, Family, Item, ItemId, Layer, Thing, Value};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::icons::{icon, of_command, of_layer, of_part};
use app_ui_kit::menu::{self, Row};
use app_ui_kit::paint::{bottom_line, text, width};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Id, Rect, Response, Sense, Ui, keys, rename, scroll, vec2};

const FAMILIES: [Family; 3] = [Family::Shape, Family::Animator, Family::Effect];

/// How a row looks.
struct Look<'a> {
    icon: &'a str,
    on: bool,
    off: bool,
}

impl Properties {
    pub(super) fn parts(&mut self, ui: &mut Ui, desk: &mut Desk, layer: &Layer, list: Rect, shown: &[Shown]) {
        scroll::down(ui, "parts", |ui| {
            let mut top = ui.cursor().top() + tokens::SPACE_1;
            let start = top;
            for section in Section::of(&layer.kind) {
                self.section(ui, desk, layer, (*section, row(list, top)), shown);
                top += tokens::CONTROL_SMALL;
            }
            for family in FAMILIES {
                let items = layer.items.of(family);
                if items.is_empty() {
                    continue;
                }
                if family == Family::Effect {
                    let line = row(list, top).with_max_y(top + tokens::SPACE_1 + tokens::HAIRLINE);
                    bottom_line(ui.painter(), line, tokens::BORDER_CONTROL);
                    top = line.bottom() + tokens::SPACE_1;
                }
                let places: Vec<_> =
                    (0..items.len()).map(|i| row(list, top + tokens::CONTROL_SMALL * i as f32)).collect();
                self.family(ui, desk, layer, (family, items), &places);
                top += tokens::CONTROL_SMALL * items.len() as f32;
            }
            let _ = ui.allocate_space(vec2(1.0, top - start + tokens::SPACE_4));
        });
    }

    fn section(&mut self, ui: &Ui, desk: &mut Desk, layer: &Layer, (section, rect): (Section, Rect), shown: &[Shown]) {
        let response = ui.interact(rect, ui.scope_id().with(("section", section.name(&layer.kind))), Sense::click());
        let icon = match section {
            Section::Transform => of_command("layer.reset_position"),
            Section::Own => of_layer(&layer.kind),
        };
        let on = shown.contains(&Shown::Layer(section));
        let color = ground(ui, rect, &response, &Look { icon: &icon, on, off: false });
        let words = rect.with_min_x(rect.left() + NAME);
        text(ui.painter(), words.left_center(), Align2::LEFT_CENTER, section.name(&layer.kind), Type::Label, color);
        if !response.clicked() {
            return;
        }
        if !keys::adds_to_pick(ui.ctx()) {
            desk.app.session.parts.clear();
            self.shown = vec![section];
        } else if on && shown.len() > 1 {
            self.shown.retain(|s| *s != section);
        } else if !on {
            self.shown.push(section);
        }
    }

    /// One list that is sorted among itself.
    fn family(&mut self, ui: &mut Ui, desk: &mut Desk, layer: &Layer, (family, items): (Family, &[Item]), at: &[Rect]) {
        let list = ui.scope_id().with(("sorted", layer.id, family));
        let order = reorder::run(ui, list, Along::Y, at);
        let picked: Vec<usize> =
            items.iter().enumerate().filter(|(_, i)| desk.app.session.parts.contains(&i.id)).map(|(n, _)| n).collect();
        let still = |n: &usize| !order.carried.contains(n);
        let last = order.carried.iter().copied();
        for n in (0..items.len()).filter(still).chain(last) {
            let (Some(item), Some(rect)) = (items.get(n), order.places.get(n)) else { continue };
            let response = self.part(ui, desk, (family, item), *rect);
            reorder::grab(list, &response, n, &picked);
        }
        if let Some(new) = order.dropped {
            let done = desk.app.sort_parts(Thing::Layer(layer.id), family, &new);
            desk.check(done);
        }
    }

    fn part(&mut self, ui: &mut Ui, desk: &mut Desk, (family, item): (Family, &Item), rect: Rect) -> Response {
        let id = ui.scope_id().with(("part", item.id));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let sign = of_part(family, item.kind.as_str());
        let on = desk.app.session.parts.contains(&item.id);
        let color = ground(ui, rect, &response, &Look { icon: &sign, on, off: !item.enabled });
        let mut right = rect.right() - tokens::SPACE_1;
        // The eye comes first in the way of the pointer, so a click on it does not pick the row.
        let hovered = ui.rect_contains_pointer(rect);
        if hovered || !item.enabled {
            let eye = Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), vec2(20.0, 20.0));
            let words = app_labels::text(if item.enabled { "effect_list.turn_off" } else { "effect_list.turn_on" });
            let button = Button::new(if item.enabled { "eye" } else { "eye_off" }).color(tokens::TEXT_MUTED);
            if tip(button.show(ui, id.with("eye"), eye), words, None).clicked() {
                let done = desk.app.switch_part(item.id);
                desk.check(done);
            }
            right = eye.left();
        }
        if let Some(mix) = mix(desk, item).filter(|m| *m < 100.0) {
            let words = format!("{mix:.0}%");
            let at = rect.right_center().x.min(right) - tokens::SPACE_1;
            text(
                ui.painter(),
                rect.with_max_x(at).right_center(),
                Align2::RIGHT_CENTER,
                &words,
                Type::Number,
                tokens::TEXT_MUTED,
            );
            right = at - width(ui.painter(), &words, Type::Number) - tokens::SPACE_1;
        }
        let words = rect.with_min_x(rect.left() + NAME).with_max_x(right);
        rename::name(ui, desk, Thing::Item(item.id), words, Type::Label, color);
        if response.clicked() {
            self.pick(ui, desk, item.id);
        }
        if let Some(at) = keys::menu_wanted(&response) {
            if !desk.app.session.parts.contains(&item.id) {
                self.pick(ui, desk, item.id);
            }
            menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
        }
        part_menu(ui, desk, id, family);
        response
    }

    /// The same part on every picked layer is picked with it, so what is done to one is done to all.
    fn pick(&mut self, ui: &Ui, desk: &mut Desk, id: ItemId) {
        let same = desk.app.same_part(id);
        let parts = &mut desk.app.session.parts;
        if !keys::adds_to_pick(ui.ctx()) {
            self.shown.clear();
            *parts = same.into_iter().collect();
        } else if parts.contains(&id) {
            parts.retain(|p| !same.contains(p));
        } else {
            parts.extend(same);
        }
    }
}

/// Where the names begin.
const NAME: f32 = 32.0;

fn row(list: Rect, top: f32) -> Rect {
    list.with_min_y(top).with_max_y(top + tokens::CONTROL_SMALL)
}

/// The ground and the icon of a row. Gives the colour of its name.
fn ground(ui: &Ui, rect: Rect, response: &Response, look: &Look<'_>) -> app_ui_kit::Color32 {
    let painter = ui.painter();
    let (ground, sign, color) = match (look.on, response.hovered()) {
        (true, _) => (Some(tokens::faded(tokens::ACCENT, tokens::TINT)), tokens::ACCENT, tokens::ACCENT),
        (_, true) => (Some(tokens::surface_raised()), tokens::TEXT, tokens::TEXT),
        _ => (None, tokens::TEXT_MUTED, tokens::TEXT),
    };
    if let Some(ground) = ground {
        painter.rect_filled(rect, tokens::SQUARE, ground);
    }
    let shade = |c| if look.off { tokens::faded(c, tokens::DISABLED) } else { c };
    icon(painter, look.icon, rect.left_center() + vec2(16.0, 0.0), tokens::ICON, shade(sign));
    shade(color)
}

fn mix(desk: &Desk, item: &Item) -> Option<f64> {
    let at = Address::new(Thing::Item(item.id), "amount");
    match desk.app.eval().value(&at, desk.app.now()?)? {
        Value::Number(n) => Some(n),
        _ => None,
    }
}

fn part_menu(ui: &Ui, desk: &mut Desk, id: Id, family: Family) {
    menu::show(ui.ctx(), id, |m| part_rows(desk, m, family));
}

/// What can be done with the picked parts, wherever they are shown.
pub fn part_rows(desk: &mut Desk, m: &mut menu::Menu<'_>, family: Family) {
    m.command(desk, "part.reset");
    m.line();
    m.command(desk, "effect_name.rename");
    m.command(desk, "part.duplicate");
    m.command(desk, "part.move_up");
    m.command(desk, "part.move_down");
    if family == Family::Shape {
        m.line();
        for id in ["trim", "repeat", "offset", "to_path", "close", "reverse"] {
            m.command(desk, &format!("shape.{id}"));
        }
    }
    m.line();
    m.command_row(desk, "part.delete", &Row { danger: true, ..Row::default() });
}
