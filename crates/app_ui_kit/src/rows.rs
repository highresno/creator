//! Rows of values: a name to the left, its field to the right. The names of a block share one column.

use crate::fields::{Columns, Field, code, control, font_style, tall};
use crate::paint::{bottom_line, text_in, width};
use crate::tokens::{self, Type};
use crate::{Desk, menu};
use app_project::schema::{Control, ParamSpec, Unit};
use app_project::{Address, Family, ParamKey, Thing};
use egui::{Align2, Rect, Ui, pos2, vec2};

/// Every value of one thing, in the order its description has. Gives the height it took.
pub fn block(ui: &mut Ui, desk: &mut Desk, owner: Thing, place: Rect) -> f32 {
    let high = if matches!(owner, Thing::Item(_)) { tokens::PART_ROW } else { tokens::TILE };
    some(ui, desk, (owner, high), place, |_| true)
}

/// Only those that are `wanted`: the letters of a text apart from where it stands. `high` = how high a row is.
pub fn some(
    ui: &mut Ui,
    desk: &mut Desk,
    (owner, high): (Thing, f32),
    place: Rect,
    wanted: impl Fn(&ParamSpec) -> bool,
) -> f32 {
    let mut specs = desk.app.store.project().rows(owner);
    specs.retain(|s| wanted(s));
    let pairs = specs.iter().any(|s| {
        s.control() == Control::NumberPair || (s.unit == Unit::Degrees && s.control() == Control::NumberField)
    });
    let columns = Columns::of(place.width(), pairs);
    let names = specs.iter().filter(|s| tall(ui, desk, &address(owner, s), s, place.width()).is_none());
    let names = names.map(|s| width(ui.painter(), &name_of(s), Type::Label)).fold(0.0, f32::max);
    let names = names.min(place.width() / 2.0 + tokens::SPACE_1);
    let is_effect = is_effect(desk, owner);
    let mut top = place.top();
    for (i, spec) in specs.iter().enumerate() {
        if is_effect && spec.key == OUTPUT && i > 0 {
            top += output_heading(ui, place, top);
        }
        if spec.apart && i > 0 {
            top += tokens::APART;
        }
        let at = address(owner, spec);
        let tall = tall(ui, desk, &at, spec, place.width());
        let row = Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tall.unwrap_or(high)));
        let under = code::height(ui, desk, &at, place.width());
        let whole = row.with_max_y(row.bottom() + under);
        if ui.is_rect_visible(whole) {
            if tall.is_some() {
                let id = ui.scope_id().with(("value", &at));
                control(ui, desk, &Field { at: &at, spec, id, small: false }, row, columns);
            } else {
                value_row(ui, desk, (&at, spec), row, (names, columns));
            }
            if under > 0.0 {
                code::line(ui, desk, &at, whole.with_min_y(row.bottom()));
            }
            if i + 1 < specs.len() {
                bottom_line(ui.painter(), whole, tokens::BORDER);
            }
        }
        top = whole.bottom();
        if spec.control() == Control::Font {
            let row = row.translate(vec2(0.0, top - row.top()));
            let (id, inside) = (ui.scope_id().with(("font_style", &at)), insides(row));
            let words = app_labels::text("font.style");
            font_style(ui, desk, &at, id, after_name(ui, inside, words));
            text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
            bottom_line(ui.painter(), row, tokens::BORDER);
            top = row.bottom();
        }
    }
    top - place.top()
}

/// The first of the values every effect has after its own.
const OUTPUT: &str = "blend";

fn address(owner: Thing, spec: &ParamSpec) -> Address {
    Address { owner, param: ParamKey::new(&spec.key) }
}

fn is_effect(desk: &Desk, owner: Thing) -> bool {
    let project = desk.app.store.project();
    let Thing::Item(id) = owner else { return false };
    project.holder(id).and_then(|h| project.items(h)?.get(id)).is_some_and(|(family, _)| family == Family::Effect)
}

fn output_heading(ui: &Ui, place: Rect, top: f32) -> f32 {
    let row = Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tokens::PART_HEADING));
    let words = row.with_min_x(row.left() + tokens::CONTROL);
    text_in(
        ui.painter(),
        words,
        Align2::LEFT_CENTER,
        app_labels::text("section.output"),
        Type::Label,
        tokens::TEXT_MUTED,
    );
    row.height()
}

fn insides(row: Rect) -> Rect {
    let least = row.min + vec2(tokens::SPACE_3, 1.5);
    Rect::from_min_max(least, row.max - vec2(tokens::SPACE_2, tokens::HAIRLINE + 1.5))
}

fn after_name(ui: &Ui, inside: Rect, name: &str) -> Rect {
    inside.with_min_x(inside.left() + width(ui.painter(), name, Type::Label) + tokens::SPACE_2)
}

fn value_row(
    ui: &mut Ui,
    desk: &mut Desk,
    (at, spec): (&Address, &ParamSpec),
    row: Rect,
    (names, columns): (f32, Columns),
) {
    let inside = insides(row);
    let wide = columns.width().unwrap_or(inside.width() - names - tokens::SPACE_2);
    let name = name_of(spec);
    let field = match spec.control() {
        Control::Slider | Control::NumberField | Control::NumberPair => inside.with_min_x(inside.right() - wide),
        // These may use all the room their name leaves free.
        _ => after_name(ui, inside, &name),
    };
    let label = inside.with_max_x(field.left() - tokens::SPACE_2);
    // Over the name it is the whole value, not one of its numbers.
    if ui.rect_contains_pointer(label) && !menu::any_open(ui.ctx()) {
        desk.app.session.pointed.value = Some(at.clone());
        desk.app.session.pointed.component = None;
    }
    let id = ui.scope_id().with(("value", at));
    control(ui, desk, &Field { at, spec, id, small: false }, field, columns);
    text_in(ui.painter(), label, Align2::LEFT_CENTER, &name, Type::Label, tokens::TEXT_MUTED);
}

/// A row of its own that is not a value of the project: its name to the left, on a lighter ground. Gives the room for
/// what stands to the right.
pub fn plain(ui: &Ui, row: Rect, name: &str) -> Rect {
    ui.painter().rect_filled(row, tokens::SQUARE, tokens::SURFACE_RAISED);
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let name = text_in(ui.painter(), inside, Align2::LEFT_CENTER, name, Type::Label, tokens::TEXT_MUTED);
    inside.with_min_x(name.right() + tokens::SPACE_2)
}

/// What a value is called.
pub fn name_of(spec: &ParamSpec) -> String {
    match &spec.name {
        Some(name) => app_labels::name(name, None),
        None => app_labels::text(&format!("param.{}", spec.key)).to_owned(),
    }
}
