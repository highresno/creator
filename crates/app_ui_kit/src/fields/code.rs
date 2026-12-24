//! The code of a value: a line under its row, or a box by the pointer where there is no room for one. It works while
//! he types; Enter keeps it, Shift+Enter gives a new line, Esc takes it back.

use super::now;
use crate::board::on_screen;
use crate::buttons::tip;
use crate::menu::{self, Menu, Pointed, Row};
use crate::paint::{frame, text};
use crate::text_input::{self, CodeKeys};
use crate::tokens::{self, Type};
use crate::whip::whip;
use crate::{Desk, keys};
use app_project::{Address, Family, Thing};
use egui::{Align2, Area, Context, CursorIcon, Frame, Id, Order, Pos2, Rect, Sense, Ui, pos2, vec2};

#[derive(Debug, Clone)]
struct Editing {
    at: Address,
    typed: String,
    /// The letter the caret is before.
    caret: usize,
    /// Where a box goes when no row shows it.
    beside: Pos2,
    /// The picture in which a row last showed it.
    shown: u64,
    /// Which of the words that fit is lit.
    lit: usize,
    /// He sent the list of words away. It is back when he writes on.
    quiet: bool,
    new: bool,
}

fn slot() -> Id {
    Id::unique("the_code_he_writes")
}

fn editing(ctx: &Context) -> Option<Editing> {
    ctx.data(|d| d.get_temp::<Editing>(slot()))
}

fn keep(ctx: &Context, now: Editing) {
    ctx.data_mut(|d| d.insert_temp(slot(), now));
}

/// Opens the code of a value, with something he has already typed.
pub fn open(ctx: &Context, desk: &mut Desk, at: &Address, typed: &str) {
    let project = desk.app.store.project();
    let before = project.prop(at).and_then(|p| p.expression.as_ref()).map(|e| app_expr::shown(project, e));
    if !typed.is_empty() {
        let done = desk.app.drag_code(at, typed);
        desk.check(done);
    }
    let typed = if typed.is_empty() { before.unwrap_or_default() } else { typed.to_owned() };
    let beside = ctx.pointer_latest_pos().unwrap_or_default();
    let caret = typed.chars().count();
    let shown = ctx.cumulative_frame_nr();
    keep(ctx, Editing { at: at.clone(), typed, caret, beside, shown, lit: 0, quiet: false, new: true });
    ctx.request_repaint();
}

/// How high the line under a row is now, 0 when the value has no code and he writes none.
pub fn height(ui: &Ui, desk: &Desk, at: &Address, wide: f32) -> f32 {
    let Some(words) = words_of(ui.ctx(), desk, at) else { return 0.0 };
    let place = Rect::from_min_size(Pos2::ZERO, vec2(wide, tokens::CONTROL));
    let fault = if fault(desk, at).is_some() { LINE } else { 0.0 };
    box_height(ui, &words, code_box(place).width()) + fault + tokens::SPACE_1
}

const LINE: f32 = 16.0;
const TALLEST: f32 = 104.0;

fn words_of(ctx: &Context, desk: &Desk, at: &Address) -> Option<String> {
    if let Some(now) = editing(ctx).filter(|e| e.at == *at) {
        return Some(now.typed);
    }
    let project = desk.app.store.project();
    project.prop(at)?.expression.as_ref().map(|e| app_expr::shown(project, e))
}

fn box_height(ui: &Ui, words: &str, wide: f32) -> f32 {
    let inside = wide - 2.0 * tokens::SPACE_2;
    let galley = ui.painter().layout(words.to_owned(), Type::Number.font(), tokens::TEXT, inside);
    (galley.size().y + 2.0 * tokens::SPACE_1).clamp(tokens::CONTROL, TALLEST)
}

/// What is wrong with it now, in words.
fn fault(desk: &Desk, at: &Address) -> Option<String> {
    desk.app.eval().fault(at, desk.app.now()?).map(|f| app_expr::fault_text(&f))
}

fn code_box(place: Rect) -> Rect {
    let left = place.left() + tokens::SPACE_3 + 18.0 + tokens::SPACE_1;
    let right = place.right() - tokens::SPACE_2 - tokens::ICON - tokens::SPACE_1;
    Rect::from_min_max(pos2(left, place.top()), pos2(right.max(left), place.bottom()))
}

/// Draws the line in `place`, which is as high as [`height`] said.
pub fn line(ui: &mut Ui, desk: &mut Desk, at: &Address, place: Rect) {
    let Some(words) = words_of(ui.ctx(), desk, at) else { return };
    let id = ui.scope_id().with(("code", at));
    let on = desk.app.store.project().prop(at).and_then(|p| p.expression.as_ref()).is_none_or(|e| e.enabled);
    let fault = fault(desk, at).filter(|_| on);
    let field = code_box(place);
    let field = field.with_max_y(field.top() + box_height(ui, &words, field.width()));
    sign(ui, desk, at, id, field, on);
    if let Some(pointed) = whip(ui, desk, id.with("whip"), beside(field), ("whip", app_labels::text("code.pick")))
        && let Some(to) = &pointed.value
    {
        read(ui.ctx(), desk, at, to, pointed.component);
    }
    let edge = if fault.is_some() { tokens::DANGER } else { tokens::ACCENT };
    match editing(ui.ctx()).filter(|e| e.at == *at) {
        Some(now) => write(ui, desk, now, field, id, edge),
        None => {
            let response = ui.interact(field, id, Sense::click()).on_hover_cursor(CursorIcon::Text);
            ui.painter().rect_filled(field, tokens::RADIUS, tokens::surface());
            if fault.is_some() || response.hovered() {
                let edge = if fault.is_some() { tokens::DANGER } else { tokens::BORDER_CONTROL };
                frame(ui.painter(), field, tokens::RADIUS, edge);
            }
            text_input::code_at_rest(ui, field, &words, on);
            if response.clicked() {
                open(ui.ctx(), desk, at, "");
            }
        }
    }
    if let Some(fault) = fault {
        let under = Rect::from_min_size(field.left_bottom(), vec2(field.width(), LINE));
        crate::paint::text_in(ui.painter(), under, Align2::LEFT_CENTER, &fault, Type::Small, tokens::DANGER);
    }
}

fn beside(field: Rect) -> Rect {
    Rect::from_min_size(field.right_top() + vec2(tokens::SPACE_1, 0.0), vec2(tokens::ICON, tokens::CONTROL))
}

/// The `=` before it turns it on and off.
fn sign(ui: &Ui, desk: &mut Desk, at: &Address, id: Id, field: Rect, on: bool) {
    let rect = Rect::from_min_size(field.min - vec2(18.0 + tokens::SPACE_1, 0.0), vec2(18.0, tokens::CONTROL));
    let words = if on { "code.turn_off" } else { "code.turn_on" };
    let response = tip(ui.interact(rect, id.with("sign"), Sense::click()), app_labels::text(words), None);
    if response.hovered() {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
    }
    let color = if on { tokens::ACCENT } else { tokens::TEXT_MUTED };
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, "=", Type::Number, color);
    if response.clicked() && editing(ui.ctx()).is_none() {
        let done = desk.app.turn_code(at, !on);
        desk.check(done);
    }
}

/// The field while he writes. What he writes works at once, as one step in the end.
fn write(ui: &mut Ui, desk: &mut Desk, mut now: Editing, field: Rect, id: Id, edge: egui::Color32) {
    let fits = if now.quiet { Vec::new() } else { fitting(desk, &now) };
    let mut pressed = keys::code_keys(ui.ctx(), !fits.is_empty());
    if pressed.dropped && !fits.is_empty() {
        (now.quiet, pressed.dropped) = (true, false);
    }
    now.shown = ui.ctx().cumulative_frame_nr();
    let last = fits.len().saturating_sub(1);
    now.lit = now.lit.saturating_add_signed(pressed.step as isize).min(last);
    if pressed.take
        && let Some(word) = fits.get(now.lit)
    {
        take(&mut now, word);
    }
    ui.painter().rect_filled(field, tokens::RADIUS, tokens::surface());
    frame(ui.painter(), field, tokens::RADIUS, edge);
    let was = now.typed.clone();
    let left = text_input::code(ui, id.with("field"), field, &mut now.typed, &mut now.caret, now.new || pressed.take);
    now.new = false;
    if now.typed != was || pressed.take {
        (now.lit, now.quiet) = (0, false);
        let done = desk.app.drag_code(&now.at, &now.typed);
        desk.check(done);
    }
    let picked = suggest(ui, if now.quiet { &[] } else { &fits }, now.lit, field, id);
    if let Some(word) = picked {
        take(&mut now, &word);
        now.new = true;
        let done = desk.app.drag_code(&now.at, &now.typed);
        desk.check(done);
    }
    let CodeKeys { done, dropped, .. } = pressed;
    // The line he pulls from beside the field is part of writing it.
    if !(done || dropped || (left && !now.new && !desk.pulling)) {
        keep(ui.ctx(), now);
        return;
    }
    ui.ctx().data_mut(|d| d.remove::<Editing>(slot()));
    if desk.app.store.is_dragging() {
        let done = if dropped { desk.app.store.cancel_drag() } else { desk.app.store.end_drag() };
        desk.check(done);
    }
}

/// He pulled a line to another value: the code that reads it goes in where the caret is.
fn read(ctx: &Context, desk: &mut Desk, at: &Address, to: &Address, component: Option<u8>) {
    let Some(code) = app_expr::address(&desk.app.eval(), at, to, component.map(usize::from)) else { return };
    match editing(ctx).filter(|e| e.at == *at) {
        Some(mut now) => {
            insert(&mut now, 0, &code);
            now.new = true;
            let done = desk.app.drag_code(&now.at, &now.typed);
            desk.check(done);
            keep(ctx, now);
        }
        None => {
            let done = desk.app.write_code(at, &code);
            desk.check(done);
        }
    }
}

fn insert(now: &mut Editing, instead_of: usize, words: &str) {
    let start = now.caret.saturating_sub(instead_of);
    let before: String = now.typed.chars().take(start).collect();
    let after: String = now.typed.chars().skip(now.caret).collect();
    now.typed = format!("{before}{words}{after}");
    now.caret = start + words.chars().count();
}

// ---------- the words that fit ----------

const MOST: usize = 6;
const QUOTE: char = '\u{22}';

/// What stands before the caret, back to the start of the word, and whether it is inside quotes.
fn begun(now: &Editing) -> (String, bool) {
    let before: String = now.typed.chars().take(now.caret).collect();
    let quotes = before.chars().filter(|c| *c == QUOTE).count();
    if quotes % 2 == 1 {
        return (before.rsplit(QUOTE).next().unwrap_or_default().to_owned(), true);
    }
    let word: String = before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    (word.chars().rev().collect(), false)
}

fn fitting(desk: &Desk, now: &Editing) -> Vec<String> {
    let (word, quoted) = begun(now);
    if word.is_empty() && !quoted {
        return Vec::new();
    }
    let all = if quoted { names(desk, &now.at) } else { app_expr::words() };
    let small = word.to_lowercase();
    all.into_iter().filter(|w| w.to_lowercase().starts_with(&small) && *w != word).take(MOST).collect()
}

/// What can be named in code: the layers of the comp, the effects here, and values.
fn names(desk: &Desk, at: &Address) -> Vec<String> {
    let project = desk.app.store.project();
    let layer = desk.app.eval().layer_of(at.owner);
    let layers = desk.app.comp().into_iter().flat_map(|c| c.layers().map(|l| Thing::Layer(l.id)));
    let effects = layer.and_then(|l| project.layer(l)).into_iter();
    let effects: Vec<_> = effects.flat_map(|l| l.items.of(Family::Effect)).map(|e| Thing::Item(e.id)).collect();
    let owners = effects.iter().copied().chain(layer.map(Thing::Layer));
    let values = owners.flat_map(|o| project.rows(o)).map(|s| crate::rows::name_of(&s));
    let mut out: Vec<String> = layers.chain(effects.iter().copied()).map(|t| app_labels::thing(project, t)).collect();
    out.extend(values);
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|n| !n.is_empty() && seen.insert(n.clone()));
    out
}

fn take(now: &mut Editing, word: &str) {
    let (begun, _) = begun(now);
    insert(now, begun.chars().count(), word);
}

/// The list under the field. Gives the word he clicked.
fn suggest(ui: &Ui, fits: &[String], lit: usize, field: Rect, id: Id) -> Option<String> {
    if fits.is_empty() {
        return None;
    }
    let mut chosen = None;
    menu::sheet(
        ui.ctx(),
        id.with("words"),
        on_screen(ui, field).left_bottom() + vec2(0.0, tokens::SPACE_1),
        |m: &mut Menu<'_>| {
            for (i, word) in fits.iter().enumerate() {
                let row = Row { words: word, current: i == lit, code: true, ..Row::default() };
                if m.row(&row) == Pointed::Chosen {
                    chosen = Some(word.clone());
                }
            }
        },
    );
    chosen
}

/// After all panels: a box by the pointer when no row showed the code he writes.
pub fn floating(ui: &Ui, desk: &mut Desk) {
    let frame_nr = ui.ctx().cumulative_frame_nr();
    let Some(open) = editing(ui.ctx()).filter(|e| e.shown < frame_nr) else { return };
    if now(desk, &open.at).is_none() {
        ui.ctx().data_mut(|d| d.remove::<Editing>(slot()));
        return;
    }
    let sheet = Frame::NONE.fill(tokens::menu()).stroke(crate::paint::hairline(tokens::menu_border()));
    let area = Area::new(slot().with("box")).order(Order::Foreground).fixed_pos(open.beside).constrain(true);
    area.show(ui.ctx(), |ui| {
        sheet.inner_margin(egui::Margin::symmetric(0, tokens::SPACE_2 as i8)).show(ui, |ui| {
            let high = height(ui, desk, &open.at, tokens::CODE_BOX);
            let (place, _) = ui.allocate_exact_size(vec2(tokens::CODE_BOX, high), Sense::hover());
            line(ui, desk, &open.at, place);
        });
    });
}
