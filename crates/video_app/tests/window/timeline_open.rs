//! Tracks that open to a row for each layer, and what lies under other clips on those that are closed.

use crate::bench::{Bench, Seen};
use crate::timeline::x;
use app_commands::Mode;
use app_commands::value_rows::ValueRow;
use app_project::{Address, LayerId, LayerKind, Name, Place, Span};
use app_time::Frame;
use egui::{Key, Modifiers, PointerButton};

const NAMES: [&str; 4] = ["Back", "Middle", "Front", "High"];

/// The lowest track has three that lie over each other, 0 to 100, 60 to 160 and 80 to 130, the last in front. The next
/// has one, 20 to 120.
/// He is in Edit, where tracks are closed until he opens them.
pub fn piled() -> (Bench, [LayerId; 4]) {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let (comp, first) = app.comp().map(|c| (c.id, c.draw_order()[0].id)).unwrap();
    let layers = app.store.edit("test", Place::default(), |e| {
        let of = |start, end| Span { start: Frame(start), end: Frame(end) };
        e.layer(first)?.span = of(0, 100);
        let low = e.layer(first)?.track;
        e.layer(first)?.color = Some("blue".into());
        e.layer(first)?.name = Name::own(NAMES[0]);
        let mut all = [first; 4];
        for (i, (start, end, color)) in
            [(60, 160, "green"), (80, 130, "orange"), (20, 120, "pink")].into_iter().enumerate()
        {
            let layer =
                e.add_layer(comp, low, of(300 + i as i64 * 200, 301 + i as i64 * 200), LayerKind::Solid, Name::Source)?;
            e.layer(layer)?.color = Some(color.into());
            e.layer(layer)?.span = of(start, end);
            e.layer(layer)?.place = i as u32 + 1;
            e.layer(layer)?.name = Name::own(NAMES[i + 1]);
            all[i + 1] = layer;
        }
        let high = e.add_track(comp, None)?;
        e.to_track(all[3], high)?;
        Ok(all)
    });
    let layers = layers.unwrap();
    app.set_mode(Mode::Edit);
    app.pick([]);
    bench.settle();
    (bench, layers)
}

fn span(bench: &mut Bench, layer: LayerId) -> [i64; 2] {
    let span = bench.window().desk.app.comp().unwrap().layer(layer).unwrap().span;
    [span.start.0, span.end.0]
}

/// The layers of each track from the back, from the lowest track up. Those without any are left out.
fn stacks(bench: &mut Bench) -> Vec<Vec<LayerId>> {
    let comp = bench.window().desk.app.comp().unwrap();
    let all = comp.tracks.iter().map(|t| comp.stack(t.id).iter().map(|l| l.id).collect::<Vec<_>>());
    all.filter(|s| !s.is_empty()).collect()
}

fn open(bench: &mut Bench) {
    let app = &mut bench.window().desk.app;
    let low = app.comp().unwrap().tracks[0].id;
    app.open_tracks(&[low], true);
    bench.settle();
}

/// The middle of the row with this name in the column. A clip may have the same one, farther right.
fn row(bench: &Bench, name: &str) -> f32 {
    bench.find_left_of(name, 280.0).unwrap_or_else(|| panic!("{name} has no row")).y
}

/// The middle of the row of a track without a name, counted from the lowest.
pub fn track_row(bench: &Bench, number: usize) -> f32 {
    row(bench, &format!("{}{number}", app_labels::text("name.track")))
}

/// On the striped edge of a closed track.
const LOW: f32 = 15.0;

fn steps(bench: &mut Bench) -> usize {
    bench.window().desk.app.store.steps()
}

fn picked(bench: &mut Bench) -> Vec<LayerId> {
    bench.window().desk.app.session.picked.iter().copied().collect()
}

#[test]
fn a_track_opens_and_closes_with_the_arrow_and_with_the_number_and_the_film_stays_the_same() {
    let (mut bench, _) = piled();
    let before = steps(&mut bench);
    let closed = bench.picture("open_closed");
    let low = track_row(&bench, 1);
    bench.press(16.0, low);
    let opened = bench.picture("open_opened");
    for name in &NAMES[..3] {
        row(&bench, name);
    }
    let film = |seen: &Seen| {
        (200..500)
            .step_by(7)
            .flat_map(|v| (100..1100).step_by(7).map(move |h| (h, v)))
            .map(|(h, v)| seen.at(h, v))
            .collect::<Vec<_>>()
    };
    assert!(film(&closed) == film(&opened));
    let high = track_row(&bench, 2);
    bench.press(16.0, high);
    assert!(bench.find_left_of("High", 280.0).is_none(), "one layer has no arrow");
    let low = track_row(&bench, 1);
    bench.press(16.0, low);
    assert!(bench.find_left_of("Middle", 280.0).is_none());
    let number = bench.find("+2").unwrap();
    bench.press(number.x, number.y);
    row(&bench, "Middle");
    assert_eq!(steps(&mut bench), before);
}

#[test]
fn on_a_closed_track_what_lies_under_is_cut_when_he_lets_go() {
    let (mut bench, [back, middle, front, high]) = piled();
    let before = steps(&mut bench);
    let (low, up) = (track_row(&bench, 1), track_row(&bench, 2));
    // Out to the end first, where only one lies: 20 to 120 becomes 140 to 240.
    bench.carry([x(60), up], [x(180), low]);
    bench.picture("open_cut_drag");
    bench.click(PointerButton::Secondary, egui::pos2(x(180), low));
    bench.let_go([x(180), low]);
    assert_eq!((steps(&mut bench), span(&mut bench, middle), span(&mut bench, high)), (before, [60, 160], [20, 120]));
    bench.carry([x(60), up], [x(180), low]);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([x(180), low]);
    assert_eq!((steps(&mut bench), span(&mut bench, middle), span(&mut bench, high)), (before, [60, 160], [20, 120]));
    bench.drag([x(60), up], [x(180), low]);
    bench.picture("open_cut_done");
    assert_eq!(span(&mut bench, high), [140, 240]);
    assert_eq!(span(&mut bench, middle), [60, 140]);
    assert_eq!((span(&mut bench, back), span(&mut bench, front)), ([0, 100], [80, 130]), "the others stay");
    assert_eq!(steps(&mut bench), before + 1);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!((span(&mut bench, middle), span(&mut bench, high)), ([60, 160], [20, 120]));
}

#[test]
fn on_an_open_track_they_overlap_and_the_new_one_comes_in_front() {
    let (mut bench, [back, middle, front, high]) = piled();
    open(&mut bench);
    let (up, to) = (track_row(&bench, 2), row(&bench, "Middle"));
    bench.carry([x(60), up], [x(100), to]);
    bench.picture("open_over_drag");
    bench.let_go([x(100), to]);
    bench.picture("open_over_done");
    assert_eq!(stacks(&mut bench), [vec![back, middle, front, high]]);
    assert_eq!([back, middle, front, high].map(|l| span(&mut bench, l)), [[0, 100], [60, 160], [80, 130], [60, 160]]);
    // Closing it takes nothing away.
    let low = track_row(&bench, 1);
    bench.press(16.0, low);
    bench.picture("open_over_closed");
    assert_eq!([back, middle, front, high].map(|l| span(&mut bench, l)), [[0, 100], [60, 160], [80, 130], [60, 160]]);
    assert!(bench.find("+3").is_some());
}

#[test]
fn the_striped_edge_is_the_clip_under_it() {
    let (mut bench, [back, middle, front, _]) = piled();
    let low = track_row(&bench, 1);
    bench.press(x(120), low);
    assert_eq!(picked(&mut bench), [front]);
    bench.press(x(120), low + LOW);
    bench.picture("open_under_picked");
    assert_eq!(picked(&mut bench), [middle]);
    bench.press(x(70), low + LOW);
    assert_eq!(picked(&mut bench), [back]);
    // Let go of on a closed track it takes its time from the others, as any clip does there.
    bench.drag([x(70), low + LOW], [x(75), low + LOW]);
    assert_eq!([back, middle, front].map(|l| span(&mut bench, l)), [[5, 105], [105, 160], [105, 130]]);
    bench.key(Modifiers::CTRL, Key::Z);
    // A box takes all it goes over, seen or not.
    bench.press(x(220), low);
    bench.drag([x(220), low + 60.0], [x(90), low]);
    let mut all = vec![back, middle, front];
    all.sort_unstable();
    assert_eq!(picked(&mut bench), all);
}

#[test]
fn the_seen_edge_of_a_covered_clip_goes_on_from_where_it_is_seen() {
    let (mut bench, [back, middle, front, _]) = piled();
    let low = track_row(&bench, 1);
    // The front one ends at 130. Back into it: only that one becomes shorter.
    bench.drag([x(130) - 3.0, low], [x(120) - 3.0, low]);
    assert_eq!([back, middle, front].map(|l| span(&mut bench, l)), [[0, 100], [60, 160], [80, 120]]);
    // The one behind is seen up to 60.
    bench.drag([x(60) - 3.0, low], [x(50) - 3.0, low]);
    bench.picture("open_seen_edge");
    assert_eq!([back, middle, front].map(|l| span(&mut bench, l)), [[0, 50], [60, 160], [80, 120]]);
}

#[test]
fn rows_are_dragged_to_choose_who_lies_in_front() {
    let (mut bench, [back, middle, front, high]) = piled();
    open(&mut bench);
    let before = steps(&mut bench);
    let (from, to) = (row(&bench, "Back"), row(&bench, "Front"));
    bench.carry([60.0, from], [60.0, to - 12.0]);
    bench.picture("open_row_drag");
    bench.let_go([60.0, to - 12.0]);
    assert_eq!(stacks(&mut bench), [vec![middle, front, back], vec![high]]);
    assert_eq!((steps(&mut bench), picked(&mut bench)), (before + 1, vec![back]));
    // Two picked go together.
    let (one, two) = (row(&bench, "Middle"), row(&bench, "Front"));
    bench.press(60.0, one);
    bench.held(Modifiers::SHIFT);
    bench.press(60.0, two);
    bench.held(Modifiers::NONE);
    let to = row(&bench, "Back");
    bench.drag([60.0, one], [60.0, to - 14.0]);
    assert_eq!(stacks(&mut bench), [vec![back, middle, front], vec![high]]);
    // Nothing happens when he gives up.
    let before = steps(&mut bench);
    let to = row(&bench, "Back");
    let from = row(&bench, "Front");
    bench.carry([60.0, from], [60.0, to + 12.0]);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([60.0, to + 12.0]);
    assert_eq!((steps(&mut bench), stacks(&mut bench)), (before, vec![vec![back, middle, front], vec![high]]));
}

#[test]
fn a_track_let_go_of_between_two_rows_splits_the_other_when_it_would_cover_a_cut() {
    let (mut bench, [back, middle, front, high]) = piled();
    open(&mut bench);
    let from = track_row(&bench, 2);
    // The rows under it close up while it is on its way.
    let between = row(&bench, "Front") - 24.0;
    bench.carry([60.0, from], [60.0, between]);
    bench.picture("open_split_drag");
    bench.let_go([60.0, between]);
    bench.picture("open_split_done");
    assert_eq!(stacks(&mut bench), [vec![back, middle], vec![high], vec![front]]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(stacks(&mut bench), [vec![back, middle, front], vec![high]]);
    // Out of the track: a track of its own over it.
    let (from, to) = (row(&bench, "Back"), track_row(&bench, 2));
    bench.drag([60.0, from], [60.0, to - 14.0]);
    assert_eq!(stacks(&mut bench), [vec![middle, front], vec![high], vec![back]]);
}

#[test]
fn a_row_has_an_eye_a_name_to_write_and_the_menu_of_the_clip() {
    let (mut bench, [back, middle, front, _]) = piled();
    open(&mut bench);
    let at = row(&bench, "Front");
    bench.press(266.0, at);
    let muted = |bench: &mut Bench, l| bench.window().desk.app.comp().unwrap().layer(l).unwrap().muted;
    assert!(muted(&mut bench, front) && !muted(&mut bench, middle));
    bench.picture("open_row_hidden");
    bench.key(Modifiers::CTRL, Key::A);
    bench.press(266.0, at);
    assert!(![back, middle, front].into_iter().any(|l| muted(&mut bench, l)));
    bench.press_right(60.0, at);
    bench.picture("open_row_menu");
    assert!(app_ui_kit::menu::any_open(&bench.harness.ctx));
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press_twice(55.0, at);
    bench.key(Modifiers::CTRL, Key::A);
    bench.write("Sky");
    bench.key(Modifiers::NONE, Key::Enter);
    row(&bench, "Sky");
}

#[test]
fn values_stand_under_the_row_of_their_layer() {
    let (mut bench, [_, middle, _, _]) = piled();
    let app = &mut bench.window().desk.app;
    app.set_mode(Mode::Composite);
    let low = app.comp().unwrap().tracks[0].id;
    app.open_tracks(&[low], false);
    app.pick([middle]);
    let at = Address::layer(middle, "position");
    bench.window().desk.app.open_value(middle, &at);
    bench.settle();
    bench.picture("open_values_closed");
    open(&mut bench);
    bench.picture("open_values_opened");
    let (own, value, next) =
        (row(&bench, "Middle"), row(&bench, app_labels::text("param.position")), row(&bench, "Back"));
    assert!(own < value && value < next);
}

#[test]
fn a_name_is_written_also_where_the_clip_is_not_seen() {
    let (mut bench, [back, _, front, high]) = piled();
    let app = &mut bench.window().desk.app;
    let track = app.comp().unwrap().tracks[0].id;
    let done = app.store.edit("test", Place::default(), |e| {
        e.to_track(high, track)?;
        e.layer(high)?.place = 9;
        e.layer(high)?.span = Span { start: Frame(0), end: Frame(200) };
        Ok(())
    });
    done.unwrap();
    app.pick([back]);
    bench.settle();
    bench.press(x(220), track_row(&bench, 1) + 60.0);
    bench.window().desk.app.pick([back]);
    bench.window().desk.run("layer.rename");
    bench.settle();
    bench.key(Modifiers::CTRL, Key::A);
    bench.write("Ground");
    bench.key(Modifiers::NONE, Key::Enter);
    row(&bench, "Ground");
    row(&bench, "Front");
    assert_eq!(stacks(&mut bench)[0].len(), 4, "{front:?} is there still");
}

#[test]
fn what_is_locked_is_looked_into_but_not_changed() {
    let (mut bench, layers) = piled();
    let app = &mut bench.window().desk.app;
    let track = app.comp().unwrap().tracks[0].id;
    app.store
        .edit("test", Place::default(), |e| {
            e.track(track)?.locked = true;
            Ok(())
        })
        .unwrap();
    bench.settle();
    let before = (steps(&mut bench), stacks(&mut bench), layers.map(|l| span(&mut bench, l)));
    let (low, up) = (track_row(&bench, 1), track_row(&bench, 2));
    bench.drag([x(60), up], [x(60), low]);
    bench.press(16.0, low);
    let (from, to) = (row(&bench, "Back"), row(&bench, "Front"));
    bench.drag([60.0, from], [60.0, to]);
    bench.press(266.0, to);
    let from = row(&bench, "Middle");
    bench.drag([x(140), from], [x(170), from]);
    bench.picture("open_locked");
    assert_eq!((steps(&mut bench), stacks(&mut bench), layers.map(|l| span(&mut bench, l))), before);
}

#[test]
fn picked_layers_on_other_tracks_come_along_with_a_row() {
    let (mut bench, [back, middle, front, high]) = piled();
    open(&mut bench);
    bench.window().desk.app.pick([back, high]);
    bench.settle();
    let (from, to) = (row(&bench, "Back"), row(&bench, "Front"));
    bench.drag([60.0, from], [60.0, to - 12.0]);
    let after = stacks(&mut bench);
    let above: Vec<_> = after.concat().into_iter().skip_while(|l| *l != front).skip(1).collect();
    assert_eq!(above, [back, high], "both lie over the others: {after:?}");
    assert!(after.concat().contains(&middle));
}

#[test]
fn a_track_with_one_layer_gets_a_name_of_its_own_in_composite() {
    let (mut bench, [.., high]) = piled();
    bench.window().desk.app.set_mode(Mode::Composite);
    bench.window().desk.app.pick([high]);
    bench.settle();
    row(&bench, "High");
    bench.window().desk.run("track.rename");
    bench.settle();
    bench.key(Modifiers::CTRL, Key::A);
    bench.write("Titles");
    bench.key(Modifiers::NONE, Key::Enter);
    row(&bench, "Titles");
    let project = bench.window().desk.app.store.project().clone();
    assert_eq!(app_labels::thing(&project, app_project::Thing::Layer(high)), "High");
}

#[test]
fn a_key_opens_one_value_of_the_picked_layers_in_composite_and_nothing_in_edit() {
    let (mut bench, layers) = piled();
    let rows = |bench: &mut Bench| {
        let app = &bench.window().desk.app;
        let of = |l: &LayerId| app.rows_of(app.store.project().layer(*l).unwrap());
        let name =
            |row| if let ValueRow::Value { at, .. } = row { at.param.as_str().to_owned() } else { String::new() };
        layers.iter().map(|l| of(l).into_iter().map(name).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>()
    };
    bench.window().desk.app.pick([layers[0], layers[1], layers[3]]);
    bench.point(x(200), 700.0);
    bench.key(Modifiers::NONE, Key::P);
    assert_eq!(rows(&mut bench), [""; 4], "nothing in Edit");

    bench.window().desk.app.set_mode(Mode::Composite);
    bench.settle();
    bench.key(Modifiers::NONE, Key::P);
    assert_eq!(rows(&mut bench), ["position", "position", "", "position"]);
    bench.picture("only_position");
    bench.key(Modifiers::NONE, Key::S);
    assert_eq!(rows(&mut bench), ["scale", "scale", "", "scale"]);
    bench.key(Modifiers::SHIFT, Key::R);
    bench.key(Modifiers::SHIFT, Key::O);
    assert_eq!(rows(&mut bench)[0], "opacity scale rotation");
    let seen = bench.picture("three_values");
    let digit = (158..164).any(|x| (755..770).any(|y| seen.at(x, y)[0] > 200));
    assert!(digit, "100 % is there in full, also where a box of a pair is narrow");
    bench.key(Modifiers::SHIFT, Key::S);
    assert_eq!(rows(&mut bench)[0], "opacity rotation");
    bench.key(Modifiers::NONE, Key::O);
    bench.key(Modifiers::NONE, Key::O);
    assert_eq!(rows(&mut bench), [""; 4]);
}
