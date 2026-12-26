//! The easings he keeps, as tiles. A click uses one; to look at them changes nothing.

use super::small;
use app_commands::EaseShelf;
use app_project::Ease;
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Context, Desk, Id, Rect, Sense, Ui, buttons, icons, keys, paint, pos2, rename, vec2};

/// Tiles as wide as they must be for a row to be full.
fn grid(room: Rect, count: usize) -> Vec<Rect> {
    let gap = tokens::SPACE_1;
    let in_a_row = (((room.width() + gap) / (tokens::EASE_TILE + gap)) as usize).max(1);
    let wide = (room.width() + gap) / in_a_row as f32 - gap;
    let size = vec2(wide, tokens::EASE_TILE_CURVE + tokens::CONTROL_TINY);
    let place = |i: usize| vec2((i % in_a_row) as f32, (i / in_a_row) as f32) * (size + vec2(gap, gap));
    (0..count).map(|i| Rect::from_min_size(room.min + place(i), size)).collect()
}

/// From the top of `room` and down. Gives where they end.
pub fn show(ui: &mut Ui, desk: &mut Desk, room: Rect) -> f32 {
    let list = ui.scope_id().with("kept_eases");
    let count = desk.app.shelf.eases.all().len();
    let places = grid(room, count + 1);
    let Some((add, own)) = places.split_last() else { return room.top() };
    let order = reorder::run(ui, list, Along::Grid, own);
    let (still, carried): (Vec<_>, Vec<_>) = (0..count).partition(|i| !order.carried.contains(i));
    let now = desk.app.eases_now();
    for i in still.into_iter().chain(carried) {
        if let Some(rect) = order.places.get(i) {
            tile(ui, desk, (list, i), *rect, now.as_deref());
        }
    }
    if let Some(order) = order.dropped {
        desk.app.shelf.eases.sort(&order);
    }
    for i in 0..count {
        menu::show(ui.ctx(), list.with(("menu", i)), |m| {
            choices(m, ui.ctx(), &mut desk.app.shelf.eases, (list, i), now.as_deref());
        });
    }
    let response = ui.interact(*add, list.with("add"), Sense::click());
    let lit = response.hovered() && now.is_some();
    let color = if lit { tokens::TEXT } else { tokens::TEXT_MUTED };
    paint::dashed(ui.painter(), *add, if lit { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL });
    let color = if now.is_some() { color } else { tokens::faded(color, tokens::DISABLED) };
    icons::icon(ui.painter(), "plus", add.center(), tokens::ICON, color);
    if buttons::tip_of_command(desk, response, "ease.keep").clicked() {
        desk.run("ease.keep");
    }
    add.bottom() + tokens::SPACE_2
}

fn is_same(kept: &[Ease], now: &[Ease]) -> bool {
    !now.is_empty() && now.iter().zip(kept.iter().cycle()).all(|(a, b)| a.is_like(b))
}

fn tile(ui: &mut Ui, desk: &mut Desk, (list, i): (Id, usize), rect: Rect, now: Option<&[Ease]>) {
    let Some(kept) = desk.app.shelf.eases.all().get(i).cloned() else { return };
    let response = ui.interact(rect, list.with(i), Sense::click_and_drag());
    reorder::grab(list, &response, i, &[]);
    let on = now.is_some_and(|now| is_same(&kept.eases, now));
    let color = match (on, response.hovered()) {
        (true, _) => tokens::accent(),
        (_, true) => tokens::TEXT,
        _ => tokens::TEXT_MUTED,
    };
    let ground = if response.hovered() { tokens::surface_overlay() } else { tokens::surface_raised() };
    ui.painter().rect_filled(rect, tokens::RADIUS, ground);
    let (curve, name) = rect.split_top_bottom_at_y(rect.top() + tokens::EASE_TILE_CURVE);
    curves(ui, &kept.eases, curve.shrink2(vec2(tokens::SPACE_4, tokens::SPACE_2)), color);
    if on {
        paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::accent());
    }
    let words = app_labels::name(&kept.name, None);
    let name = name.shrink2(vec2(tokens::SPACE_1 + 2.0, 0.0));
    if let Some(typed) = rename::word(ui, list.with(("name", i)), &words, name, Type::Small, color) {
        desk.app.shelf.eases.rename(i, kept.name.renamed(&typed));
    }
    if response.clicked() && !response.double_clicked() {
        super::give(desk, &kept.eases);
    }
    if let Some(at) = keys::menu_wanted(&response) {
        menu::open(ui.ctx(), list.with(("menu", i)), at, 0.0);
    }
}

/// The first number's curve on top of the second's.
fn curves(ui: &Ui, eases: &[Ease], room: Rect, color: app_ui_kit::Color32) {
    let all: Vec<_> = eases.iter().map(|e| small::points(*e, 60)).collect();
    let [lo, hi] = small::reach(all.iter().flatten());
    for (n, points) in all.iter().enumerate().rev() {
        let color = if n == 0 { color } else { tokens::faded(color, tokens::CURVE_SECOND) };
        let place = |p: &[f64; 2]| {
            pos2(
                room.left() + room.width() * p[0] as f32,
                room.top() + room.height() * ((hi - p[1]) / (hi - lo)) as f32,
            )
        };
        small::draw(ui.painter(), points.iter().map(place), small::line(2.0, color));
    }
}

fn choices(m: &mut Menu<'_>, ctx: &Context, shelf: &mut EaseShelf, (list, i): (Id, usize), now: Option<&[Ease]>) {
    let Some(words) = shelf.all().get(i).map(|k| app_labels::name(&k.name, None)) else { return };
    m.heading(&words);
    if m.pressed("easing.rename", "rename", false) {
        rename::start_word(ctx, list.with(("name", i)), &words);
    }
    let replace = app_labels::text("easing.use_this");
    let row = Row { words: replace, icon: Some("swap"), grey: now.is_none(), ..Row::default() };
    if m.row(&row) == Pointed::Chosen {
        shelf.change(i, now.unwrap_or_default());
    }
    if m.pressed("easing.duplicate", "copy", false) {
        shelf.copy(i);
    }
    m.line();
    if m.pressed("easing.delete", "delete", true) {
        shelf.delete(i);
    }
}
