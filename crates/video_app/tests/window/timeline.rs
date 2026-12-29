//! The timeline, with the pointer and the keys.

use crate::bench::Bench;
use app_commands::TimelineTool;
use app_project::{Address, Layer, LayerKind, Name, Span, Thing, Value};
use app_time::Frame;
use egui::{Key, Modifiers, PointerButton};
use std::sync::Arc;

/// Three solids of 100 frames after each other in time, each on a track of its own. The lowest is at y 838 or so when
/// the whole comp is shown; ask [`middle`].
pub fn three() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid", "layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let layers: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    let done = app.store.edit("test", app_project::Place::default(), |e| {
        for (i, layer) in layers.iter().enumerate() {
            let start = Frame(40 * i as i64);
            e.layer(*layer)?.span = Span { start, end: start + Frame(100) };
        }
        Ok(())
    });
    done.unwrap();
    app.pick([]);
    bench.settle();
    bench
}

pub fn layers(bench: &mut Bench) -> Vec<Arc<Layer>> {
    bench.window().desk.app.comp().unwrap().draw_order().into_iter().cloned().collect()
}

pub fn span(bench: &mut Bench, number: usize) -> [i64; 2] {
    let span = layers(bench)[number].span;
    [span.start.0, span.end.0]
}

/// Where a frame is on the screen while the whole comp of 250 frames is shown.
pub fn x(frame: i64) -> f32 {
    309.0 + frame as f32 * 1262.0 / 250.0
}

/// The middle of a track, counted from the lowest, of three.
pub fn y(number: usize) -> f32 {
    839.0 - 48.0 * number as f32
}

#[test]
fn what_it_looks_like() {
    let mut bench = three();
    bench.picture("timeline_three");
    bench.press(x(100), y(1));
    let layer = layers(&mut bench)[1].id;
    let app = &mut bench.window().desk.app;
    assert_eq!(app.session.picked.iter().copied().collect::<Vec<_>>(), [layer]);
    let at = Address::new(Thing::Layer(layer), "position");
    app.open_value(layer, &at);
    app.open_value(layer, &Address::new(Thing::Layer(layer), "rotation"));
    app.open_value(layer, &Address::new(Thing::Layer(layer), "opacity"));
    app.go_to(Frame(60));
    app.toggle_key(&at).unwrap();
    app.go_to(Frame(100));
    app.set_value(&at, |_| Value::Pair([100.0, 200.0])).unwrap();
    bench.picture("timeline_values");
    bench.window().desk.run("timeline.groups");
    bench.window().desk.run("layer.group_new");
    bench.picture("timeline_groups");
    bench.window().desk.run("layer.group_solo");
    bench.picture("timeline_solo");
}

#[test]
fn a_clip_is_trimmed_at_its_end_and_the_right_button_puts_it_back() {
    let mut bench = three();
    bench.carry([x(100) - 3.0, y(0)], [x(70) - 3.0, y(0)]);
    bench.picture("timeline_trim");
    bench.let_go([x(70) - 3.0, y(0)]);
    assert_eq!(span(&mut bench, 0), [0, 70]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(span(&mut bench, 0), [0, 100]);
    bench.carry([x(100) - 3.0, y(0)], [x(70) - 3.0, y(0)]);
    bench.click(PointerButton::Secondary, egui::pos2(x(70), y(0)));
    bench.let_go([x(70) - 3.0, y(0)]);
    assert_eq!(span(&mut bench, 0), [0, 100]);
}

#[test]
fn all_picked_clips_move_together_in_one_step() {
    let mut bench = three();
    bench.window().desk.run("layer.select_all");
    bench.carry([x(60), y(0)], [x(80), y(0)]);
    bench.picture("timeline_move");
    bench.let_go([x(80), y(0)]);
    assert_eq!([0, 1, 2].map(|n| span(&mut bench, n)[0]), [20, 60, 100]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!([0, 1, 2].map(|n| span(&mut bench, n)[0]), [0, 40, 80]);
}

#[test]
fn g_moves_without_a_button_and_takes_a_number() {
    let mut bench = three();
    bench.press(x(60), y(0));
    bench.key(Modifiers::NONE, Key::G);
    bench.point(x(90), y(0));
    bench.write("12");
    bench.picture("timeline_g");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(span(&mut bench, 0), [12, 112]);
    bench.key(Modifiers::NONE, Key::G);
    bench.point(x(190), y(0));
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(span(&mut bench, 0), [12, 112]);
}

#[test]
fn the_razor_cuts_where_he_clicks_and_v_goes_back_to_selection() {
    let mut bench = three();
    bench.point(x(60), y(0));
    bench.key(Modifiers::NONE, Key::C);
    assert_eq!(bench.window().desk.app.session.timeline.tool, TimelineTool::Razor);
    bench.point(x(50), y(0));
    bench.picture("timeline_razor");
    bench.press(x(50), y(0));
    assert_eq!(layers(&mut bench).len(), 4);
    bench.key(Modifiers::NONE, Key::V);
    assert_eq!(bench.window().desk.app.session.timeline.tool, TimelineTool::Select);
}

#[test]
fn one_more_track_moves_nothing_he_sees() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let first = layers(&mut bench)[0].id;
    let place = |bench: &mut Bench| {
        let clip = |y: &f32| {
            bench.press(x(60), *y);
            bench.window().desk.app.session.picked.iter().eq([&first])
        };
        (690..880).step_by(4).map(|y| y as f32).filter(clip).collect::<Vec<_>>()
    };
    let before = place(&mut bench);
    assert!(!before.is_empty());
    bench.window().desk.run("layer.new_solid");
    bench.settle();
    assert_eq!(place(&mut bench), before);
}

#[test]
fn a_box_picks_the_clips_it_touches() {
    let mut bench = three();
    bench.carry([x(160), y(0)], [x(120), y(1)]);
    bench.picture("timeline_box");
    bench.let_go([x(120), y(1)]);
    let picked = bench.window().desk.app.session.picked.clone();
    let there: Vec<_> = layers(&mut bench).iter().map(|l| picked.contains(&l.id)).collect();
    assert_eq!(there, [false, true, false]);
}

#[test]
fn a_track_is_carried_to_another_place_with_what_is_on_it() {
    let mut bench = three();
    let first = layers(&mut bench)[0].id;
    bench.carry([150.0, y(0)], [150.0, y(2) - 10.0]);
    bench.picture("timeline_sort");
    bench.let_go([150.0, y(2) - 10.0]);
    assert_eq!(layers(&mut bench)[2].id, first);
}

#[test]
fn the_playhead_follows_the_pointer_in_the_ruler_and_the_ends_can_be_dragged() {
    let mut bench = three();
    bench.drag([x(100), 675.0], [x(125), 675.0]);
    assert_eq!(bench.window().desk.app.session.frame, Frame(125));
    bench.drag([x(250), 675.0], [x(200), 675.0]);
    let range = bench.window().desk.app.comp().unwrap().range;
    assert_eq!(range.end, Frame(200));
    assert_eq!(bench.window().desk.app.session.frame, Frame(125));
}

#[test]
fn values_are_found_opened_and_kept() {
    let mut bench = three();
    bench.window().desk.run("layer.select_all");
    bench.point(x(60), y(0));
    bench.key(Modifiers::SHIFT, Key::A);
    bench.picture("timeline_search");
    bench.write(app_labels::text("param.rotation"));
    bench.key(Modifiers::NONE, Key::Enter);
    let all = layers(&mut bench);
    let app = &bench.window().desk.app;
    assert!(all.iter().all(|l| app.is_value_open(l.id, &Address::new(Thing::Layer(l.id), "rotation"))));
    bench.window().desk.run("timeline.save_search");
    assert_eq!(bench.window().desk.app.searches.len(), 1);
    bench.picture("timeline_saved_search");
}

#[test]
fn a_keyframe_is_carried_in_its_row_and_twice_on_it_goes_there() {
    let mut bench = three();
    let layer = layers(&mut bench)[0].id;
    let at = Address::layer(layer, "position");
    let app = &mut bench.window().desk.app;
    app.pick([layer]);
    app.go_to(Frame(50));
    app.toggle_key(&at).unwrap();
    app.open_value(layer, &at);
    app.go_to(Frame(0));
    let frame = |bench: &mut Bench| bench.window().desk.app.store.project().prop(&at).unwrap().keys[0].frame;
    // The row opens under the clip, which stays where it is.
    let row = y(0) + 35.0;
    bench.settle();
    bench.drag([x(50), row], [x(70), row]);
    assert_eq!(frame(&mut bench), Frame(70));
    bench.press_twice(x(70), row);
    assert_eq!(bench.window().desk.app.session.frame, Frame(70));
    bench.key(Modifiers::NONE, Key::S);
    bench.write("2");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.key(Modifiers::NONE, Key::X);
    assert!(bench.window().desk.app.store.project().prop(&at).unwrap().keys.is_empty());
    assert_eq!(layers(&mut bench).len(), 3, "the key went, not the clip");
}

#[test]
fn markers_stand_in_the_ruler_and_are_moved_there() {
    let mut bench = three();
    bench.press(x(60), 670.0);
    bench.key(Modifiers::SHIFT, Key::M);
    let markers = |bench: &mut Bench| bench.window().desk.app.comp().unwrap().markers.clone();
    assert_eq!(markers(&mut bench)[0].frame, Frame(60));
    bench.drag([x(60), 677.0], [x(90), 677.0]);
    assert_eq!(markers(&mut bench)[0].frame, Frame(90));
    assert_eq!(bench.window().desk.app.session.frame, Frame(60), "the playhead stays");
    bench.press_right(x(90), 677.0);
    bench.picture("timeline_marker_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_right(x(30), 670.0);
    bench.picture("timeline_ruler_menu");
}

#[test]
fn ripple_takes_the_clips_after_it_along_and_slip_leaves_them() {
    let mut bench = three();
    let app = &mut bench.window().desk.app;
    let all: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| (l.id, l.track)).collect();
    let done = app.store.edit("test", app_project::Place::default(), |e| {
        let second = e.layer(all[1].0)?;
        (second.track, second.span) = (all[0].1, Span { start: Frame(100), end: Frame(160) });
        Ok(())
    });
    done.unwrap();
    bench.close_tracks();
    bench.point(x(60), y(0));
    bench.key(Modifiers::NONE, Key::B);
    bench.carry([x(90), y(0)], [x(70), y(0)]);
    bench.picture("timeline_ripple");
    bench.let_go([x(70), y(0)]);
    let on = |bench: &mut Bench, id| {
        let span = bench.window().desk.app.store.project().layer(id).unwrap().span;
        [span.start.0, span.end.0]
    };
    assert_eq!((on(&mut bench, all[0].0), on(&mut bench, all[1].0)), ([0, 80], [80, 140]));
    bench.key(Modifiers::NONE, Key::Y);
    bench.carry([x(40), y(0)], [x(20), y(0)]);
    bench.picture("timeline_slip");
    bench.let_go([x(20), y(0)]);
    assert_eq!(on(&mut bench, all[0].0), [0, 80]);
}

#[test]
fn an_effect_has_its_own_rows_that_open_with_a_click() {
    let mut bench = three();
    bench.press(x(60), y(0));
    bench.window().desk.run("effect.gaussian_blur");
    let layer = layers(&mut bench)[0].clone();
    let app = &mut bench.window().desk.app;
    let item = layer.items.of(app_project::Family::Effect)[0].id;
    let group = app_commands::value_rows::RowGroup::Part(item);
    app.open_group(layer.id, group, false);
    let label = "blue";
    app.set_label(Some(label)).unwrap();
    bench.picture("timeline_effect_closed");
    bench.press(120.0, y(0) + 35.0);
    assert!(bench.window().desk.app.is_group_open(layer.id, group));
    bench.picture("timeline_effect_open");
}

#[test]
fn a_right_click_on_a_clip_a_track_and_beside_them_opens_their_menus() {
    let mut bench = three();
    bench.press_right(x(60), y(0));
    bench.picture("timeline_clip_menu");
    assert_eq!(bench.window().desk.app.session.picked.len(), 1);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_right(100.0, y(1));
    bench.picture("timeline_track_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_right(x(200), y(0));
    bench.picture("timeline_empty_menu");
}

#[test]
fn layers_carried_onto_the_groups_make_a_group() {
    let mut bench = three();
    bench.window().desk.run("timeline.groups");
    bench.settle();
    bench.carry([1450.0, 876.0], [1450.0, 720.0]);
    bench.picture("timeline_to_group");
    bench.let_go([1450.0, 720.0]);
    let groups = bench.window().desk.app.comp().unwrap().groups.clone();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].layers.len(), 1);
}

#[test]
fn effects_are_sorted_by_dragging_their_rows() {
    let mut bench = three();
    bench.press(x(60), y(0));
    for effect in ["effect.gaussian_blur", "effect.curves", "effect.glow"] {
        bench.window().desk.run(effect);
    }
    let layer = layers(&mut bench)[0].clone();
    let effects = layer.items.of(app_project::Family::Effect);
    // The one in the middle has no row here, and stays in the middle.
    let middle = app_commands::value_rows::RowGroup::Part(effects[1].id);
    bench.window().desk.app.close_group(layer.id, middle);
    bench.settle();
    let order = |bench: &mut Bench| {
        let now = layers(bench)[0].clone();
        now.items.of(app_project::Family::Effect).iter().map(|e| e.id).collect::<Vec<_>>()
    };
    let before = order(&mut bench);
    bench.carry([200.0, 866.0], [200.0, 892.0]);
    bench.picture("timeline_effects_sort");
    bench.let_go([200.0, 892.0]);
    assert_eq!(order(&mut bench), [before[2], before[1], before[0]]);
}

fn picked(bench: &mut Bench) -> usize {
    bench.window().desk.app.session.picked.len()
}

#[test]
fn a_press_on_the_solo_button_does_not_reach_the_clip_under_it() {
    let mut bench = three();
    bench.press(x(100), y(1));
    bench.window().desk.run("layer.solo");
    bench.settle();
    bench.window().desk.app.session.timeline.tool = TimelineTool::Razor;
    // The button that ends it stands in the lower right corner of the clips.
    bench.press(1560.0, 873.0);
    assert!(!bench.window().desk.app.is_solo());
    assert_eq!((layers(&mut bench).len(), picked(&mut bench)), (3, 1));
}

#[test]
fn a_box_that_is_dropped_puts_back_what_was_picked() {
    let mut bench = three();
    bench.window().desk.run("layer.select_all");
    bench.settle();
    bench.carry([x(240), y(0)], [x(170), y(1)]);
    assert_eq!(picked(&mut bench), 0);
    bench.click(PointerButton::Secondary, egui::pos2(x(170), y(1)));
    bench.let_go([x(170), y(1)]);
    assert_eq!(picked(&mut bench), 3);
}

#[test]
fn a_number_after_g_is_frames_and_with_y_tracks() {
    let mut bench = three();
    bench.press(x(60), y(0));
    let track = |bench: &mut Bench| {
        let comp = bench.window().desk.app.comp().unwrap().clone();
        let layer = bench.window().desk.app.session.active.and_then(|l| comp.layer(l)).unwrap().clone();
        (layer.span.start.0, comp.tracks.iter().position(|t| t.id == layer.track).unwrap())
    };
    bench.key(Modifiers::NONE, Key::G);
    bench.point(x(80), y(2));
    bench.write("-10");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(track(&mut bench), (-10, 0), "the pointer over another track does not matter");
    bench.key(Modifiers::NONE, Key::G);
    bench.key(Modifiers::NONE, Key::Y);
    bench.write("4");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(track(&mut bench), (-10, 4));
}

#[test]
fn a_marker_at_the_start_is_dragged_and_not_the_start() {
    let mut bench = three();
    bench.window().desk.app.mark_comp(Frame(0)).unwrap();
    bench.settle();
    bench.drag([x(0), 676.0], [x(50), 676.0]);
    let comp = bench.window().desk.app.comp().unwrap().clone();
    assert_eq!((comp.markers[0].frame, comp.range.start), (Frame(50), Frame(0)));
}

#[test]
fn a_click_beside_the_keyframes_keeps_all_picked_and_twice_on_the_picture_opens_the_colour() {
    let mut bench = three();
    bench.window().desk.run("layer.select_all");
    let layer = layers(&mut bench)[0].id;
    let at = Address::new(Thing::Layer(layer), "opacity");
    bench.window().desk.app.open_value(layer, &at);
    bench.settle();
    bench.press(x(200), 875.0);
    assert_eq!((picked(&mut bench), bench.window().desk.app.session.active), (3, Some(layer)));
    bench.press_twice(x(0) + 36.0, y(0));
    bench.picture("timeline_clip_colour");
    assert_eq!(picked(&mut bench), 3, "all of them get the colour");
}

#[test]
fn a_clip_pulled_onto_a_field_for_a_layer_is_what_it_points_at() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_camera"]);
    let camera = bench.window().desk.app.selected()[0].id;
    let look_at = app_project::Address::layer(camera, "look_at");
    let points_at = |bench: &mut Bench| {
        let app = &bench.window().desk.app;
        app.eval().value(&look_at, app.now().unwrap())
    };
    let starts = |bench: &mut Bench| -> Vec<_> {
        bench.window().desk.app.comp().unwrap().layers().map(|l| (l.id, l.span.start)).collect()
    };
    let (none, before) = (points_at(&mut bench), starts(&mut bench));
    let (solid, _) = before.iter().copied().find(|(id, _)| *id != camera).unwrap();
    bench.carry([900.0, 814.0], [1540.0, 365.0]);
    bench.picture("clip_to_field");
    assert_eq!(bench.window().desk.app.selected()[0].id, camera, "the field is still there");
    bench.let_go([1540.0, 365.0]);
    let points = Some(app_project::Value::Ref(Some(app_project::Thing::Layer(solid))));
    assert_eq!(points_at(&mut bench), points);
    assert_eq!(starts(&mut bench), before, "it did not move");
    bench.window().desk.run("edit.undo");
    assert_eq!(points_at(&mut bench), none, "one step");
    // In the timeline it is moved as ever.
    bench.drag([900.0, 814.0], [1000.0, 814.0]);
    assert_ne!(starts(&mut bench), before);
}

#[test]
fn the_keys_of_a_mask_stand_under_each_effect_that_uses_it() {
    let mut bench = Bench::with(&["layer.new_solid", "mask.new"]);
    let app = &mut bench.window().desk.app;
    let (first, mask) = (app.session.active.unwrap(), app.active_mask().unwrap());
    let add = |e: &mut app_project::Edit<'_>| e.add_item(Thing::Mask(mask), app_project::Family::Shape, "outline");
    let shape = app.store.edit("t", app.place(), add).unwrap();
    bench.window().desk.run("layer.new_solid");
    let app = &mut bench.window().desk.app;
    app.link_drawn(mask).unwrap();
    let second = app.session.active.unwrap();
    app.toggle_key(&Address::new(Thing::Item(shape), "size")).unwrap();
    for layer in [first, second] {
        let project = app.store.project();
        let effect = project.layer(layer).unwrap().items.of(app_project::Family::Effect)[0].id;
        app.open_group(layer, app_commands::value_rows::RowGroup::Part(effect), true);
    }
    app.session.timeline.rows.values_mut().for_each(|r| assert!(!r.is_empty()));
    bench.picture("timeline_mask_keys");
}

#[test]
fn nothing_else_begins_while_copies_hang_on_the_pointer() {
    let mut bench = three();
    let app = &mut bench.window().desk.app;
    let all: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    app.pick(all);
    bench.point(x(60), 838.0);
    bench.window().desk.run("km.duplicate_move");
    bench.settle();
    let busy = |bench: &mut Bench| bench.window().desk.why_not("layer.scale").is_some_and(|why| why.0 == "busy");
    assert!(busy(&mut bench), "scaling in the viewer began too, and each kept the pointer from the other");
    bench.window().desk.run("layer.scale");
    bench.harness.step();
    bench.harness.key_press(Key::Escape);
    bench.settle();
    assert!(!busy(&mut bench));
    assert_eq!(layers(&mut bench).len(), 3);
}

#[test]
fn the_menu_of_the_ruler_opens_on_the_ends_too() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    for x in [900.0, 1569.0, 311.0] {
        bench.press_right(x, 663.0);
        assert!(app_ui_kit::menu::any_open(&bench.harness.ctx), "at {x}");
        bench.picture(&format!("ruler_menu_{x}"));
        bench.key(egui::Modifiers::NONE, egui::Key::Escape);
    }
}

#[test]
fn a_press_beside_the_timeline_leaves_the_copy_where_the_clip_is() {
    let mut bench = three();
    bench.press(x(60), y(1));
    bench.point(x(60), y(1));
    bench.window().desk.run("km.duplicate_move");
    bench.settle();
    let names = bench.window().shell.panels();
    let viewer = names.iter().find(|(p, _)| *p == app_commands::keys::Panel::Viewer).unwrap().1;
    bench.press(viewer.left() + 40.0, viewer.bottom() - 40.0);
    let all = layers(&mut bench);
    assert_eq!(all.len(), 4);
    let [first, second] = all.iter().filter(|l| l.span.start == Frame(40)).collect::<Vec<_>>()[..] else {
        panic!("the copy is somewhere else: {all:?}")
    };
    assert_eq!(first.span, second.span);
    // Without copies it all goes back.
    bench.press(x(20), y(0));
    bench.key(Modifiers::NONE, Key::G);
    bench.point(x(120), y(0));
    bench.press(viewer.left() + 40.0, viewer.bottom() - 40.0);
    assert_eq!(span(&mut bench, 0), [0, 100]);
    assert!(!bench.window().desk.app.store.is_dragging());
}

#[test]
fn ctrl_adds_to_what_is_picked_with_the_edit_tools_too() {
    let mut bench = three();
    bench.press(x(60), y(0));
    for tool in [TimelineTool::Ripple, TimelineTool::Roll, TimelineTool::Slip, TimelineTool::Slide] {
        bench.window().desk.app.session.timeline.tool = tool;
        bench.held(Modifiers::CTRL);
        bench.press(x(100), y(1));
        bench.held(Modifiers::NONE);
        assert_eq!(picked(&mut bench), 2, "{tool:?}");
        bench.window().desk.app.session.timeline.tool = TimelineTool::Select;
        bench.press(x(20), y(0));
        bench.press(x(230), y(0));
        bench.press(x(20), y(0));
    }
}

#[test]
fn hundreds_of_layers_that_are_all_picked_stay_quick() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let comp = app.comp().unwrap().id;
    let many = app.store.edit("test", app_project::Place::default(), |e| {
        let span = Span { start: Frame(0), end: Frame(100) };
        (0..600)
            .map(|_| {
                let track = e.add_track(comp, None)?;
                e.add_layer(comp, track, span, LayerKind::Empty, Name::Word("test".into()))
            })
            .collect::<Result<Vec<_>, _>>()
    });
    app.pick(many.unwrap());
    bench.settle();
    // The quickest of some, for others may keep the machine busy.
    let times = (0..10).map(|_| {
        let start = std::time::Instant::now();
        bench.harness.step();
        start.elapsed().as_secs_f64()
    });
    let each = times.fold(f64::MAX, f64::min);
    assert!(each < 0.1, "{each} s for a picture of the window");
}

#[test]
fn while_he_plays_nothing_else_is_made_that_can_wait() {
    let folder = std::env::temp_dir().join(format!("create_play_{}", std::process::id()));
    let mut bench = Bench::open_in(Some(folder.clone()));
    for command in ["layer.new_solid", "edit.deselect"] {
        bench.window().desk.run(command);
    }
    let waits = |bench: &mut Bench| bench.window().desk.app.files.copies().unwrap().is_paused();
    // The small picture of the comp in Properties: a new one is another texture.
    let small = |bench: &mut Bench| {
        let desk = &bench.window().desk;
        desk.thumbs.last_of_comp(desk.app.comp().unwrap().id).map(|t| t.picture.id())
    };
    bench.until("the first small picture", |b| small(b).is_some());
    let layer = bench.window().desk.app.comp().unwrap().draw_order()[0].id;
    let at = Address::new(Thing::Layer(layer), "position");
    for (frame, x) in [(0, 0.0), (100, 1900.0)] {
        let app = &mut bench.window().desk.app;
        let key = |e: &mut app_project::Edit<'_>| e.set_key(&at, Frame(frame), &Value::Pair([x, 500.0]));
        app.store.edit("test", app_project::Place::default(), key).unwrap();
    }
    assert!(!waits(&mut bench));
    bench.window().desk.app.session.playing = true;
    bench.settle();
    assert!(waits(&mut bench));
    // One that was on its way when he began may still come.
    std::thread::sleep(std::time::Duration::from_millis(300));
    bench.settle();
    let before = small(&mut bench);
    bench.settle();
    assert_eq!(small(&mut bench), before);
    bench.window().desk.app.session.playing = false;
    bench.harness.step();
    assert!(!waits(&mut bench));
    bench.until("a small picture of where he stopped", |b| small(b) != before);
    drop(bench);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_view_turns_like_a_page_when_the_playhead_goes_out_of_it() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let line = |bench: &mut Bench, name: &str| {
        let seen = bench.picture(name);
        let is_line = |x: &u32| {
            (850..890).all(|y| {
                let [r, g, b] = seen.at(*x, y);
                b > 200 && r > 120 && g < 190
            })
        };
        (200..1600).find(is_line)
    };
    bench.point(300.0, 800.0);
    for _ in 0..12 {
        bench.wheel(1.0, Modifiers::NONE);
    }
    bench.window().desk.app.go_to(Frame(200));
    bench.settle();
    let after = line(&mut bench, "followed_there");
    assert!(after.is_some());
    bench.window().desk.app.go_to(Frame(199));
    bench.settle();
    let step = line(&mut bench, "followed_a_step");
    assert!(step < after, "still in it: the view stands still");
    bench.window().desk.app.go_to(Frame(0));
    bench.settle();
    assert!(line(&mut bench, "followed_back").is_some());
}

#[test]
fn what_stops_a_clip_has_an_edge_while_he_holds_it() {
    let mut bench = three();
    let app = &mut bench.window().desk.app;
    let track = app.comp().unwrap().tracks[1].id;
    app.store
        .edit("test", app_project::Place::default(), |e| {
            e.track(track)?.locked = true;
            Ok(())
        })
        .unwrap();
    let red = |bench: &mut Bench, name: &str| {
        let seen = bench.picture(name);
        let is_red = |(x, y): &(u32, u32)| {
            let [r, g, b] = seen.at(*x, *y);
            r > 220 && (120..170).contains(&g) && (80..130).contains(&b)
        };
        (300..1590).flat_map(|x| (700..890).map(move |y| (x, y))).filter(is_red).count()
    };
    bench.carry([x(50), y(0)], [x(50), y(1)]);
    assert!(red(&mut bench, "stopped_by_a_track") > 200);
    bench.let_go([x(50), y(1)]);
    assert_eq!(red(&mut bench, "not_stopped"), 0);
}

#[test]
fn a_click_marks_a_gap_and_x_closes_it() {
    let mut bench = three();
    let starts = |bench: &mut Bench| [0, 1, 2].map(|n| layers(bench)[n].span.start.0);
    bench.press(x(20), y(1));
    bench.picture("timeline_gap");
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 1);
    bench.held(Modifiers::SHIFT);
    bench.press(x(20), y(2));
    bench.held(Modifiers::NONE);
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 2);
    bench.key(Modifiers::NONE, Key::X);
    assert_eq!(starts(&mut bench), [0, 0, 0]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(starts(&mut bench), [0, 40, 80], "one step");
    bench.press(x(245), y(1));
    assert!(bench.window().desk.app.picked_gaps().is_empty(), "nothing comes after it");
    bench.press(x(20), y(1));
    bench.key(Modifiers::NONE, Key::Delete);
    assert_eq!(starts(&mut bench), [0, 0, 80]);
    bench.key(Modifiers::CTRL, Key::Z);
    bench.press_right(x(20), y(2));
    bench.picture("timeline_gap_menu");
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 1);
    bench.key(Modifiers::NONE, Key::Escape);
    // With a clip picked the menu leaves it picked, and still closes the gap.
    bench.press(x(60), y(0));
    bench.press_right(x(20), y(2));
    assert_eq!(bench.window().desk.app.session.picked.len(), 1);
    bench.choose("command.layer.close_gap");
    assert_eq!(starts(&mut bench), [0, 40, 0]);
}

#[test]
fn picked_tracks_follow_and_a_clip_in_the_way_is_shown() {
    let mut bench = three();
    // A click on the name of a track picks it with its clips.
    bench.press(100.0, y(1));
    bench.held(Modifiers::SHIFT);
    bench.press(100.0, y(2));
    bench.held(Modifiers::NONE);
    bench.press(x(20), y(1));
    assert!(bench.window().desk.app.session.picked.is_empty());
    assert_eq!(bench.window().desk.app.picked_tracks().len(), 2);
    bench.picture("timeline_gap_tracks");
    bench.key(Modifiers::NONE, Key::X);
    assert_eq!([0, 1, 2].map(|n| layers(&mut bench)[n].span.start.0), [0, 0, 40]);
    bench.key(Modifiers::CTRL, Key::Z);
    // A clip on the other track that begins in the gap has no room for the one after it.
    let app = &mut bench.window().desk.app;
    let top = app.comp().unwrap().tracks[2].id;
    let comp = app.session.comp.unwrap();
    let span = Span { start: Frame(10), end: Frame(75) };
    let done = app
        .store
        .edit("test", app_project::Place::default(), |e| e.add_layer(comp, top, span, LayerKind::Solid, Name::Source));
    done.unwrap();
    bench.close_tracks();
    bench.press(100.0, y(1));
    bench.held(Modifiers::SHIFT);
    bench.press(100.0, y(2));
    bench.held(Modifiers::NONE);
    bench.press(x(20), y(1));
    bench.picture("timeline_gap_in_the_way");
    let before = bench.window().desk.app.store.project().clone();
    bench.key(Modifiers::NONE, Key::X);
    assert!(bench.window().desk.app.store.project().same_content(&before));
}
