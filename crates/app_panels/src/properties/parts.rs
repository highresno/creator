//! What the layer has: its own sections, its shapes and animators, and under a line its effects in the order they are
//! drawn. Dragging a row changes the order.

use super::{Properties, Section, Shown, mask};
use app_commands::DrawnKind;
use app_project::{Address, Family, Item, ItemId, Layer, Thing, Value};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::icons::{icon, of_command, of_item, of_layer};
use app_ui_kit::menu::{self, Row};
use app_ui_kit::paint::{bottom_line, solo_frame, text, width};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Id, Rect, Response, Sense, Ui, fields, keys, rename, scroll, vec2};

const FAMILIES: [Family; 3] = [Family::Shape, Family::Animator, Family::Effect];

/// How a row looks.
struct Look<'a> {
    icon: &'a str,
    lit: Lit,
    off: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Lit {
    No,
    /// Something in the row is picked, not the row itself.
    Ground,
    All,
}

impl Lit {
    fn of(on: bool) -> Self {
        if on { Self::All } else { Self::No }
    }
}

impl Properties {
    pub(super) fn parts(&mut self, ui: &mut Ui, desk: &mut Desk, layer: &Layer, list: Rect, shown: &[Shown]) {
        scroll::down(ui, "parts", |ui| {
            let mut top = ui.cursor().top() + tokens::SPACE_1;
            let (start, mut picked) = (top, None);
            for section in Section::of(desk, layer) {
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
                self.family(ui, desk, Thing::Layer(layer.id), (family, items), &places);
                let is_picked = |i: &Item| desk.app.session.parts.contains(&i.id);
                picked = picked.or(items.iter().position(is_picked).and_then(|n| places.get(n).copied()));
                top += tokens::CONTROL_SMALL * items.len() as f32;
            }
            self.bring_into_view(ui, start - tokens::SPACE_1, picked);
            let _ = ui.allocate_space(vec2(1.0, top - start + tokens::SPACE_4));
        });
    }

    fn section(&mut self, ui: &Ui, desk: &mut Desk, layer: &Layer, (section, rect): (Section, Rect), shown: &[Shown]) {
        let response = ui.interact(rect, ui.scope_id().with(("section", section.name(&layer.kind))), Sense::click());
        let icon = match section {
            Section::Transform => of_command("layer.reset_position"),
            Section::Own => of_layer(&layer.kind),
            Section::Exposed => of_command("value.expose"),
        };
        let on = shown.contains(&Shown::Layer(section));
        let color = ground(ui, rect, &response, &Look { icon: &icon, lit: Lit::of(on), off: false });
        let words = rect.with_min_x(rect.left() + NAME);
        text(ui.painter(), words.left_center(), Align2::LEFT_CENTER, section.name(&layer.kind), Type::Label, color);
        if !response.clicked() {
            return;
        }
        if !keys::adds_to_pick(ui.ctx()) {
            desk.app.pick_effects([]);
            self.shown = vec![section];
        } else if on && shown.len() > 1 {
            self.shown.retain(|s| *s != section);
        } else if !on {
            self.shown.push(section);
        }
    }

    /// One list that is sorted among itself.
    pub(super) fn family(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        holder: Thing,
        (family, items): (Family, &[Item]),
        at: &[Rect],
    ) {
        let list = ui.scope_id().with(("sorted", holder, family));
        let order = reorder::run(ui, list, Along::Y, at);
        let picked: Vec<usize> =
            items.iter().enumerate().filter(|(_, i)| desk.app.session.parts.contains(&i.id)).map(|(n, _)| n).collect();
        let still = |n: &usize| !order.carried.contains(n);
        let last = order.carried.iter().copied();
        for n in (0..items.len()).filter(still).chain(last) {
            let (Some(item), Some(rect)) = (items.get(n), order.places.get(n)) else { continue };
            let response = self.part(ui, desk, holder, (family, item), *rect);
            reorder::grab(list, &response, n, &picked);
        }
        if let Some(new) = order.dropped {
            let done = desk.app.sort_parts(holder, family, &new);
            desk.check(done);
        }
    }

    fn part(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        holder: Thing,
        (family, item): (Family, &Item),
        rect: Rect,
    ) -> Response {
        let id = ui.scope_id().with(("part", item.id));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let sign = of_item(desk.app.store.project(), family, item);
        let on = desk.app.session.parts.contains(&item.id);
        // The picture of its mask is lit instead when that is what he works on.
        let is_beside = on && item.kind.as_str() != DrawnKind::Mask.effect() && desk.app.is_at_mask(item.id);
        let look = if is_beside { Lit::Ground } else { Lit::of(on) };
        let color = ground(ui, rect, &response, &Look { icon: &sign, lit: look, off: !item.enabled });
        if desk.app.session.solo_parts.contains(&item.id) {
            solo_frame(ui.painter(), rect);
        }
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
        // The padlock is always there, so it keeps its place beside that of the eye.
        let lock = Rect::from_center_size(rect.right_center() - vec2(36.0, 0.0), vec2(20.0, 20.0));
        if family == Family::Effect && crate::cutouts::padlock(ui, desk, item.id, lock) {
            right = lock.left();
        }
        // It stands where a cutout has its padlock.
        if family == Family::Effect && fields::mask_slot(ui, desk, item.id, lock.expand(2.0)) {
            right = lock.left() - tokens::SPACE_1;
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
        let in_mask = matches!(holder, Thing::Mask(_));
        if in_mask {
            // However long its word is, there is something of the name to press.
            let least = rect.left() + NAME + tokens::RENAME_LEAST;
            right = mask::mode(ui, desk, item.id, rect.with_min_x(least).with_max_x(right - tokens::SPACE_1));
        }
        let words = rect.with_min_x(rect.left() + NAME).with_max_x(right);
        rename::name(ui, desk, Thing::Item(item.id), words, Type::Label, color);
        if response.clicked() {
            self.pick(ui, desk, holder, item.id);
        }
        if let Some(at) = keys::menu_wanted(&response) {
            if !desk.app.session.parts.contains(&item.id) {
                self.pick(ui, desk, holder, item.id);
            }
            menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
        }
        part_menu(ui, desk, id, if in_mask { mask::MENU } else { menu_on(family) });
        response
    }

    /// The same part on every picked layer is picked with it, so what is done to one is done to all.
    fn pick(&mut self, ui: &Ui, desk: &mut Desk, holder: Thing, id: ItemId) {
        if matches!(holder, Thing::Mask(_)) {
            // The effect stays picked: it is what shows the mask.
            return desk.app.pick_shape(holder, id, keys::adds_to_pick(ui.ctx()));
        }
        let same = desk.app.same_part(id);
        if !keys::adds_to_pick(ui.ctx()) {
            self.shown.clear();
            return desk.app.pick_effects(same);
        }
        desk.app.session.at_mask.retain(|p| !same.contains(p));
        let parts = &mut desk.app.session.parts;
        if parts.contains(&id) {
            parts.retain(|p| !same.contains(p));
        } else {
            parts.extend(same);
        }
    }
}

/// Where the names begin.
const NAME: f32 = 32.0;

pub(super) fn row(list: Rect, top: f32) -> Rect {
    list.with_min_y(top).with_max_y(top + tokens::CONTROL_SMALL)
}

/// The ground and the icon of a row. Gives the colour of its name.
fn ground(ui: &Ui, rect: Rect, response: &Response, look: &Look<'_>) -> app_ui_kit::Color32 {
    let painter = ui.painter();
    let tint = || Some(tokens::faded(tokens::accent(), tokens::TINT));
    let (ground, sign, color) = match (look.lit, response.hovered()) {
        (Lit::All, _) => (tint(), tokens::accent(), tokens::accent()),
        (Lit::Ground, _) => (tint(), tokens::TEXT_MUTED, tokens::TEXT),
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

/// Groups of commands with a line between them. What takes the part away comes last.
fn menu_on(family: Family) -> &'static [&'static [&'static str]] {
    match family {
        Family::Shape => SHAPE_MENU,
        Family::Effect => EFFECT_MENU,
        _ => MENU,
    }
}

const MENU: &[&[&str]] = &[&["part.reset"], NAME_AND_PLACE, &["part.delete"]];
const EFFECT_MENU: &[&[&str]] = &[&["part.reset"], &["part.copy", "part.paste"], NAME_AND_PLACE, &["part.delete"]];
const SHAPE_MENU: &[&[&str]] = &[&["part.reset"], NAME_AND_PLACE, mask::ON_SHAPES, &["part.delete"]];
const NAME_AND_PLACE: &[&str] = &["effect_name.rename", "part.duplicate", "part.move_up", "part.move_down"];

fn part_menu(ui: &Ui, desk: &mut Desk, id: Id, groups: &[&[&str]]) {
    menu::show(ui.ctx(), id, |m| groups_of(desk, m, groups));
}

/// What can be done with the picked parts, wherever they are shown.
pub fn part_rows(desk: &mut Desk, m: &mut menu::Menu<'_>, family: Family) {
    groups_of(desk, m, menu_on(family));
}

fn groups_of(desk: &mut Desk, m: &mut menu::Menu<'_>, groups: &[&[&str]]) {
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            m.line();
        }
        for id in *group {
            m.command_row(desk, id, &Row { danger: i + 1 == groups.len(), ..Row::default() });
        }
    }
}
