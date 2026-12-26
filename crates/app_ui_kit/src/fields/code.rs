//! The code of a value: one line under its row that opens when he writes in it, or a box by the pointer where there is
//! no room for one. It works while he types; Enter keeps it, Shift+Enter gives a new line, Esc takes it back.

use super::{code_numbers, now};
use crate::board::on_screen;
use crate::buttons::tip;
use crate::menu::{self, Menu, Pointed, Row};
use crate::paint::{frame, text};
use crate::text_input::{self, CodeKeys};
use crate::tokens::{self, Type};
use crate::whip::{is_pulled, whip};
use crate::{Desk, keys};
use app_project::{Address, Family, Thing};
use egui::{Align2, Area, Context, CursorIcon, Event, Frame, Id, Order, Pos2, Rect, Sense, Ui, pos2, vec2};
use std::ops::Range;

#[derive(Debug, Clone)]
struct Editing {
    at: Address,
    typed: String,
    /// The letter the caret is before, and where what is marked begins. The same when nothing is.
    caret: usize,
    marked_from: usize,
    /// What the next line he pulls takes the place of: all of the code when he has just opened it, then what the last
    /// pull put in. Once he writes or places the caret, it goes in where the caret is.
    replaced: Option<Range<usize>>,
    /// Where a box goes when no row shows it.
    beside: Pos2,
    /// The picture in which a row last showed it.
    shown: u64,
    /// Which of the words that fit is lit.
    lit: usize,
    /// He sent the list of words away. It is back when he writes on.
    quiet: bool,
    new: bool,
    /// He went to a word in the list with the arrows.
    chose: bool,
    /// The last code that worked. The picture shows it while he is in the middle of a word.
    good: String,
    /// What is wrong with what is typed now.
    fault: Option<String>,
    /// When he last wrote something.
    at_time: f64,
    /// A row showed it. When that row goes away, he is done.
    in_row: bool,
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
    let before = project.prop(at).and_then(|p| p.expression.as_ref()).map(|e| app_expr::shown(project, at, e));
    let before = before.unwrap_or_default();
    // The `=` that opened it is still on its way to whoever has the keyboard next.
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(_))));
    let code = if typed.is_empty() { before.clone() } else { typed.to_owned() };
    let beside = ctx.pointer_latest_pos().unwrap_or_default();
    let caret = code.chars().count();
    let shown = ctx.cumulative_frame_nr();
    let (at, at_time) = (at.clone(), ctx.input(|i| i.time));
    let (quiet, new, chose, in_row) = (false, true, false, false);
    let mut now = Editing {
        at,
        typed: code,
        caret,
        marked_from: caret,
        replaced: typed.is_empty().then_some(0..caret),
        beside,
        shown,
        lit: 0,
        quiet,
        new,
        chose,
        good: before,
        fault: None,
        at_time,
        in_row,
    };
    if typed.is_empty() {
        now.fault = fault(desk, &now.at);
    } else {
        try_out(ctx, desk, &mut now);
    }
    keep(ctx, now);
    ctx.request_repaint();
}

/// How high the line under a row is now, 0 when the value has no code and he writes none.
pub fn height(ui: &Ui, desk: &Desk, at: &Address, wide: f32) -> f32 {
    let Some(words) = words_of(ui.ctx(), desk, at) else { return 0.0 };
    let place = Rect::from_min_size(Pos2::ZERO, vec2(wide, tokens::CONTROL));
    let writes = is_written(ui.ctx(), at);
    let fault = if writes && told(ui.ctx(), desk, at).is_some() { LINE } else { 0.0 };
    box_height(ui, &words, code_box(place).width(), writes)
        + fault
        + code_numbers::height(ui.ctx(), &named_in(ui.ctx(), at, &words))
        + tokens::SPACE_1
}

/// The value works with what he has typed, or with the last code that did when this does not.
fn try_out(ctx: &Context, desk: &mut Desk, now: &mut Editing) {
    now.at_time = ctx.input(|i| i.time);
    let done = desk.app.drag_code(&now.at, &now.typed);
    desk.check(done);
    now.fault = fault(desk, &now.at);
    if now.fault.is_none() {
        now.good.clone_from(&now.typed);
    } else {
        let done = desk.app.drag_code(&now.at, &now.good);
        desk.check(done);
    }
}

/// He is done, or takes it back. What he wrote is kept as it is, also when something is wrong with it.
fn finish(ctx: &Context, desk: &mut Desk, now: &Editing, dropped: bool) {
    ctx.data_mut(|d| d.remove::<Editing>(slot()));
    if !desk.app.store.is_dragging() {
        return;
    }
    if !dropped {
        let done = desk.app.drag_code(&now.at, &now.typed);
        desk.check(done);
    }
    let done = if dropped { desk.app.store.cancel_drag() } else { desk.app.store.end_drag() };
    desk.check(done);
}

const LINE: f32 = 16.0;
/// Twenty lines. Longer code is moved with the wheel, and follows the caret.
const TALLEST: f32 = 320.0;
/// So long after the last letter he is told that something is wrong.
const PAUSE: f64 = 0.7;

/// What to tell him: while he writes only when he stops to think.
fn told(ctx: &Context, desk: &Desk, at: &Address) -> Option<String> {
    let Some(now) = editing(ctx).filter(|e| e.at == *at) else { return fault(desk, at) };
    let left = now.at_time + PAUSE - ctx.input(|i| i.time);
    if now.fault.is_some() && left > 0.0 {
        ctx.request_repaint_after_secs(left as f32);
        return None;
    }
    // The list of words lies there.
    let listed = !now.quiet && !fitting(desk, &now).is_empty();
    now.fault.filter(|_| !listed)
}

/// The code whose named numbers have rows: while he writes the last that worked, so that they do not come and go.
fn named_in(ctx: &Context, at: &Address, words: &str) -> String {
    editing(ctx).filter(|e| e.at == *at && e.fault.is_some()).map_or_else(|| words.to_owned(), |e| e.good)
}

fn words_of(ctx: &Context, desk: &Desk, at: &Address) -> Option<String> {
    if let Some(now) = editing(ctx).filter(|e| e.at == *at) {
        return Some(now.typed);
    }
    let project = desk.app.store.project();
    project.prop(at)?.expression.as_ref().map(|e| app_expr::shown(project, at, e))
}

/// Does he write in it now? Then all of it shows, else only its first line.
fn is_written(ctx: &Context, at: &Address) -> bool {
    editing(ctx).is_some_and(|e| e.at == *at)
}

fn box_height(ui: &Ui, words: &str, wide: f32, writes: bool) -> f32 {
    if !writes {
        return tokens::CONTROL;
    }
    let inside = wide - 2.0 * tokens::SPACE_2;
    let galley = ui.painter().layout(words.to_owned(), Type::Code.font(), tokens::TEXT, inside);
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
    let fault = told(ui.ctx(), desk, at).filter(|_| on);
    let field = code_box(place);
    let field = field.with_max_y(field.top() + box_height(ui, &words, field.width(), is_written(ui.ctx(), at)));
    sign(ui, desk, at, id, field, on);
    if let Some(pointed) = whip(ui, desk, id.with("whip"), beside(field), ("whip", app_labels::text("code.pick")))
        && let Some(to) = &pointed.value
    {
        read(ui.ctx(), desk, at, to, pointed.component);
    }
    let edge = if fault.is_some() { tokens::DANGER } else { tokens::accent() };
    let mut below = field.bottom();
    match editing(ui.ctx()).filter(|e| e.at == *at) {
        Some(now) => {
            write(ui, desk, now, field, id, edge);
            if let Some(fault) = fault {
                below += LINE;
                let under = Rect::from_min_size(field.left_bottom(), vec2(field.width(), LINE));
                crate::paint::text_in(ui.painter(), under, Align2::LEFT_CENTER, &fault, Type::Small, tokens::DANGER);
                if crate::paint::width(ui.painter(), &fault, Type::Small) > under.width() {
                    tip(ui.interact(under, id.with("fault"), Sense::hover()), &fault, None);
                }
            }
        }
        None => {
            let response = ui.interact(field, id, Sense::click()).on_hover_cursor(CursorIcon::Text);
            ui.painter().rect_filled(field, tokens::RADIUS, tokens::surface());
            if fault.is_some() || response.hovered() {
                let edge = if fault.is_some() { tokens::DANGER } else { tokens::BORDER_CONTROL };
                frame(ui.painter(), field, tokens::RADIUS, edge);
            }
            let on_number = code_numbers::at_rest(ui, desk, at, (field, id), &words, on);
            let clicked = response.clicked();
            if let Some(fault) = fault {
                tip(response, &fault, None);
            }
            if clicked || on_number {
                open(ui.ctx(), desk, at, "");
            }
        }
    }
    // Read again: he may have ended the writing just now, and the numbers are then those of what he wrote.
    if let Some(words) = words_of(ui.ctx(), desk, at) {
        let named = named_in(ui.ctx(), at, &words);
        let rows = Rect::from_min_max(pos2(field.left(), below), place.right_bottom());
        code_numbers::rows(ui, desk, at, (rows.with_max_x(place.right() - tokens::SPACE_2), id), &named);
    }
}

/// A button on the row of a value itself: he pulls a line from it, and the value follows the one he lets go on. There
/// when the pointer is on the row, and not when the code under it has one. `begins` = where what he sees of the value
/// begins ([`super::control`]): it stands beside that. Gives where a name before it must end, when it is there.
pub fn whip_from_row(ui: &Ui, desk: &mut Desk, at: &Address, (row, begins): (Rect, f32), id: Id) -> Option<f32> {
    let id = id.with("whip");
    let is_free = desk.app.store.project().prop(at).is_some_and(|p| p.expression.is_none());
    let on_row = ui.rect_contains_pointer(row) && !desk.pulling && ui.ctx().dragged_id().is_none_or(|d| d == id);
    let wanted = on_row && is_free && editing(ui.ctx()).is_none() && !menu::any_open(ui.ctx());
    if !is_pulled(ui.ctx(), id) && (!wanted || desk.app.is_locked(at.owner) || desk.app.wired(at).is_some()) {
        return None;
    }
    let size = vec2(tokens::ICON, tokens::CONTROL_TINY);
    let button = Rect::from_min_size(pos2(begins - 2.0 - size.x, row.center().y - size.y / 2.0), size);
    if !desk.pulling && ui.rect_contains_pointer(button) {
        // It lies over the row, and the keys for this value still work.
        (desk.app.session.pointed.value, desk.app.session.pointed.component) = (Some(at.clone()), None);
    }
    if let Some(pointed) = whip(ui, desk, id, button, ("whip", app_labels::text("code.pick")))
        && let Some(to) = &pointed.value
    {
        read(ui.ctx(), desk, at, to, pointed.component);
    }
    Some(button.left())
}

/// The `=` of a value with code where there is no room for the code itself: a click opens it, and it says what is wrong.
pub fn small_sign(ui: &Ui, desk: &mut Desk, at: &Address, place: Rect, id: Id) {
    let project = desk.app.store.project();
    let Some(code) = project.prop(at).and_then(|p| p.expression.as_ref()) else { return };
    let (on, words) = (code.enabled, app_expr::shown(project, at, code));
    let fault = fault(desk, at).filter(|_| on);
    let color = match (&fault, on) {
        (Some(_), _) => tokens::DANGER,
        (None, true) => tokens::accent(),
        (None, false) => tokens::TEXT_MUTED,
    };
    let response = tip(ui.interact(place, id.with("sign"), Sense::click()), &fault.unwrap_or(words), None);
    if response.hovered() {
        ui.painter().rect_filled(place, tokens::RADIUS, tokens::surface_raised());
    }
    text(ui.painter(), place.center(), Align2::CENTER_CENTER, "=", Type::Code, color);
    if response.clicked() && editing(ui.ctx()).is_none() && !desk.app.is_locked(at.owner) {
        open(ui.ctx(), desk, at, "");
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
    let color = if on { tokens::accent() } else { tokens::TEXT_MUTED };
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, "=", Type::Code, color);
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
        // Esc takes the keyboard from any field; this one goes on.
        (now.quiet, now.new, pressed.dropped) = (true, true, false);
    }
    if pressed.done && !fits.is_empty() && (now.chose || !is_whole(&now)) {
        (pressed.done, pressed.take) = (false, true);
    }
    (now.shown, now.in_row) = (ui.ctx().cumulative_frame_nr(), true);
    now.chose |= pressed.step != 0;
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
    let put = now.new || pressed.take;
    let mut marked = [now.marked_from, now.caret];
    let was_marked = marked;
    let (left, pressed_in) = text_input::code(ui, id.with("field"), field, &mut now.typed, &mut marked, put);
    [now.marked_from, now.caret] = marked;
    if now.typed != was || pressed.take || pressed_in || marked != was_marked {
        now.replaced = None;
    }
    now.new = false;
    if now.typed != was || pressed.take {
        (now.lit, now.quiet, now.chose) = (0, false, false);
        try_out(ui.ctx(), desk, &mut now);
    }
    let picked = suggest(ui, if now.quiet { &[] } else { &fits }, now.lit, field, id);
    if let Some(word) = picked {
        take(&mut now, &word);
        now.new = true;
        try_out(ui.ctx(), desk, &mut now);
    }
    let CodeKeys { done, dropped, .. } = pressed;
    // The line he pulls from beside the field is part of writing it.
    if !(done || dropped || (left && !now.new && !desk.pulling)) {
        keep(ui.ctx(), now);
        return;
    }
    finish(ui.ctx(), desk, &now, dropped);
}

/// He pulled a line to another value: the code that reads it takes the place of all there is. Where he has written or
/// placed the caret himself, it goes in there, in the place of what is marked.
fn read(ctx: &Context, desk: &mut Desk, at: &Address, to: &Address, component: Option<u8>) {
    if at == to {
        return;
    }
    let writing = editing(ctx).filter(|e| e.at == *at).map(|now| {
        let marked = now.marked_from.min(now.caret)..now.marked_from.max(now.caret);
        let place = now.replaced.clone().unwrap_or(marked);
        (now, place)
    });
    // Is there anything beside it?
    let amid = writing.as_ref().is_some_and(|(now, place)| {
        now.typed.chars().enumerate().any(|(i, c)| !place.contains(&i) && !c.is_whitespace())
    });
    let component = component.map(usize::from);
    let eval = desk.app.eval();
    let code = match amid {
        true => app_expr::address(&eval, at, to, component, true),
        false => app_expr::following(&eval, at, to, component),
    };
    let Some(code) = code else { return desk.say("reason.another_kind") };
    match writing {
        Some((mut now, place)) => {
            let from = place.start;
            put_in(&mut now, place, &code);
            now.replaced = Some(from..now.caret);
            now.new = true;
            try_out(ctx, desk, &mut now);
            keep(ctx, now);
        }
        None => {
            let done = desk.app.write_code(at, &code);
            desk.check(done);
        }
    }
}

/// Words in the place of some letters, with the caret after them.
fn put_in(now: &mut Editing, place: Range<usize>, words: &str) {
    let before: String = now.typed.chars().take(place.start).collect();
    let after: String = now.typed.chars().skip(place.end).collect();
    now.typed = format!("{before}{words}{after}");
    now.caret = place.start + words.chars().count();
    now.marked_from = now.caret;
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

/// Is what stands before the caret a word by itself, of the language or his own? Then Enter ends the writing, and does
/// not make `timeToFrames` of `time`.
fn is_whole(now: &Editing) -> bool {
    let (word, quoted) = begun(now);
    let his = || now.typed.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| *w == word).count() > 1;
    !quoted && (app_expr::words().contains(&word) || his())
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
    put_in(now, now.caret.saturating_sub(begun.chars().count())..now.caret, word);
    now.replaced = None;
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
    // He went to another layer: that ends it like a press beside it.
    if open.in_row {
        return finish(ui.ctx(), desk, &open, false);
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
    if let Some(now) = editing(ui.ctx()) {
        keep(ui.ctx(), Editing { in_row: false, ..now });
    }
}
