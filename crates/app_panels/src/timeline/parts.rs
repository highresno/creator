//! Effects and other parts sorted by dragging their rows, like the tracks: each with the values under it.

use super::rows::{Holds, Row, Rows};
use app_commands::value_rows::{RowGroup, ValueRow};
use app_project::{Comp, Family, ItemId, Layer, LayerId, Thing};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::{Desk, Id, LayerId as Above, Order, Rect, Response, Ui, UiBuilder, pos2};

/// The parts of one layer that are sorted among themselves.
fn list(layer: LayerId, family: Family) -> Id {
    Id::unique("parts_by_name").with((layer, family))
}

fn part_of(row: &Row) -> Option<(LayerId, ItemId)> {
    match &row.holds {
        Holds::Values { layer, row: ValueRow::Group { group, .. } | ValueRow::Value { group, .. }, .. } => {
            match group {
                RowGroup::Part(item) => Some((*layer, *item)),
                _ => None,
            }
        }
        Holds::Clips { .. } => None,
    }
}

/// Where each part with rows of its own stands among all of its family, from the top down.
fn shown(layer: &Layer, family: Family, rows: &Rows) -> Vec<usize> {
    let has_row = |item: ItemId| rows.all.iter().any(|r| part_of(r) == Some((layer.id, item)));
    let items = layer.items.of(family).iter().enumerate();
    items.filter(|(_, i)| has_row(i.id)).map(|(n, _)| n).collect()
}

/// Lets the head of a part be dragged. `response` is that of its row.
pub fn grab(desk: &Desk, layer: &Layer, item: ItemId, rows: &Rows, response: &Response) {
    let Some((family, _)) = layer.items.get(item) else { return };
    let (items, shown) = (layer.items.of(family), shown(layer, family, rows));
    let id = |n: &usize| items.get(*n).map(|i| i.id);
    let Some(index) = shown.iter().position(|n| id(n) == Some(item)) else { return };
    let is_picked = |n: &usize| id(n).is_some_and(|i| desk.app.session.parts.contains(&i));
    let picked: Vec<_> = (0..shown.len()).filter(|i| shown.get(*i).is_some_and(is_picked)).collect();
    reorder::grab(list(layer.id, family), response, index, &picked);
}

/// While parts are sorted: moves their rows to where they are now, those that are carried last, so they lie on top.
pub fn sort(ui: &mut Ui, desk: &mut Desk, comp: &Comp, rows: &mut Rows, room: Rect) {
    for layer in comp.layers() {
        for family in Family::ALL {
            if reorder::is_held(ui.ctx(), list(layer.id, family)) {
                follow(ui, desk, (layer, family), rows, room);
                return;
            }
        }
    }
}

fn follow(ui: &mut Ui, desk: &mut Desk, (layer, family): (&Layer, Family), rows: &mut Rows, room: Rect) {
    let (items, shown) = (layer.items.of(family), shown(layer, family, rows));
    let ids: Vec<_> = shown.iter().filter_map(|n| items.get(*n)).map(|i| i.id).collect();
    let block = |item: &ItemId| {
        let own = rows.all.iter().filter(|r| part_of(r) == Some((layer.id, *item)));
        let (top, bottom) = own.fold((f32::MAX, f32::MIN), |(a, b), r| (a.min(r.top), b.max(r.top + r.height)));
        Rect::from_min_max(pos2(room.left(), room.top() + top), pos2(room.right(), room.top() + bottom))
    };
    let blocks: Vec<_> = ids.iter().map(block).collect();
    let id = list(layer.id, family);
    let mut above = ui.new_child(UiBuilder::new().max_rect(room).layer_id(Above::new(Order::Middle, id)));
    above.shrink_clip_rect(room);
    let order = reorder::run(&above, id, Along::Y, &blocks);
    let number = |r: &Row| part_of(r).filter(|p| p.0 == layer.id).and_then(|p| ids.iter().position(|i| *i == p.1));
    for row in &mut rows.all {
        if let Some((from, to)) = number(row).and_then(|n| blocks.get(n).zip(order.places.get(n))) {
            row.top += to.top() - from.top();
        }
    }
    rows.all.sort_by_key(|r| number(r).is_some_and(|n| order.carried.contains(&n)));
    if let Some(dropped) = order.dropped {
        // Those without rows stay where they are among the others.
        let mut all: Vec<_> = (0..items.len()).collect();
        for (place, from) in shown.iter().zip(&dropped) {
            if let (Some(place), Some(from)) = (all.get_mut(*place), shown.get(*from)) {
                *place = *from;
            }
        }
        let done = desk.app.sort_parts(Thing::Layer(layer.id), family, &all);
        desk.check(done);
    }
}
