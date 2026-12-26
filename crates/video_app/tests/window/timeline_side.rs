//! The panel beside the clips: the map, and the list of markers.

use crate::bench::Bench;
use crate::timeline::{layers, three};
use app_commands::SideTab;
use app_commands::keys::Panel;
use app_time::Frame;
use egui::PointerButton;

/// Thirty clips on thirty tracks, one after the other and some longer than others, and the panel at the side on its map.
fn many() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"; 30]);
    let app = &mut bench.window().desk.app;
    let layers: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    let place = app.place();
    let ends = |n: usize| (Frame(n as i64 * 8), Frame((n as i64 * 8 + 10 + (n as i64 * 37 % 90)).min(250)));
    let colors = app_ui_kit::tokens::LABELS;
    app.store
        .edit("t", place, |e| {
            layers.iter().enumerate().try_for_each(|(n, l)| {
                let layer = e.layer(*l)?;
                (layer.span.start, layer.span.end) = ends(n);
                layer.color = Some(colors[n / 3 % colors.len()].0.into());
                Ok(())
            })
        })
        .unwrap();
    app.pick([]);
    bench.window().desk.run("timeline.side_map");
    bench.settle();
    bench
}

fn timeline(bench: &mut Bench) -> egui::Rect {
    bench.window().shell.panels().into_iter().find(|(p, _)| *p == Panel::Timeline).unwrap().1
}

/// Where the map is: its corner under the head of the panel, and its size.
fn map(bench: &mut Bench) -> egui::Rect {
    let panel = timeline(bench);
    let width = app_ui_kit::tokens::SIDE_WIDTH;
    let (right, top) = (panel.right() - app_ui_kit::tokens::ICON_TABS, panel.top() + 28.0);
    egui::Rect::from_min_max(egui::pos2(panel.right() - width, top), egui::pos2(right, panel.bottom())).shrink(9.0)
}

#[test]
fn a_click_in_the_map_goes_to_the_layer_and_picks_it() {
    let mut bench = many();
    bench.picture("timeline_map");
    let map = map(&mut bench);
    let picked = |bench: &mut Bench| bench.window().desk.app.session.picked.iter().copied().collect::<Vec<_>>();
    let all = layers(&mut bench);
    // It is higher than the panel, and stands where the timeline does.
    bench.press(map.left() + map.width() * 4.0 / 250.0, map.bottom() - 3.0);
    assert_eq!(picked(&mut bench), [all[0].id]);
    assert_eq!(bench.window().desk.app.session.frame, Frame(0), "the playhead stays");
    // The topmost was far above what he saw. Now it is there to be clicked.
    let top = [map.left() + map.width() * 238.0 / 250.0, map.top() + 3.0];
    bench.press(top[0], top[1]);
    assert_eq!(picked(&mut bench), [all[29].id]);
    bench.picture("timeline_map_went");
    bench.window().desk.app.pick([]);
    bench.press(1255.0, 717.0);
    assert_eq!(picked(&mut bench), [all[29].id]);
}

#[test]
fn pulling_the_map_moves_the_timeline_and_the_right_button_takes_it_back() {
    let mut bench = many();
    let map = map(&mut bench);
    let low = [map.left() + 6.0, map.bottom() - 4.0];
    bench.press(low[0], low[1]);
    bench.picture("timeline_map_low");
    let high = [map.left() + 6.0, map.top() + 30.0];
    bench.carry(low, high);
    let pulled = bench.picture("timeline_map_pulled").at(1235, 717);
    bench.click(PointerButton::Secondary, egui::pos2(high[0], high[1]));
    let back = bench.picture("timeline_map_back").at(1235, 717);
    assert_ne!(back, pulled, "the topmost clip is out of sight again");
    bench.let_go(high);
}

#[test]
fn what_solo_hides_is_still_in_the_map() {
    let mut bench = many();
    let some = layers(&mut bench)[3..6].iter().map(|l| l.id).collect::<Vec<_>>();
    bench.window().desk.app.pick(some);
    bench.window().desk.run("layer.solo");
    let map = map(&mut bench);
    let hidden =
        bench.picture("timeline_map_solo").at((map.left() + map.width() * 236.0 / 250.0) as u32, map.top() as u32 + 3);
    let empty = bench.picture("timeline_map_solo").at(map.left() as u32 + 20, map.top() as u32 + 3);
    assert_ne!(hidden, empty, "the topmost is still there");
}

#[test]
fn the_pages_beside_the_clips_are_chosen_with_their_icons() {
    let mut bench = many();
    let side = |bench: &mut Bench| bench.window().desk.app.session.timeline.side;
    let panel = timeline(&mut bench);
    let icon = |n: f32| [panel.right() - 16.0, panel.top() + 28.0 + 16.0 + 28.0 * n];
    for (n, tab) in [(2.0, SideTab::Markers), (1.0, SideTab::Groups), (0.0, SideTab::Map)] {
        let [x, y] = icon(n);
        bench.press(x, y);
        assert_eq!(side(&mut bench), tab);
    }
}

#[test]
fn a_click_on_a_marker_in_the_list_takes_the_playhead_there() {
    let mut bench = three();
    for frame in [40, 200] {
        bench.window().desk.app.go_to(Frame(frame));
        bench.window().desk.run("km.marker");
    }
    bench.window().desk.run("timeline.side_markers");
    bench.picture("timeline_markers");
    let map = map(&mut bench);
    bench.press(map.left() + 60.0, map.top() + 3.0);
    assert_eq!(bench.window().desk.app.session.frame, Frame(40));
    assert_eq!(bench.window().desk.app.picked_markers().len(), 1);
}

#[test]
fn a_marker_on_a_hidden_layer_is_in_the_list_and_twice_on_a_name_changes_it() {
    let mut bench = three();
    let all = layers(&mut bench);
    bench.window().desk.app.pick([all[0].id]);
    bench.window().desk.app.go_to(Frame(20));
    bench.window().desk.run("km.marker");
    bench.window().desk.app.pick([all[2].id]);
    bench.window().desk.run("layer.solo");
    bench.window().desk.run("timeline.side_markers");
    assert!(bench.window().desk.app.shown_markers().is_empty());
    assert_eq!(bench.window().desk.app.all_markers().len(), 1);
    bench.settle();
    bench.picture("timeline_markers_hidden");
    let map = map(&mut bench);
    bench.press_twice(map.left() + 36.0, map.top() + 3.0);
    bench.write("Intro");
    bench.key(egui::Modifiers::NONE, egui::Key::Enter);
    let name = bench.window().desk.app.all_markers()[0].name.clone();
    assert!(name.is_some(), "it has a name now");
    bench.picture("timeline_markers_named");
}
