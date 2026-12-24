//! What is longer than its panel. No bar is shown: the wheel moves it.

use egui::{ScrollArea, Ui, scroll_area::ScrollBarVisibility};

/// Fills the room it has.
pub fn down<T>(ui: &mut Ui, name: &str, draw: impl FnOnce(&mut Ui) -> T) -> T {
    area(ui, name, false, draw)
}

/// No higher than what is in it.
pub fn down_to_fit<T>(ui: &mut Ui, name: &str, draw: impl FnOnce(&mut Ui) -> T) -> T {
    area(ui, name, true, draw)
}

/// As wide and as high as what is in it, but no higher than this. For lists that float.
pub(crate) fn list<T>(ui: &mut Ui, name: &str, tallest: f32, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let area = ScrollArea::vertical().id_salt(name).max_height(tallest);
    let area = area.scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
    // What floats is as high as last time until it is told that it may grow. That starts from the top again, so it is
    // told in a place of its own, under what is there already.
    ui.scope(|ui| {
        ui.set_max_height(tallest);
        area.show(ui, draw).inner
    })
    .inner
}

fn area<T>(ui: &mut Ui, name: &str, shrinks: bool, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let area = ScrollArea::vertical().id_salt(name).auto_shrink([false, shrinks]);
    area.scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden).show(ui, draw).inner
}
