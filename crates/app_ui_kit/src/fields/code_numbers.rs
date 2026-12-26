//! The numbers in code: each is dragged where it stands, and one with a name of its own (`var speed = 2`) also has a
//! row under the code, as other values have.

use crate::number_box::{Change, NumberBox};
use crate::paint::text_in;
use crate::text_input;
use crate::tokens::{self, Type};
use crate::{Desk, numbers};
use app_expr::CodeNumber;
use app_project::Address;
use app_project::schema::ParamSpec;
use egui::text::CCursor;
use egui::{Align2, Context, CursorIcon, Id, Rect, Sense, Ui, pos2, vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A row with one.
const ROW: f32 = 28.0;

type All = Arc<Vec<CodeNumber>>;

/// Reading code takes a while, so what was found is kept while the code is on screen.
#[derive(Clone, Default)]
struct Known(Arc<Mutex<HashMap<String, All>>>);

const MOST_KNOWN: usize = 200;

fn numbers_in(ctx: &Context, code: &str) -> All {
    let known = ctx.data_mut(|d| d.get_temp_mut_or_default::<Known>(Id::unique("numbers_in_code")).clone());
    let Ok(mut known) = known.0.lock() else { return All::default() };
    if let Some(all) = known.get(code) {
        return Arc::clone(all);
    }
    if known.len() >= MOST_KNOWN {
        known.clear();
    }
    let all = All::new(app_expr::numbers(code));
    known.insert(code.to_owned(), Arc::clone(&all));
    all
}

/// How it is dragged: as fine as he wrote it, and small numbers a little finer.
fn spec(number: &CodeNumber) -> ParamSpec {
    let spec = ParamSpec::number("number", 0.0).not_keyable();
    if number.is_place {
        return spec.at_least(0.0).feel(0.05, 1.0, 0);
    }
    let decimals = if number.value.abs() < 10.0 { number.decimals.max(1) } else { number.decimals };
    let drag = if decimals == 0 { 0.5 } else { 0.5 * 10f64.powi(-i32::from(decimals)) };
    spec.feel(drag, 1.0, decimals)
}

fn box_of<'a>(number: &CodeNumber, spec: &'a ParamSpec) -> NumberBox<'a> {
    NumberBox { shown: number.value, spec, unit: "", slider: false, read: None, ink: None }
}

/// The code when he does not write in it, with its numbers to take hold of. `true` = he clicked on one.
pub(super) fn at_rest(ui: &Ui, desk: &mut Desk, at: &Address, (field, id): (Rect, Id), code: &str, on: bool) -> bool {
    // Empty lines before it are not what he wants to see.
    let shown = code.trim_start();
    let skipped = code.chars().count() - shown.chars().count();
    let (galley, origin) = text_input::code_at_rest(ui, field, shown, on);
    let seen: usize = galley.rows.first().map_or(0, |r| r.char_count_excluding_newline().into());
    // The last letter is then the sign for more.
    let seen = if galley.elided { seen.saturating_sub(1) } else { seen };
    if desk.app.is_locked(at.owner) || desk.pulling {
        return false;
    }
    let over = ui.rect_contains_pointer(field) && !crate::menu::any_open(ui.ctx());
    let mut clicked = false;
    for (i, number) in numbers_in(ui.ctx(), code).iter().enumerate() {
        if number.letters.start < skipped || number.letters.end - skipped > seen {
            continue;
        }
        let [start, end] = [number.letters.start - skipped, number.letters.end - skipped]
            .map(|n| galley.pos_from_cursor(CCursor::new(n)));
        let line = start.with_max_x(end.left());
        let place = line.translate(origin.to_vec2()).expand2(vec2(1.0, 0.0)).intersect(field);
        if !place.is_positive() {
            continue;
        }
        let response = ui.interact(place, id.with(("number", i)), Sense::click_and_drag());
        let response = response.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
        let held = response.hovered() || response.dragged();
        if over || held {
            let line = Rect::from_min_max(pos2(place.left() + 1.0, place.bottom() - 1.0), place.max - vec2(1.0, 0.0));
            let color = if held { tokens::accent() } else { tokens::faded(tokens::accent(), tokens::DISABLED) };
            ui.painter().rect_filled(line, tokens::SQUARE, color);
        }
        let spec = spec(number);
        let change = box_of(number, &spec).scrub(ui, &response, None);
        took(ui.ctx(), desk, at, code, (i, id), change);
        clicked |= response.clicked();
    }
    clicked
}

fn named(all: &All) -> impl Iterator<Item = (usize, &CodeNumber, &str)> {
    all.iter().enumerate().filter_map(|(i, n)| Some((i, n, n.name.as_deref()?)))
}

/// How high the rows under the code are.
pub(super) fn height(ctx: &Context, code: &str) -> f32 {
    named(&numbers_in(ctx, code)).count() as f32 * ROW
}

/// The numbers with a name, from the top of `place` down.
pub(super) fn rows(ui: &mut Ui, desk: &mut Desk, at: &Address, (place, id): (Rect, Id), code: &str) {
    for (row, (i, number, name)) in named(&numbers_in(ui.ctx(), code)).enumerate() {
        let top = place.top() + row as f32 * ROW;
        let row = Rect::from_min_max(pos2(place.left(), top), pos2(place.right(), top + ROW)).shrink2(vec2(0.0, 1.5));
        let (spec, id) = (spec(number), id.with(("named", name)));
        let wide = (row.width() / 2.0).min(tokens::FIELD_WIDTH);
        let field = row.with_min_x(row.right() - wide);
        let label = row.with_max_x(field.left() - tokens::SPACE_2);
        text_in(ui.painter(), label, Align2::LEFT_CENTER, name, Type::Label, tokens::TEXT_MUTED);
        let locked = desk.app.is_locked(at.owner);
        let (response, change) = box_of(number, &spec)
            .show(ui, id, field, |hover, plain| if hover && !locked { tokens::surface_overlay() } else { plain });
        // By its name too, as every number.
        let by_name = ui.interact(label, id.with("name"), Sense::drag());
        let by_name = by_name.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
        let pulled = box_of(number, &spec).scrub(ui, &by_name, None);
        let change = if change == Change::Nothing && response.is_some() { pulled } else { change };
        if !locked {
            took(ui.ctx(), desk, at, code, (i, id), change);
        }
    }
}

/// The code as it was when he took hold.
#[derive(Clone)]
struct Before(String);

fn took(ctx: &Context, desk: &mut Desk, at: &Address, code: &str, (i, id): (usize, Id), change: Change) {
    let slot = id.with(("before", i));
    let with = |code: &str, to: &dyn Fn(f64) -> f64| {
        let all = numbers_in(ctx, code);
        let number = all.get(i)?;
        let written = numbers::shown(to(number.value), spec(number).decimals);
        Some(app_expr::with_number(code, number, &written))
    };
    let done = match change {
        Change::Nothing | Change::Code(_) => return,
        Change::Dragged(by) => {
            let before = ctx.data_mut(|d| d.get_temp_mut_or_insert_with(slot, || Before(code.to_owned())).clone());
            let Some(new) = with(&before.0, &|was| was + by) else { return };
            desk.app.drag_code(at, &new)
        }
        Change::LetGo | Change::Cancelled => {
            ctx.data_mut(|d| d.remove::<Before>(slot));
            match desk.app.store.is_dragging() {
                false => Ok(()),
                true if change == Change::LetGo => desk.app.store.end_drag(),
                true => desk.app.store.cancel_drag(),
            }
        }
        Change::Typed(number) => {
            let Some(new) = with(code, &|_| number) else { return };
            desk.app.write_code(at, &new)
        }
        Change::Nonsense => {
            desk.say("message.not_a_number");
            Ok(())
        }
    };
    desk.check(done);
}
