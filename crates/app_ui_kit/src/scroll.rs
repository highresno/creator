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

fn area<T>(ui: &mut Ui, name: &str, shrinks: bool, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let area = ScrollArea::vertical().id_salt(name).auto_shrink([false, shrinks]);
    area.scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden).show(ui, draw).inner
}
