//! Rows of values: a name to the left, its field to the right. The names of a block share one column.

use crate::Desk;
use crate::fields::{Columns, Field, control};
use crate::paint::{bottom_line, text_in, width};
use crate::tokens::{self, Type};
use app_project::schema::{Control, ParamSpec, Unit};
use app_project::{Address, ParamKey, Thing};
use egui::{Align2, Rect, Ui, vec2};

/// Every value of one thing, in the order its description has. Gives the height it took.
pub fn block(ui: &mut Ui, desk: &mut Desk, owner: Thing, place: Rect) -> f32 {
    let specs = desk.app.store.project().rows(owner);
    let pairs = specs.iter().any(|s| {
        s.control() == Control::NumberPair || (s.unit == Unit::Degrees && s.control() == Control::NumberField)
    });
    let columns = Columns::of(place.width(), pairs);
    let names = specs.iter().map(|s| width(ui.painter(), &name_of(s), Type::Label)).fold(0.0, f32::max);
    let names = names.min(place.width() / 2.0 + tokens::SPACE_1);
    for (i, spec) in specs.iter().enumerate() {
        let top = place.top() + tokens::TILE * i as f32;
        let row = Rect::from_min_size(egui::pos2(place.left(), top), vec2(place.width(), tokens::TILE));
        if ui.is_rect_visible(row) {
            value_row(ui, desk, (owner, spec), row, (names, columns));
            if i + 1 < specs.len() {
                bottom_line(ui.painter(), row, tokens::BORDER);
            }
        }
    }
    tokens::TILE * specs.len() as f32
}

fn value_row(
    ui: &mut Ui,
    desk: &mut Desk,
    (owner, spec): (Thing, &ParamSpec),
    row: Rect,
    (names, columns): (f32, Columns),
) {
    let at = Address { owner, param: ParamKey::new(&spec.key) };
    let inside = Rect::from_min_max(
        row.min + vec2(tokens::SPACE_3, 1.5),
        row.max - vec2(tokens::SPACE_2, tokens::HAIRLINE + 1.5),
    );
    let wide = columns.width().unwrap_or(inside.width() - names - tokens::SPACE_2);
    let field = match spec.control() {
        // These may use all the room their name leaves free.
        Control::Dropdown | Control::Switch | Control::Color => {
            let name = width(ui.painter(), &name_of(spec), Type::Label);
            inside.with_min_x(inside.left() + name + tokens::SPACE_2)
        }
        _ => inside.with_min_x(inside.right() - wide),
    };
    let id = ui.scope_id().with(("value", &at));
    control(ui, desk, &Field { at: &at, spec, id }, field, columns);
    let name = inside.with_max_x(field.left() - tokens::SPACE_2);
    text_in(ui.painter(), name, Align2::LEFT_CENTER, &name_of(spec), Type::Label, tokens::TEXT_MUTED);
}

/// What a value is called.
pub fn name_of(spec: &ParamSpec) -> String {
    match &spec.name {
        Some(name) => app_labels::name(name, None),
        None => app_labels::text(&format!("param.{}", spec.key)).to_owned(),
    }
}
