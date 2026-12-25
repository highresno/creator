//! The settings window. It is 1100 x 660 and opens in the middle: from 250, 120.

use crate::bench::Bench;
use egui::{Key, Modifiers, PointerButton, pos2};

#[test]
fn settings_open_on_a_page_and_close_with_a_click_beside_them() {
    let mut bench = Bench::with(&["app.settings"]);
    bench.press(320.0, 198.0);
    bench.picture("settings_files");
    let was = bench.window().desk.app.preferences.auto_layer_colors;
    // The first switch, to the right on its row.
    bench.press(1318.0, 170.0);
    assert_ne!(bench.window().desk.app.preferences.auto_layer_colors, was);
    bench.press(1318.0, 202.0);
    assert!(!bench.window().desk.app.preferences.media_row_colors);
    bench.press(1318.0, 234.0);
    assert!(bench.window().desk.app.preferences.new_layers_at_playhead);
    // Under the window lies the timeline. The click only closes.
    bench.press(1500.0, 800.0);
    assert!(is_closed(&mut bench));
}

#[test]
fn the_greys_get_lighter_and_darker_and_backspace_puts_them_back() {
    let mut bench = Bench::with(&["layer.new_solid", "app.settings"]);
    let normal = bench.picture("settings").at(800, 500);
    bench.drag([1200.0, 170.0], [1290.0, 170.0]);
    let light = bench.picture("settings_lightest").at(800, 500);
    // Just inside its left end, after the name.
    let left = 407.0 + bench.wide("preference.brightness", app_ui_kit::tokens::Type::Label);
    bench.press(left + 20.0, 170.0);
    let dark = bench.picture("settings_dark").at(800, 500);
    assert!(dark[0] < normal[0] && normal[0] < light[0], "{dark:?} {normal:?} {light:?}");
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(bench.window().desk.app.preferences.brightness, 5);
    assert_eq!(bench.picture("settings").at(800, 500), normal);
}

#[test]
fn no_key_reaches_the_panels_while_settings_are_open() {
    let mut bench = Bench::with(&["layer.new_solid", "app.settings"]);
    bench.key(Modifiers::NONE, Key::X);
    let left = bench.window().desk.app.comp().unwrap().layers().count();
    assert_eq!(left, 1);
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(bench.window().desk.app.selected().len(), 1, "Esc only closed the window");
    assert!(is_closed(&mut bench));
}

#[test]
fn the_window_is_moved_by_its_title_and_put_back() {
    let mut bench = Bench::with(&["app.settings"]);
    bench.press(320.0, 198.0);
    bench.drag([700.0, 134.0], [800.0, 234.0]);
    bench.press(1418.0, 270.0);
    assert!(!bench.window().desk.app.preferences.auto_layer_colors, "it did not move with the pointer");
    bench.carry([800.0, 234.0], [500.0, 600.0]);
    bench.click(PointerButton::Secondary, pos2(500.0, 600.0));
    bench.let_go([500.0, 600.0]);
    bench.press(1418.0, 270.0);
    assert!(bench.window().desk.app.preferences.auto_layer_colors, "it was not put back");
}

#[test]
fn every_key_is_seen_as_a_table_and_on_a_keyboard() {
    let mut bench = Bench::with(&["app.keys"]);
    bench.picture("keys_table");
    bench.press(480.0, 168.0);
    bench.picture("keys_keyboard");
}

/// The switches are on the page Files.
fn is_closed(bench: &mut Bench) -> bool {
    let kept = bench.window().desk.app.preferences.auto_layer_colors;
    bench.press(1318.0, 170.0);
    bench.window().desk.app.preferences.auto_layer_colors == kept
}
