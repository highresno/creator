//! The comp itself, when no layer is picked.

use app_commands::frame_rates;
use app_project::schema::ParamSpec;
use app_project::{Comp, Thing};
use app_ui_kit::buttons::dropdown;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::paint::{bottom_line, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Rect, Ui, pos2, rename, vec2};
use std::sync::Arc;

/// Smaller or larger than this no picture can be made.
fn side() -> ParamSpec {
    ParamSpec::number("comp_size", 1920.0).range(16.0, 16384.0).feel(1.0, 10.0, 0).not_keyable()
}

pub fn settings(ui: &mut Ui, desk: &mut Desk, body: Rect) {
    let Some(comp) = desk.app.comp().map(Arc::clone) else { return };
    let place = body.shrink2(vec2(tokens::SPACE_2, 0.0));
    let head = place.with_max_y(place.top() + tokens::TOP_BAR).with_min_x(place.left() + tokens::SPACE_3);
    rename::name(ui, desk, Thing::Comp(comp.id), head, Type::MenuStrong, tokens::TEXT);
    let row = |i: f32| {
        let top = head.bottom() + tokens::TILE * i;
        Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tokens::TILE))
    };
    size(ui, desk, &comp, row(0.0));
    rate(ui, desk, &comp, row(1.0));
}

/// The name of a row. Gives the room to the right of it.
fn label(ui: &Ui, row: Rect, key: &str) -> Rect {
    bottom_line(ui.painter(), row, tokens::border());
    let inside = Rect::from_min_max(row.min + vec2(tokens::SPACE_3, 1.5), row.max - vec2(tokens::SPACE_2, 2.5));
    let words = app_labels::text(key);
    text(ui.painter(), inside.left_center(), Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
    inside
}

fn size(ui: &mut Ui, desk: &mut Desk, comp: &Comp, row: Rect) {
    let inside = label(ui, row, "param.comp_size");
    let (spec, wide) = (side(), tokens::FIELD_WIDTH);
    let id = ui.scope_id().with(("comp_size", comp.id));
    let right = inside.with_min_x(inside.right() - wide);
    let between = right.left() - tokens::SPACE_4;
    let left = Rect::from_min_max(pos2(between - wide, inside.top()), pos2(between, inside.bottom()));
    let sign = pos2((between + right.left()) / 2.0, inside.center().y);
    text(ui.painter(), sign, Align2::CENTER_CENTER, "\u{d7}", Type::Number, tokens::TEXT_MUTED);
    for (axis, rect) in [left, right].into_iter().enumerate() {
        let shown = comp.size.get(axis).copied().map_or(0.0, f64::from);
        let ground = |hover: bool, plain: Color32| if hover { tokens::surface_overlay() } else { plain };
        let (_, change) = NumberBox { shown, spec: &spec, unit: "", slider: false, read: None, quiet: false }.show(
            ui,
            id.with(axis),
            rect,
            ground,
        );
        let done = match change {
            Change::Nothing | Change::Code(_) => Ok(()),
            Change::Dragged(by) => desk.app.drag_comp_size(comp.id, axis, by),
            Change::LetGo if desk.app.store.is_dragging() => desk.app.store.end_drag(),
            Change::Cancelled if desk.app.store.is_dragging() => desk.app.store.cancel_drag(),
            Change::LetGo | Change::Cancelled => Ok(()),
            Change::Typed(to) => desk.app.set_comp_size(comp.id, axis, to),
            Change::Nonsense => {
                desk.say("message.not_a_number");
                Ok(())
            }
        };
        desk.check(done);
    }
}

fn rate(ui: &Ui, desk: &mut Desk, comp: &Comp, row: Rect) {
    let inside = label(ui, row, "param.fps");
    let id = ui.scope_id().with(("comp_fps", comp.id));
    let name = |per_second: f64| format!("{per_second:.3}").trim_end_matches('0').trim_end_matches('.').to_owned();
    let button = inside.with_min_x(inside.right() - tokens::FIELD_WIDTH - tokens::ICON);
    if dropdown(ui, id, button, &name(comp.fps.per_second())).clicked() {
        menu::open(ui.ctx(), id, button.left_bottom() + vec2(0.0, tokens::SPACE_1), button.width());
    }
    menu::show(ui.ctx(), id, |m| {
        for fps in frame_rates() {
            let words = name(fps.per_second());
            let row = Row { words: &words, current: fps == comp.fps, to_the_right: true, code: true, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                let done = desk.app.set_frame_rate(comp.id, fps);
                desk.check(done);
            }
        }
    });
}
