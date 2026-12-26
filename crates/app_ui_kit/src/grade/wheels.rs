//! The wheels, two beside each other, each with its light under it.

use crate::fields::{Columns, Field, control, tall};
use crate::paint::text_in;
use crate::tokens::{self, Type};
use crate::{Desk, rows};
use app_project::schema::ParamSpec;
use app_project::{Address, ItemId, Thing};
use egui::{Align2, Rect, Ui, pos2, vec2};

/// The values, and what is written over each wheel.
const WHEELS: [(&str, &str, &str); 4] = [
    ("wheel_shadows", "wheel_shadows_light", "grade.shadows"),
    ("wheel_midtones", "wheel_midtones_light", "grade.midtones"),
    ("wheel_highlights", "wheel_highlights_light", "grade.highlights"),
    ("wheel_global", "wheel_global_light", "grade.global"),
];

pub(super) fn is_of_wheel(spec: &ParamSpec) -> bool {
    WHEELS.iter().any(|(tint, light, _)| *tint == spec.key || *light == spec.key)
}

pub(super) fn wheels(ui: &mut Ui, desk: &mut Desk, effect: ItemId, place: Rect) -> f32 {
    let wide = place.width() / 2.0;
    let mut top = place.top() + tokens::SPACE_1;
    for pair in WHEELS.chunks(2) {
        let mut under = top;
        for (i, (tint, light, name)) in pair.iter().enumerate() {
            let left = place.left() + wide * i as f32;
            let title = Rect::from_min_size(pos2(left, top), vec2(wide, tokens::CONTROL_TINY));
            let words = app_labels::text(name);
            text_in(ui.painter(), title, Align2::CENTER_CENTER, words, Type::Small, tokens::TEXT_MUTED);
            let [tint, light] = [tint, light].map(|key| Address::new(Thing::Item(effect), key));
            let project = desk.app.store.project();
            let specs = [&tint, &light].map(|at| project.spec(at).map(|s| s.into_owned()));
            let [Some(tint_spec), Some(light_spec)] = specs else { continue };
            let high = tall(ui, desk, &tint, &tint_spec, wide).unwrap_or(wide);
            let disc = Rect::from_min_size(pos2(left, top + tokens::CONTROL_TINY), vec2(wide, high));
            let id = ui.scope_id().with(("value", &tint));
            let field = Field { at: &tint, spec: &tint_spec, id, small: false };
            control(ui, desk, &field, disc, Columns { pair: None });
            let row = Rect::from_min_size(disc.left_bottom(), vec2(wide, tokens::PART_ROW));
            rows::alone(ui, desk, (&light, &light_spec), row);
            under = under.max(row.bottom());
        }
        top = under + tokens::SPACE_1;
    }
    top - place.top()
}
