//! THE ONLY PLACE where keys are read. A key becomes the way it is written in `approved-keys.tsv` and runs the command
//! that list has for the panel under the pointer. Nothing else in the app looks at the keyboard.

mod in_files;

pub use in_files::in_files;

use crate::text_input::CodeKeys;
use crate::{Desk, dialog, menu, picker, pie};
use app_commands::keys::{Panel, TWICE, command_for, listed_for};
use app_commands::{AXIS_KEYS, App, CaretStep, HeldKeys, Notice, Operation, Typed, Way};
use egui::{Context, Event, Id, ImeEvent, Key, Modifiers, Pos2, Response};

/// These two work on the value under the pointer, not on what is picked.
pub const RESET: &str = "Backspace";
pub const KEY_HERE: &str = "I";

/// Runs what the keys that went down now stand for. Not while he types or has a menu or the colour picker open; Enter and Esc end those, so
/// they do nothing else in the same moment.
pub fn run(ctx: &Context, desk: &mut Desk, panel: Option<Panel>) {
    count_held(ctx, desk);
    let held = ctx.data_mut(|d| d.remove_temp::<bool>(hands_full())).unwrap_or(false);
    let open = menu::any_open(ctx) || pie::any_open(ctx) || picker::is_open(ctx);
    let elsewhere = ctx.text_edit_focused() || open;
    ctx.data_mut(|d| d.insert_temp(had_keys(), elsewhere));
    let taken = held || elsewhere;
    let was_taken =
        ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(Id::unique("keys_taken")), taken));
    if taken || was_taken {
        return;
    }
    // A key that is still held has done what it could.
    let is_new = ctx.input(|i| i.events.iter().any(|e| is_first(e, i.modifiers)));
    for (key, modifiers) in pressed(ctx) {
        if key == Key::Escape && ctx.data(|d| d.get_temp(escape_used())) == Some(ctx.cumulative_pass_nr()) {
            continue;
        }
        let Some(key) = written(key, modifiers) else { continue };
        let panel = panel.unwrap_or(Panel::Viewer);
        let pointed = desk.app.session.pointed.clone();
        match (key.as_str(), pointed.value) {
            (RESET, _) if pointed.name.is_some() && pointed.edge.is_none() => desk.run("name.reset"),
            (RESET, value)
                if value.is_some()
                    || pointed.time.is_some()
                    || pointed.fade.is_some()
                    || pointed.edge.is_some()
                    || pointed.section.is_some() =>
            {
                let done = desk.app.reset_pointed();
                desk.check(done);
            }
            (KEY_HERE, Some(at)) if desk.app.has_key_here(&at) == Some(false) => {
                let done = desk.app.toggle_key(&at);
                desk.check(done);
            }
            (KEY_HERE, _) if key_what_changed(desk) => {}
            _ => {
                let twice = (pressed_twice(ctx, &key) && is_new)
                    .then(|| command_for(&format!("{key} {key}"), panel, &desk.app));
                if let Some(command) = twice.flatten().or_else(|| command_for(&key, panel, &desk.app)) {
                    if is_new && key != "Esc" {
                        say_why_not(desk, command);
                    }
                    desk.run(command);
                }
            }
        }
    }
}

/// The same words as in the search, for a moment. A step past the first or the last frame says it by itself.
fn say_why_not(desk: &mut Desk, command: &str) {
    if let Some(why) = desk.why_not(command).filter(|_| !command.starts_with("time.")) {
        let words = app_labels::key("reason", why.0).unwrap_or("message.failed");
        desk.app.notices.push(Notice::done(words, ""));
    }
}

/// `false` = nothing was changed here, so the key means something else.
fn key_what_changed(desk: &mut Desk) -> bool {
    let done = desk.app.key_what_changed();
    let keyed = *done.as_ref().unwrap_or(&true);
    desk.check(done.map(|_| ()));
    keyed
}

/// The same key as last time, and soon after it.
fn pressed_twice(ctx: &Context, key: &str) -> bool {
    let now = ctx.input(|i| i.time);
    let last = ctx.data_mut(|d| {
        std::mem::replace(d.get_temp_mut_or_default::<(String, f64)>(Id::unique("last_key")), (key.to_owned(), now))
    });
    last.0 == key && now - last.1 < TWICE
}

/// Steps made while a key is held are one step for undo, so each time a key goes down it gets a number.
fn count_held(ctx: &Context, desk: &mut Desk) {
    let (new, any) = ctx.input(|i| {
        let new = i.events.iter().any(|e| is_first(e, i.modifiers));
        (new, !i.keys_down.is_empty())
    });
    if new {
        let next = ctx.data_mut(|d| {
            let count = d.get_temp_mut_or_default::<u64>(Id::unique("held_key"));
            *count += 1;
            *count
        });
        desk.app.held_key = Some(next);
    } else if !any {
        desk.app.held_key = None;
    }
}

/// A key goes down, and is not only held.
fn is_first(event: &Event, held: Modifiers) -> bool {
    !matches!(event, Event::Key { repeat: true, .. }) && as_key(event, held).is_some()
}

fn pressed(ctx: &Context) -> Vec<(Key, Modifiers)> {
    ctx.input(|i| i.events.iter().filter_map(|e| as_key(e, i.modifiers)).collect())
}

/// The window makes words of their own out of Ctrl+C, X and V, and then says nothing of the keys. `held` = what is held.
pub(crate) fn as_key(event: &Event, held: Modifiers) -> Option<(Key, Modifiers)> {
    let with_ctrl = held.ctrl || held.command;
    // In a slow picture he may have let go of Ctrl already.
    let held_then = if with_ctrl { held } else { Modifiers::CTRL };
    match event {
        Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
            Some((meant(*key, *physical_key), *modifiers))
        }
        Event::Copy => Some((Key::C, held_then)),
        // Windows also says Cut for Shift+Delete, which is no key of his.
        Event::Cut if with_ctrl || !held.shift => Some((Key::X, held_then)),
        Event::Paste(_) | Event::PasteImage(_) => Some((Key::V, held_then)),
        _ => None,
    }
}

/// Without Num Lock Windows says Insert, End or an arrow for the number keys at the side. They mean their numbers all the
/// same, as in Blender. The keys that are only Insert, End and arrows have no number under them.
fn meant(key: Key, under: Option<Key>) -> Key {
    let is_side = matches!(
        key,
        Key::Insert
            | Key::Clear
            | Key::End
            | Key::ArrowDown
            | Key::PageDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::Home
            | Key::ArrowUp
            | Key::PageUp
    );
    under.filter(|k| is_side && k.name().parse::<u8>().is_ok()).unwrap_or(key)
}

/// Is this key, written as in the approved list, held down now?
pub(crate) fn is_down(ctx: &Context, key: &str) -> bool {
    ctx.input(|i| i.keys_down.iter().any(|k| written(*k, Modifiers::NONE).as_deref() == Some(key)))
}

/// Did it go down now? Not when it repeats because it is held.
pub(crate) fn went_down(ctx: &Context, key: &str) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| match e {
            Event::Key { key: k, physical_key, pressed: true, repeat: false, modifiers, .. } => {
                written(meant(*k, *physical_key), *modifiers).as_deref() == Some(key)
            }
            _ => false,
        })
    })
}

/// As in the approved list: `Ctrl+Shift+Z`, `Alt+←`. The window can not tell the number keys at the side from those over
/// the letters, so both are `Num 1`, except with Alt alone, which has only those over the letters.
fn written(key: Key, modifiers: Modifiers) -> Option<String> {
    let name = match key {
        Key::ArrowLeft => "\u{2190}",
        Key::ArrowRight => "\u{2192}",
        Key::ArrowUp => "\u{2191}",
        Key::ArrowDown => "\u{2193}",
        Key::Escape => "Esc",
        Key::Slash if !modifiers.alt => "Num /",
        other => other.name(),
    };
    let held = [(modifiers.ctrl || modifiers.command, "Ctrl+"), (modifiers.alt, "Alt+"), (modifiers.shift, "Shift+")];
    let mut out: String = held.iter().filter(|(on, _)| *on).map(|(_, word)| *word).collect();
    if key.name().parse::<u8>().is_ok() && (!modifiers.alt || modifiers.ctrl || modifiers.command) {
        out.push_str("Num ");
    }
    out.push_str(name);
    Some(out)
}

/// Esc or the right button in the middle of something: put it all back. The menu that the right button would open then
/// does not come, and Esc does nothing else.
pub fn cancelled(ctx: &Context) -> bool {
    let (escape, right) = ctx.input_mut(|i| {
        (i.consume_key(Modifiers::NONE, Key::Escape), i.pointer.button_pressed(egui::PointerButton::Secondary))
    });
    if right {
        no_menu_now(ctx);
    }
    if escape {
        use_escape(ctx);
    }
    escape || right
}

fn escape_used() -> Id {
    Id::unique("escape_used")
}

/// Esc has ended something in this picture, so it does nothing more, such as leaving what is picked.
fn use_escape(ctx: &Context) {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(escape_used(), now));
}

/// Shift, Ctrl and Alt, for the tools in the viewer.
pub fn held_keys(ctx: &Context) -> HeldKeys {
    let m = ctx.input(|i| i.modifiers);
    HeldKeys { shift: m.shift, ctrl: m.ctrl || m.command, alt: m.alt }
}

/// Esc, used up: nothing else happens with it.
pub fn lets_go(ctx: &Context) -> bool {
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

/// Enter or Esc, used up: what he is drawing is done.
pub fn line_is_done(ctx: &Context) -> bool {
    lets_go(ctx) || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
}

/// Where the menu is wanted, when the right button was clicked on this and nothing was cancelled with it.
pub fn menu_wanted(response: &Response) -> Option<Pos2> {
    if !response.secondary_clicked() {
        return None;
    }
    // Only looked at: more than one asks about the same click.
    let used = response.ctx.data(|d| d.get_temp::<bool>(no_menu())).unwrap_or(false);
    let on_screen = response.ctx.layer_transform_to_global(response.layer_id).unwrap_or_default();
    response.interact_pointer_pos().filter(|_| !used).map(|at| on_screen * at)
}

/// At the start of each picture: a right button that is no longer down has done its job, and a new press is a new job.
pub(crate) fn forget_right_button(ctx: &Context) {
    let is_over = ctx
        .input(|i| i.pointer.secondary_pressed() || (!i.pointer.secondary_down() && !i.pointer.secondary_released()));
    if is_over {
        ctx.data_mut(|d| d.remove::<bool>(no_menu()));
    }
}

/// The right button does something else until it is let go: its menu does not come.
pub fn no_menu_now(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(no_menu(), true));
}

/// Something follows the pointer, with no button held ([`crate::modal`]) or while one is: no command runs in this picture.
pub fn hold(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(hands_full(), true));
}

/// A field or a menu had the keys when the last picture was done.
fn had_keys() -> Id {
    Id::unique("a_field_or_a_menu_had_the_keys")
}

fn hands_full() -> Id {
    Id::unique("the_pointer_carries_something")
}

fn no_menu() -> Id {
    Id::unique("no_menu_after_cancel")
}

/// What a key means while something is moved, scaled or turned in the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moving {
    /// Enter: it stays here.
    Keep,
    /// Only along this axis, or free again.
    Along(Way),
    /// G, S or R: change over to that.
    Instead(Operation),
    /// A figure of a number he types.
    Figure(char),
    /// Backspace: the last figure away.
    Erase,
}

/// The keys of an operation that is going on, in the order they came.
pub fn moving(ctx: &Context) -> Vec<Moving> {
    let axis = |key: &str| AXIS_KEYS.iter().find(|(k, _)| *k == key).map(|(_, a)| Moving::Along(*a));
    let instead = |key: &str| {
        let command = listed_for(key, Panel::Viewer)?;
        Operation::ALL.into_iter().find(|o| o.command() == command).map(Moving::Instead)
    };
    ctx.input(|i| {
        let one = |event: &Event| match event {
            Event::Key { key: Key::Enter, pressed: true, repeat: false, .. } => vec![Moving::Keep],
            Event::Key { key: Key::Backspace, pressed: true, .. } => vec![Moving::Erase],
            Event::Key { key, physical_key, pressed: true, repeat: false, modifiers, .. } => {
                let meant = meant(*key, *physical_key);
                // Without Num Lock the window writes no figure for it.
                if meant != *key {
                    return meant.name().chars().map(Moving::Figure).collect();
                }
                let key = written(meant, *modifiers);
                key.and_then(|k| axis(&k).or_else(|| instead(&k))).into_iter().collect()
            }
            Event::Text(text) => {
                let figures = text.chars().map(|c| if c == ',' { '.' } else { c });
                figures.filter(|c| c.is_ascii_digit() || ".-".contains(*c)).map(Moving::Figure).collect()
            }
            _ => Vec::new(),
        };
        i.events.iter().flat_map(one).collect()
    })
}

/// What a key means while he types in the picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    Typed(Typed),
    Copy,
    Cut,
    /// Esc.
    Done,
    /// One of the few commands that work while he types.
    Run(&'static str),
}

const WHILE_WRITING: &[&str] = &["edit.undo", "edit.redo", "app.search"];

/// Every key goes to the text he types in, in the order they came, and runs no command. Not while a field, a menu or a
/// dialog has them, nor the key that ended one of those.
pub fn written_in_picture(ctx: &Context, app: &App) -> Vec<Written> {
    let had = ctx.data(|d| d.get_temp::<bool>(had_keys())).unwrap_or(false);
    if had || ctx.text_edit_focused() || menu::any_open(ctx) || picker::is_open(ctx) || dialog::any_open(ctx) {
        return Vec::new();
    }
    hold(ctx);
    let picture = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(in_picture(), picture));
    let events = ctx.input(|i| i.events.clone());
    let out: Vec<_> = events.into_iter().filter_map(|event| written_by(event, app)).collect();
    if out.contains(&Written::Done) {
        lets_go(ctx);
        use_escape(ctx);
    }
    out
}

fn in_picture() -> Id {
    Id::unique("written_in_picture")
}

/// What he types goes to a text now, in a field or in the picture.
pub(crate) fn is_writing(ctx: &Context) -> bool {
    let last = ctx.data(|d| d.get_temp::<u64>(in_picture()));
    ctx.text_edit_focused() || last.is_some_and(|last| last + 1 >= ctx.cumulative_pass_nr())
}

fn written_by(event: Event, app: &App) -> Option<Written> {
    let write = |words: &str| Some(Written::Typed(Typed::Write(words.to_owned())));
    let (key, held) = match event {
        Event::Text(words) | Event::Paste(words) | Event::Ime(ImeEvent::Commit(words)) => return write(&words),
        Event::Copy => return Some(Written::Copy),
        Event::Cut => return Some(Written::Cut),
        Event::Key { key, pressed: true, modifiers, .. } => (key, modifiers),
        _ => return None,
    };
    let (ctrl, marks) = (held.ctrl || held.command, held.shift);
    let side = |forward| CaretStep::Side { forward, by_word: ctrl };
    let end = |forward| if ctrl { CaretStep::TextEnd { forward } } else { CaretStep::LineEnd { forward } };
    let go = |step| Some(Written::Typed(Typed::Go { step, marks }));
    match key {
        Key::Escape => Some(Written::Done),
        Key::Enter => write("\n"),
        Key::Backspace => Some(Written::Typed(Typed::Erase(side(false)))),
        Key::Delete => Some(Written::Typed(Typed::Erase(side(true)))),
        Key::ArrowLeft => go(side(false)),
        Key::ArrowRight => go(side(true)),
        Key::ArrowUp => go(CaretStep::Line { down: false }),
        Key::ArrowDown => go(CaretStep::Line { down: true }),
        Key::Home => go(end(false)),
        Key::End => go(end(true)),
        Key::A if ctrl && !held.alt => Some(Written::Typed(Typed::All)),
        _ => {
            let command = command_for(&written(key, held)?, Panel::Viewer, app)?;
            WHILE_WRITING.contains(&command).then_some(Written::Run(command))
        }
    }
}

/// Shift: ten times finer. Ctrl: in whole steps.
pub fn fine(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.shift)
}

pub fn in_steps(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.ctrl || i.modifiers.command)
}

/// Ctrl or Shift while picking: add it or take it away, the others stay.
pub fn adds_to_pick(ctx: &Context) -> bool {
    in_steps(ctx) || fine(ctx)
}

/// Shift or Ctrl with the middle button: move or zoom the view, also where the button alone walks around.
pub(crate) fn moves_view(ctx: &Context) -> bool {
    fine(ctx) || in_steps(ctx)
}

pub fn sideways(ctx: &Context) -> bool {
    in_steps(ctx)
}

pub fn through_time(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.alt)
}

/// Alt on a handle in the viewer: both sides grow as much, and the anchor can be taken hold of.
pub fn evenly(ctx: &Context) -> bool {
    through_time(ctx)
}

/// Shift while something is moved: only the way it has gone furthest.
pub fn straight(ctx: &Context) -> bool {
    fine(ctx)
}

/// Alt while he pulls: it stops nowhere on its way.
pub fn freely(ctx: &Context) -> bool {
    through_time(ctx)
}

/// Where he pressed. A drag is known first when he has moved a little.
pub fn pressed_at(ctx: &Context) -> Option<Pos2> {
    ctx.input(|i| i.pointer.press_origin())
}

/// Alt while pressing something to drag it: a copy comes along, it stays where it is.
pub fn copies(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.alt)
}

/// Alt while letting something go on another thing: it takes its place.
pub fn replaces(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.alt)
}

/// Alt while dragging an edge: only this one, not those on the same line.
pub fn alone(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.alt)
}

/// Shift while letting go of a panel, or while pulling its corner: it floats.
pub fn loose(ctx: &Context) -> bool {
    ctx.input(|i| i.modifiers.shift)
}

/// In a list with a text field: where the arrows move to, and whether Enter was pressed.
pub fn list_keys(ctx: &Context) -> (i32, bool) {
    ctx.input_mut(|i| {
        let down = i.consume_key(Modifiers::NONE, Key::ArrowDown);
        let up = i.consume_key(Modifiers::NONE, Key::ArrowUp);
        (i32::from(down) - i32::from(up), i.key_pressed(Key::Enter))
    })
}

/// Into what opens beside a list (1) and out of it again (-1), used up.
pub(crate) fn side_keys(ctx: &Context) -> i32 {
    ctx.input_mut(|i| {
        let into = i.consume_key(Modifiers::NONE, Key::ArrowRight);
        let out = i.consume_key(Modifiers::NONE, Key::ArrowLeft);
        i32::from(into) - i32::from(out)
    })
}

/// Tab in a field: on to the next one, or with Shift back to the one before (`true`).
pub(crate) fn tabbed(ctx: &Context) -> Option<bool> {
    ctx.input(|i| i.key_pressed(Key::Tab).then_some(i.modifiers.shift))
}

/// Space in a search with nothing typed yet, used up. With Ctrl still held from the first one, or without.
pub(crate) fn space_again(ctx: &Context) -> bool {
    ctx.input_mut(|i| {
        let before = i.events.len();
        i.events.retain(|e| !matches!(e, Event::Key { key: Key::Space, pressed: true, repeat: false, .. }));
        let again = i.events.len() < before;
        if again {
            i.events.retain(|e| !matches!(e, Event::Text(words) if words == " "));
        }
        again
    })
}

/// While he writes code. Enter ends it and Shift+Enter is left for the field, which makes a new line of it.
pub(crate) fn code_keys(ctx: &Context, has_words: bool) -> CodeKeys {
    ctx.input_mut(|i| {
        let done = !i.modifiers.shift && i.consume_key(Modifiers::NONE, Key::Enter);
        let dropped = i.consume_key(Modifiers::NONE, Key::Escape);
        if !has_words {
            return CodeKeys { done, dropped, ..CodeKeys::default() };
        }
        let take = i.consume_key(Modifiers::NONE, Key::Tab);
        let down = i.consume_key(Modifiers::NONE, Key::ArrowDown);
        let up = i.consume_key(Modifiers::NONE, Key::ArrowUp);
        CodeKeys { done, dropped, take, step: i32::from(down) - i32::from(up) }
    })
}

/// Enter: he is content with it.
pub(crate) fn entered(ctx: &Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Enter))
}

/// Backspace over a field that stands in a menu: back to its default. Other fields have a command for it.
pub fn default_wanted(response: &Response) -> bool {
    let ctx = &response.ctx;
    response.hovered() && !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(Key::Backspace))
}

/// Backspace went down, for a field with something before its words.
pub(crate) fn took_back(ctx: &Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Backspace))
}

/// Esc, and only that: typing is dropped.
pub fn escaped(ctx: &Context) -> bool {
    let escape = ctx.input(|i| i.key_pressed(Key::Escape));
    if escape {
        use_escape(ctx);
    }
    escape
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::keys::BINDINGS;

    #[test]
    fn every_key_in_the_list_can_be_pressed() {
        let held = |c: bool, a: bool, s: bool| Modifiers { ctrl: c, alt: a, shift: s, command: c, mac_cmd: false };
        let mut can = Vec::new();
        for key in Key::ALL {
            for bits in 0..8 {
                can.extend(written(*key, held(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0)));
            }
        }
        let never: Vec<_> = BINDINGS
            .iter()
            .filter(|b| !can.iter().any(|c| c == b.key || format!("{c} {c}") == b.key))
            .map(|b| b.key)
            .collect();
        assert!(never.is_empty(), "no key gives {never:?}");
    }
}
