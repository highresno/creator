//! The one line at the top is also the frame of the window. What Windows does with it is only seen on his PC; here it is
//! what the app asks Windows for.

use crate::bench::Bench;
use app_ui_kit::tokens;
use egui::viewport::ResizeDirection;
use egui::{ViewportCommand, vec2};

/// The empty part of the bar.
const EMPTY: [f32; 2] = [700.0, 20.0];

fn maximized(bench: &mut Bench, is: bool) {
    bench.harness.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().maximized = Some(is);
    bench.settle();
}

/// All that is asked of Windows while he does this.
fn asked(bench: &mut Bench, events: &[(egui::Pos2, Option<bool>)]) -> Vec<ViewportCommand> {
    let mut all = Vec::new();
    for (at, pressed) in events {
        bench.harness.event(egui::Event::PointerMoved(*at));
        if let Some(pressed) = *pressed {
            let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
            bench.harness.event(egui::Event::PointerButton { pos: *at, button, pressed, modifiers });
        }
        bench.harness.step();
        all.extend(bench.harness.output().viewport_output.values().flat_map(|v| v.commands.clone()));
    }
    let frame = |c: &ViewportCommand| {
        use ViewportCommand::{BeginResize, Close, Maximized, Minimized, StartDrag};
        matches!(c, BeginResize(_) | Close | Maximized(_) | Minimized(_) | StartDrag)
    };
    all.retain(frame);
    all
}

fn click(bench: &mut Bench, x: f32, y: f32) -> Vec<ViewportCommand> {
    let at = egui::pos2(x, y);
    let all = asked(bench, &[(at, None), (at, Some(true)), (at, Some(false)), (at, None)]);
    bench.settle();
    all
}

#[test]
fn the_three_buttons_stand_in_the_corner() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.picture("frame");
    let button = |n: f32| 1600.0 - tokens::WINDOW_BUTTON * (n - 0.5);
    assert_eq!(click(&mut bench, button(1.0), 20.0), [ViewportCommand::Close]);
    bench.picture("frame_close");
    assert_eq!(click(&mut bench, button(2.0), 20.0), [ViewportCommand::Maximized(true)]);
    assert_eq!(click(&mut bench, button(3.0), 20.0), [ViewportCommand::Minimized(true)]);
    maximized(&mut bench, true);
    assert_eq!(click(&mut bench, button(2.0), 20.0), [ViewportCommand::Maximized(false)]);
    bench.picture("frame_maximized");
    assert_eq!(click(&mut bench, 1599.0, 0.0), [ViewportCommand::Close], "the outermost corner closes");
}

#[test]
fn the_empty_part_moves_the_window_and_a_double_click_fills_the_screen() {
    let mut bench = Bench::with(&["comp.new"]);
    let [x, y] = EMPTY;
    let [from, to] = [egui::pos2(x, y), egui::pos2(x + 40.0, y)];
    let moved = [(from, None), (from, Some(true)), (from.lerp(to, 0.5), None), (to, None), (to, Some(false))];
    assert_eq!(asked(&mut bench, &moved), [ViewportCommand::StartDrag]);
    bench.settle();
    let twice = [(from, None), (from, Some(true)), (from, Some(false)), (from, Some(true)), (from, Some(false))];
    assert_eq!(asked(&mut bench, &twice), [ViewportCommand::Maximized(true)]);
    bench.settle();
    // A tab is not the bar.
    let tab = egui::pos2(90.0, 20.0);
    let there = egui::pos2(160.0, 20.0);
    let carried = [(tab, None), (tab, Some(true)), (there, None), (there, None), (tab, None), (tab, Some(false))];
    assert_eq!(asked(&mut bench, &carried), []);
    bench.settle();
    // Nor is a button, also when the pointer slips off it.
    for from in [egui::pos2(24.0, 20.0), egui::pos2(182.0, 20.0), egui::pos2(1578.0, 20.0)] {
        let to = from + vec2(-60.0, 8.0);
        let slipped = [(from, None), (from, Some(true)), (to, None), (to, None), (to, Some(false))];
        assert_eq!(asked(&mut bench, &slipped), [], "{from}");
        bench.settle();
    }
    bench.press_right(x, y);
    assert!(app_ui_kit::menu::any_open(&bench.harness.ctx), "the menu of the comps is still there");
}

#[test]
fn the_edges_change_the_size_until_it_fills_the_screen() {
    use ResizeDirection::{East, North, NorthEast, SouthWest, West};
    let mut bench = Bench::with(&["comp.new"]);
    let places = [
        ([1.0, 400.0], West),
        ([1598.0, 400.0], East),
        ([700.0, 1.0], North),
        ([1597.0, 3.0], NorthEast),
        ([3.0, 897.0], SouthWest),
    ];
    for ([x, y], way) in places {
        assert_eq!(click(&mut bench, x, y), [ViewportCommand::BeginResize(way)]);
    }
    maximized(&mut bench, true);
    assert_eq!(click(&mut bench, 1.0, 400.0), []);
}

#[test]
fn a_window_over_the_panels_stays_when_he_moves_the_app() {
    let mut bench = Bench::with(&["app.settings"]);
    let words = app_labels::text("settings.title");
    assert!(bench.find(words).is_some(), "{words}");
    click(&mut bench, EMPTY[0], EMPTY[1]);
    assert!(bench.find(words).is_some());
    bench.press(EMPTY[0], 880.0);
    assert!(bench.find(words).is_none(), "a click beside it still closes it");
}

#[test]
fn there_is_always_room_to_take_hold_of_the_window() {
    let mut bench = Bench::with(&["comp.new"; 8]);
    // One more layout than he has from the start.
    bench.window().desk.run("layout.save_as_new");
    bench.settle();
    bench.key(egui::Modifiers::NONE, egui::Key::Enter);
    for wide in [1600.0, 900.0, tokens::WINDOW_LEAST[0]] {
        bench.harness.set_size(vec2(wide, 600.0));
        bench.settle();
        bench.picture(&format!("frame_{wide}"));
        // Just before the first layout, or the arrow in front of them.
        let names = bench.window().shell.layouts();
        let first = names.iter().filter_map(|n| bench.find(n)).map(|at| at.x).fold(wide, f32::min);
        let from = egui::pos2(first - if wide < 700.0 { 90.0 } else { 60.0 }, 20.0);
        let to = from + vec2(12.0, 4.0);
        let moved = [(from, None), (from, Some(true)), (to, None), (to, None), (to, Some(false))];
        assert_eq!(asked(&mut bench, &moved), [ViewportCommand::StartDrag], "{wide}");
        bench.settle();
    }
}
