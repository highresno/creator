//! The button he pulls a line from to make a value follow another stands beside what he sees of the value, never on its
//! name. A value with nothing to see has a stopwatch there.

use crate::bench::Bench;
use app_commands::ViewTool;
use app_commands::value_rows::value_groups;
use app_project::schema::Control;
use app_project::{Address, LayerId, Thing, Value};
use egui::{Key, Modifiers, PointerButton, Pos2, Rect, Sense, Shape, pos2, vec2};
use std::collections::BTreeSet;

fn place(bench: &mut Bench, panel: &str) -> Rect {
    let panels = bench.window().shell.panels();
    panels.into_iter().find(|(p, _)| p.code() == panel).unwrap().1
}

fn active(bench: &mut Bench) -> LayerId {
    bench.window().desk.app.session.active.unwrap()
}

/// The button on the row at this height: nothing else is as large and can only be dragged.
fn button(bench: &Bench, inside: Rect, y: f32) -> Option<Rect> {
    bench.harness.ctx.viewport(|v| {
        let mut all = v.prev_pass.widgets.layers().flat_map(|(_, all)| all);
        let is_whip = |r: Rect| (r.size() - vec2(16.0, 20.0)).length() < 0.1 && r.y_range().contains(y);
        all.find(|w| w.sense == Sense::drag() && is_whip(w.rect) && inside.contains(w.rect.center())).map(|w| w.rect)
    })
}

/// Every word in this place, and where it is seen.
fn words(bench: &Bench, inside: Rect) -> Vec<(String, Rect)> {
    let shown = bench.harness.output().shapes.iter().filter_map(|one| match &one.shape {
        Shape::Text(text) => {
            let seen = text.visual_bounding_rect().intersect(one.clip_rect);
            let is_here = seen.is_positive() && inside.contains(seen.center());
            is_here.then(|| (text.galley.text().to_owned(), seen))
        }
        _ => None,
    });
    shown.collect()
}

/// Points at every row of the panel, and looks at the button on each. Gives the values that had one.
fn look_at_all(bench: &mut Bench, panel: &str, column: f32) -> BTreeSet<String> {
    let inside = place(bench, panel);
    let inside = inside.with_max_x(inside.right().min(inside.left() + column));
    let (mut found, mut seen) = (BTreeSet::new(), BTreeSet::new());
    let mut y = inside.top() + 60.0;
    while y < inside.bottom() {
        y += 6.0;
        let x = if panel == "timeline" { inside.left() + 60.0 } else { inside.right() - 100.0 };
        bench.point(x, y);
        bench.harness.step();
        let Some(whip) = button(bench, inside, y) else { continue };
        if !seen.insert(whip.top().round() as i32) {
            continue;
        }
        bench.point(whip.center().x, whip.center().y);
        bench.harness.step();
        let desk = &bench.window().desk;
        let at = desk.app.session.pointed.value.clone();
        let at = at.unwrap_or_else(|| panic!("{panel}: the button at {whip} hides the value from the keys"));
        let spec = desk.app.store.project().spec(&at).unwrap().into_owned();
        assert!(spec.can_have_code(), "{}", spec.key);
        let row = Rect::from_x_y_ranges(inside.x_range(), whip.y_range());
        let words = words(bench, row);
        let sign = whip.shrink2(vec2(1.5, 3.0));
        // Beside a number "px" has the room it needs; words as long as in the test of the names are not made for it.
        let units = ["unit.pixels", "unit.decibel"].map(app_labels::text);
        for (word, rect) in words.iter().filter(|(w, _)| !units.contains(&w.as_str())) {
            assert!(!rect.intersects(sign), "{panel}, {}: {word} {rect} under {sign}", spec.key);
        }
        if spec.control() == Control::Color {
            // The tile ends where every field ends.
            let end = if panel == "properties" { inside.right() - 17.0 } else { whip.right() + 30.0 };
            assert!((end - 28.0 - whip.right() - 2.0).abs() < 2.0, "{}: {whip} {end}", spec.key);
        }
        if spec.control() == Control::StyledText {
            let begins = words.iter().map(|(_, r)| r.left()).filter(|l| *l > whip.right()).fold(f32::MAX, f32::min);
            assert!(begins - whip.right() < 6.0, "{whip} {begins}");
        }
        found.insert(spec.key.to_string());
    }
    found
}

/// A text with an effect of its own colours, and every value open in the timeline.
fn with_all_open(effect: &str) -> Bench {
    let mut bench = Bench::open();
    bench.harness.set_size(vec2(1600.0, 2600.0));
    for command in ["text.new", effect] {
        bench.window().desk.run(command);
        bench.settle();
    }
    let layer = active(&mut bench);
    let app = &mut bench.window().desk.app;
    let own = app.comp().unwrap().layers().find(|l| l.id == layer).unwrap().clone();
    let all = value_groups(app.store.project(), &own).into_iter().flat_map(|(_, all)| all).collect::<Vec<_>>();
    all.iter().for_each(|at| app.open_value(layer, at));
    let write = |was: &Value| {
        if let Value::StyledText(old) = was { Value::StyledText(old.with_text("Hi").into()) } else { was.clone() }
    };
    app.set_value(&Address::layer(layer, "text"), write).unwrap();
    bench.settle();
    bench
}

fn has(found: &BTreeSet<String>, wanted: &[&str]) {
    wanted.iter().for_each(|w| assert!(found.contains(*w), "{w} is not in {found:?}"));
}

#[test]
fn the_button_for_a_line_stands_beside_the_value_in_properties_also_when_it_is_narrow() {
    let pages: [(&str, &[&str]); 3] = [
        ("name.text", &["text", "text_color", "font_size", "axis_wght"]),
        ("section.transform", &["position", "rotation", "opacity"]),
        ("effect.glow", &["glow_color", "radius", "threshold"]),
    ];
    for (page, wanted) in pages {
        let mut bench = with_all_open("effect.glow");
        let wide = place(&mut bench, "properties");
        let page =
            middle(&bench, app_labels::text(page), wide.with_max_x(wide.center().x).with_min_y(wide.top() + 105.0));
        bench.press(page.x, page.y);
        for by in [0.0, 60.0, 60.0, 60.0] {
            let edge = place(&mut bench, "properties").left() - 2.0;
            bench.drag([edge, 100.0], [edge + by, 100.0]);
            bench.settle();
            let found = look_at_all(&mut bench, "properties", f32::MAX);
            has(&found, wanted);
            assert!(!found.contains("font"), "code can not make a font");
        }
        assert!(place(&mut bench, "properties").width() < wide.width() - 100.0);
    }
}

#[test]
fn the_button_for_a_line_stands_beside_the_value_in_the_timeline() {
    let mut bench = with_all_open("effect.gradient_map");
    let found = look_at_all(&mut bench, "timeline", 280.0);
    has(&found, &["text", "text_color", "font_size", "position", "rotation", "opacity"]);
    assert!(!found.contains("ramp"), "code can not make a gradient");
}

#[test]
fn the_button_on_a_colour_as_he_sees_it() {
    let mut bench = Bench::with(&["text.new"]);
    let properties = place(&mut bench, "properties");
    let fill = middle(&bench, app_labels::text("param.text_color"), properties);
    bench.point(fill.x, fill.y);
    bench.picture("whip_on_a_colour");
}

fn middle(bench: &Bench, word: &str, inside: Rect) -> Pos2 {
    let found = words(bench, inside).into_iter().filter(|(w, _)| w == word).map(|(_, r)| r.center());
    found.max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_else(|| panic!("{word} is not there"))
}

/// A mask with an outline of its own, and the outline as a value.
fn mask() -> (Bench, Address) {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(620.0, 330.0);
    bench.window().desk.app.session.view_tool = ViewTool::Pen;
    for [x, y] in [[400.0, 180.0], [700.0, 180.0], [550.0, 400.0], [400.0, 180.0]] {
        bench.press(x, y);
    }
    bench.key(Modifiers::NONE, Key::A);
    let app = &mut bench.window().desk.app;
    let mask = Thing::Mask(app.active_mask().unwrap());
    let shape = app.shape_items(mask)[0].id;
    (bench, Address::new(Thing::Item(shape), "path"))
}

fn keys(bench: &mut Bench, at: &Address) -> Vec<i64> {
    bench.window().desk.app.store.project().prop(at).unwrap().keys.iter().map(|k| k.frame.0).collect()
}

fn go_to(bench: &mut Bench, frame: i64) {
    bench.window().desk.app.go_to(app_time::Frame(frame));
    bench.settle();
}

#[test]
fn an_outline_gets_a_key_from_its_row_and_from_its_stopwatch() {
    let (mut bench, at) = mask();
    let properties = place(&mut bench, "properties");
    // The last word: "Path" is also what its type is.
    let below = middle(&bench, app_labels::text("param.corner_radius"), properties);
    let name = middle(
        &bench,
        app_labels::text("param.path"),
        properties.with_max_x(properties.right() - 80.0).with_max_y(below.y - 5.0),
    );
    bench.point(name.x + 6.0, name.y);
    bench.picture("outline_row");
    assert!(button(&bench, properties, name.y).is_none(), "code can not make an outline");
    // On its name, and on what is free beside it.
    for (n, x) in [name.x - 8.0, name.x + 6.0, properties.center().x].into_iter().enumerate() {
        go_to(&mut bench, 10 * n as i64);
        bench.point(x, name.y);
        bench.key(Modifiers::NONE, Key::I);
    }
    assert_eq!(keys(&mut bench, &at), [0, 10, 20]);
    let watch = pos2(properties.right() - 27.0, name.y);
    bench.point(name.x, name.y);
    bench.picture("outline_with_keys");
    bench.press(watch.x, watch.y);
    assert_eq!(keys(&mut bench, &at), [] as [i64; 0], "a click takes them away, as in the timeline");
    bench.press(watch.x, watch.y);
    assert_eq!(keys(&mut bench, &at), [20], "a click begins with one where the playhead is");
    bench.click(PointerButton::Secondary, pos2(properties.center().x, name.y));
    bench.settle();
    bench.picture("outline_menu");
    assert!(app_ui_kit::menu::any_open(&bench.harness.ctx), "the menu of the value");
}

#[test]
fn an_outline_with_a_key_gets_the_next_when_a_point_is_moved() {
    let (mut bench, at) = mask();
    bench.window().desk.app.toggle_key(&at).unwrap();
    for (auto, frame) in [(true, 10), (false, 20)] {
        bench.window().desk.app.session.auto_key = auto;
        go_to(&mut bench, frame);
        let y = 400.0 + frame as f32 * 2.0 - 20.0;
        bench.drag([550.0, y], [550.0, y + 20.0]);
        if !auto {
            assert_eq!(keys(&mut bench, &at), [0, 10], "not by itself");
            bench.key(Modifiers::NONE, Key::I);
        }
        assert_eq!(keys(&mut bench, &at).last(), Some(&frame));
    }
}

#[test]
fn an_outline_gets_a_key_from_its_row_in_the_timeline() {
    let (mut bench, at) = mask();
    let layer = active(&mut bench);
    bench.window().desk.app.open_value(layer, &at);
    bench.settle();
    let timeline = place(&mut bench, "timeline");
    let names = timeline.with_max_x(timeline.left() + 280.0);
    let name =
        words(&bench, names).into_iter().rfind(|(w, _)| w == app_labels::text("param.path")).map(|(_, r)| r.center());
    let name = name.unwrap_or_else(|| panic!("{:?}", words(&bench, names)));
    bench.point(name.x, name.y);
    bench.key(Modifiers::NONE, Key::I);
    bench.picture("outline_in_timeline");
    assert_eq!(keys(&mut bench, &at), [0]);
}
