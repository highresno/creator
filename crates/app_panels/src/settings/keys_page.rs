//! Every key there is, straight from the one list the app itself uses: as a table, and as a keyboard to click on.

use app_commands::keys::{FILE_KEYS, Panel, keys_in};
use app_labels::text as label;
use app_ui_kit::buttons::{key_cap, nav_row};
use app_ui_kit::paint::{bottom_line, frame, lines_of, text_in, width};
use app_ui_kit::panel::name_of;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, pos2, scroll, vec2};
use std::sync::OnceLock;

#[derive(Default)]
pub struct KeysPage {
    keyboard: bool,
    panel: Option<Panel>,
    key: Option<&'static str>,
}

/// What the mouse does. Their words are `mouse.<code>` and `mouse_does.<code>`.
const MOUSE: [&str; 17] = [
    "ctrl_shift_click",
    "ctrl_click",
    "wheel",
    "ctrl_right_drag",
    "shift_right_drag",
    "middle_drag",
    "shift_middle_drag",
    "alt_wheel",
    "ctrl_wheel",
    "shift_wheel",
    "alt_drag",
    "double_click_comp",
    "double_click_marker",
    "double_click_media",
    "drag_marker_end",
    "shift_click",
    "right_click",
];

const KEYS_WIDTH: f32 = 190.0;
const ROW: f32 = 26.0;
const LINE: f32 = 17.0;

impl KeysPage {
    pub fn show(&mut self, ui: &mut Ui, desk: &Desk, room: Rect) {
        let views = [("keys_view.table", false), ("keys_view.keyboard", true)];
        if let Some(keyboard) = choose(ui, room.min.into(), views.map(|(w, k)| (label(w), k)), self.keyboard) {
            self.keyboard = keyboard;
        }
        let room = room.with_min_y(room.top() + tokens::CONTROL_SMALL + tokens::SPACE_2);
        if self.keyboard { self.keyboard(ui, desk, room) } else { table(ui, desk, room) }
    }

    fn keyboard(&mut self, ui: &mut Ui, desk: &Desk, room: Rect) {
        let panels = Panel::ALL.map(|p| (name_of(p), p));
        let shown = self.panel.unwrap_or(Panel::Viewer);
        if let Some(panel) = choose(ui, room.min.into(), panels, shown) {
            self.panel = Some(panel);
        }
        let top = room.top() + tokens::CONTROL_SMALL + tokens::SPACE_2;
        // As large as there is room for.
        let whole: f32 = keyboard().iter().map(wide_of).sum();
        let key = ((room.width() - 2.0 * tokens::SPACE_3 - 2.0 * tokens::SPACE_2) / whole).min(tokens::KEY_CAP);
        let ground = Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), 6.0 * key + 2.0 * tokens::SPACE_2));
        ui.painter().rect_filled(ground, tokens::RADIUS, tokens::surface_raised());
        let mut left = ground.left() + tokens::SPACE_2;
        for (side, block) in keyboard().iter().enumerate() {
            // The two at the right have no row of F keys.
            let rows = block.len() as f32;
            for (n, row) in block.iter().enumerate() {
                let y = ground.bottom() - tokens::SPACE_2 - (rows - n as f32) * key;
                let mut x = left;
                for (place_in_row, cap) in row.iter().enumerate() {
                    let place = Rect::from_min_size(pos2(x, y), vec2(cap.wide * key, key)).shrink(1.5);
                    x += cap.wide * key;
                    if cap.key.is_empty() {
                        continue;
                    }
                    let used = keys_in(shown).any(|(key, _)| last(key) == cap.key);
                    let current = self.key == Some(cap.key);
                    let id = ui.scope_id().with(("cap", side, n, place_in_row));
                    if key_cap(ui, id, place, cap.shown, used, current).clicked() {
                        self.key = Some(cap.key);
                    }
                }
            }
            left += wide_of(block) * key + tokens::SPACE_3;
        }
        let mut row = Rect::from_min_size(
            pos2(room.left(), ground.bottom() + tokens::SPACE_2),
            vec2(room.width(), tokens::CONTROL_SMALL),
        );
        for (key, does) in keys_in(shown).filter(|(key, _)| Some(last(key)) == self.key) {
            ui.painter().rect_filled(row, tokens::SQUARE, tokens::surface_raised());
            let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
            let end = caps(ui, inside, key);
            let words = inside.with_min_x(end + tokens::SPACE_1);
            text_in(ui.painter(), words, Align2::LEFT_CENTER, &in_words(desk, does), Type::Label, tokens::TEXT);
            row = row.translate(vec2(0.0, tokens::CONTROL_SMALL + 2.0));
        }
    }
}

fn table(ui: &mut Ui, desk: &Desk, room: Rect) {
    let column = (room.width() - KEYS_WIDTH) / Panel::ALL.len() as f32;
    let cell = |row: Rect, n: usize| {
        let left = row.left() + KEYS_WIDTH + n as f32 * column;
        Rect::from_min_size(pos2(left, row.top()), vec2(column - tokens::SPACE_2, row.height()))
    };
    let (head, rows) = room.split_top_bottom_at_y(room.top() + ROW);
    ui.painter().rect_filled(head, tokens::SQUARE, tokens::surface_overlay());
    let title = |ui: &Ui, place: Rect, words: &str| {
        text_in(ui.painter(), place, Align2::LEFT_CENTER, words, Type::LabelStrong, tokens::TEXT_MUTED);
    };
    title(ui, head.with_min_x(head.left() + tokens::SPACE_2), label("keys_view.key"));
    for (n, panel) in Panel::ALL.into_iter().enumerate() {
        title(ui, cell(head, n), name_of(panel));
    }
    bottom_line(ui.painter(), head, tokens::border());
    let mut keys: Vec<&str> = Vec::new();
    for (key, _) in Panel::ALL.into_iter().flat_map(keys_in) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let mut list = ui.new_child(app_ui_kit::UiBuilder::new().max_rect(rows));
    list.shrink_clip_rect(rows);
    scroll::down(&mut list, "keys", |ui| {
        let next = |ui: &mut Ui, lines: usize| {
            let height = ROW + LINE * lines.saturating_sub(1) as f32;
            let (row, _) = ui.allocate_exact_size(vec2(rows.width(), height), Sense::hover());
            bottom_line(ui.painter(), row, tokens::border());
            row
        };
        for key in keys {
            let does = Panel::ALL.map(|panel| {
                // One key can do two things, by what he has picked.
                let all = keys_in(panel).filter(|(k, _)| *k == key).map(|(_, does)| in_words(desk, does));
                all.flat_map(|n| lines_of(ui.painter(), &n, column - tokens::SPACE_2, Type::Label)).collect::<Vec<_>>()
            });
            let row = next(ui, does.iter().map(Vec::len).max().unwrap_or(1));
            let first = row.with_max_y(row.top() + ROW);
            caps(ui, first.with_min_x(row.left() + tokens::SPACE_2), key);
            for (n, lines) in does.iter().enumerate() {
                for (below, words) in lines.iter().enumerate() {
                    let place = cell(first, n).translate(vec2(0.0, LINE * below as f32));
                    text_in(ui.painter(), place, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT);
                }
            }
        }
        let row = next(ui, 1);
        title(ui, row.with_min_x(row.left() + tokens::SPACE_2), label("browse.keys"));
        for (key, _, does) in FILE_KEYS {
            let row = next(ui, 1);
            caps(ui, row.with_min_x(row.left() + tokens::SPACE_2), key);
            let place = row.with_min_x(row.left() + KEYS_WIDTH);
            text_in(ui.painter(), place, Align2::LEFT_CENTER, label(does), Type::Label, tokens::TEXT);
        }
        for code in MOUSE {
            let row = next(ui, 1);
            let key = row.with_min_x(row.left() + tokens::SPACE_2).with_max_x(row.left() + KEYS_WIDTH);
            let does = row.with_min_x(key.right());
            let words = |what: &str| label(&format!("{what}.{code}")).to_owned();
            text_in(ui.painter(), key, Align2::LEFT_CENTER, &words("mouse"), Type::Label, tokens::TEXT);
            text_in(ui.painter(), does, Align2::LEFT_CENTER, &words("mouse_does"), Type::Label, tokens::TEXT);
        }
    });
}

fn in_words(desk: &Desk, does: Result<&str, &str>) -> String {
    does.map_or_else(|words| label(words).to_owned(), |command| desk.name_of(command))
}

/// `Ctrl+Shift+Z` as three keys. Gives where they end.
fn caps(ui: &Ui, room: Rect, key: &str) -> f32 {
    let mut left = room.left();
    for part in parts(key) {
        let wide = width(ui.painter(), part, Type::NumberSmall) + 2.0 * tokens::SPACE_1;
        let cap = Rect::from_min_size(pos2(left, room.center().y - 9.0), vec2(wide.max(18.0), 18.0));
        ui.painter().rect_filled(cap, tokens::RADIUS_SMALL, tokens::surface_overlay());
        frame(ui.painter(), cap, tokens::RADIUS_SMALL, tokens::border());
        text_in(ui.painter(), cap, Align2::CENTER_CENTER, part, Type::NumberSmall, tokens::TEXT);
        left = cap.right() + 2.0;
    }
    left
}

fn parts(key: &str) -> impl Iterator<Item = &str> {
    // One pressed twice is written `F F`, also when something was held the first time.
    let (key, again) = key.split_once(' ').filter(|(a, b)| a.ends_with(b)).map_or((key, None), |(a, b)| (a, Some(b)));
    // The key + itself is written `+` at the end.
    let once = key.split_inclusive('+').map(|p| if p.len() > 1 { p.trim_end_matches('+') } else { p });
    once.chain(again)
}

/// The key itself, without what is held with it.
fn last(key: &str) -> &str {
    parts(key).last().unwrap_or(key)
}

/// A few words beside each other, one of them chosen.
fn choose<T: Copy + PartialEq, const N: usize>(
    ui: &Ui,
    [mut left, top]: [f32; 2],
    all: [(&str, T); N],
    now: T,
) -> Option<T> {
    let mut chosen = None;
    for (n, (words, one)) in all.into_iter().enumerate() {
        let wide = width(ui.painter(), words, Type::Menu) + 2.0 * tokens::SPACE_2;
        let rect = Rect::from_min_size(pos2(left, top), vec2(wide, tokens::CONTROL_SMALL));
        if nav_row(ui, ui.scope_id().with(("choose", N, n)), rect, words, one == now).clicked() {
            chosen = Some(one);
        }
        left = rect.right() + 2.0;
    }
    chosen
}

/// A key on his Norwegian keyboard. `key` is what the list of keys calls it, empty = nothing there.
struct Cap {
    key: &'static str,
    shown: &'static str,
    wide: f32,
}

type Block = Vec<Vec<Cap>>;

/// The large block, the arrows and the numbers.
fn keyboard() -> &'static [Block] {
    static KEYBOARD: OnceLock<Vec<Block>> = OnceLock::new();
    KEYBOARD.get_or_init(|| {
        let rows = include_str!("keyboard.txt").lines().skip_while(|l| l.starts_with('#'));
        let rows: Vec<_> = rows.collect();
        let block = |rows: &[&'static str]| rows.iter().map(|r| r.split('\t').map(cap).collect()).collect();
        rows.split(|r| r.is_empty()).map(block).collect()
    })
}

fn cap(written: &'static str) -> Cap {
    let (name, wide) = written.split_once(':').unwrap_or((written, "1"));
    let (key, shown) = name.split_once('=').unwrap_or((name, name));
    Cap { key: if key == "_" { "" } else { key }, shown, wide: wide.parse().unwrap_or(1.0) }
}

fn wide_of(block: &Block) -> f32 {
    block.iter().map(|row| row.iter().map(|c| c.wide).sum()).fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_of_the_app_is_on_the_keyboard() {
        let caps: Vec<_> = keyboard().iter().flatten().flatten().map(|c| c.key).collect();
        let missing: Vec<_> =
            Panel::ALL.into_iter().flat_map(keys_in).map(|(k, _)| k).filter(|k| !caps.contains(&last(k))).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn what_the_mouse_does_has_words() {
        for code in MOUSE {
            for what in ["mouse", "mouse_does"] {
                assert!(app_labels::get(&format!("{what}.{code}")).is_some(), "{what}.{code}");
            }
        }
    }
}
