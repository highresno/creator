//! Time: the clock, the ruler with Start and End on it, and the markers of the comp.

use super::hand::Hand;
use super::markers;
use super::sight::{Hit, Sight};
use super::view::{nearest, ruler_steps};
use app_commands::RangePart;
use app_project::Comp;
use app_project::schema::{DefaultValue, ParamSpec};
use app_time::{Frame, format_timecode, parse_time};
use app_ui_kit::menu::{Pointed, Row};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::paint::{bottom_line, standing_line, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Painter, PointerButton, Pos2, Rect, Sense, Ui, keys, menu, pos2, vec2};

/// Every fifth frame with Ctrl.
const FEW: i64 = 5;
/// The numbers of the head stand a little further in than those in a row.
const RANGE_PAD: f32 = 3.0;
/// Pixels for each frame, in the fields with frames.
const PER_FRAME: f64 = 0.25;

pub fn in_fives(ui: &Ui, frame: f64) -> Frame {
    if keys::in_steps(ui.ctx()) { Frame((frame / FEW as f64).round() as i64 * FEW) } else { nearest(frame) }
}

/// Outside the comp is dark, without end.
pub fn outside(painter: &Painter, sight: &Sight, room: Rect) {
    if !room.is_positive() {
        return;
    }
    let x = |frame: Frame| sight.at(frame).clamp(room.left(), room.right());
    painter.rect_filled(room.with_max_x(x(sight.comp.range.start)), tokens::SQUARE, tokens::DIM);
    painter.rect_filled(room.with_min_x(x(sight.comp.range.end)), tokens::SQUARE, tokens::DIM);
}

/// Frames in a box he drags or types in. Typing takes times too: `48`, `2s`, `1:30`.
fn frames(ui: &mut Ui, id: app_ui_kit::Id, rect: Rect, shown: Frame, read: &dyn Fn(&str) -> Option<Frame>) -> Change {
    let spec = ParamSpec::new("frames", DefaultValue::Number(0.0)).feel(PER_FRAME, FEW as f64, 0);
    let read = |typed: &str| read(typed).map(|f| f.0 as f64);
    let number =
        NumberBox { shown: shown.0 as f64, spec: &spec, unit: "", slider: false, read: Some(&read), ink: None };
    let hovered = ui.rect_contains_pointer(rect);
    let ground = if hovered { tokens::surface_overlay() } else { tokens::surface_raised() };
    ui.painter().rect_filled(rect, tokens::RADIUS, ground);
    number.show(ui, id, rect.with_max_x(rect.right() - RANGE_PAD), |_, _| Color32::TRANSPARENT).1
}

/// The time as timecode and as a frame. While something follows the pointer it says how far instead.
pub fn clock(ui: &mut Ui, desk: &mut Desk, comp: &Comp, rect: Rect, hand: &Hand) {
    ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface());
    bottom_line(ui.painter(), rect, tokens::border());
    let frame = desk.app.session.frame;
    let left = rect.left_center() + vec2(tokens::SPACE_3, 0.0);
    if let Some((sign, far)) = hand.info() {
        text(ui.painter(), left, Align2::LEFT_CENTER, app_labels::text(sign), Type::Number, tokens::TEXT);
        let right = rect.right_center() - vec2(tokens::SPACE_4, 0.0);
        text(ui.painter(), right, Align2::RIGHT_CENTER, far, Type::Number, tokens::TEXT_MUTED);
        return;
    }
    text(ui.painter(), left, Align2::LEFT_CENTER, format_timecode(frame, comp.fps), Type::Number, tokens::TEXT);
    let place = Rect::from_center_size(rect.right_center() - vec2(46.0, 0.5), vec2(68.0, tokens::CONTROL_TINY));
    match frame_number(ui, comp, place, frame) {
        Change::Dragged(by) => {
            let id = ui.scope_id().with("scrubbed_from");
            let from = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(id, || frame));
            desk.app.session.playing = false;
            desk.app.go_to(from + nearest(by));
        }
        Change::Typed(to) => {
            desk.app.session.playing = false;
            desk.app.go_to(nearest(to));
        }
        Change::Nonsense => desk.say("message.not_a_number"),
        Change::Cancelled => {
            let id = ui.scope_id().with("scrubbed_from");
            if let Some(from) = ui.ctx().data_mut(|d| d.remove_temp::<Frame>(id)) {
                desk.app.go_to(from);
            }
        }
        Change::LetGo => _ = ui.ctx().data_mut(|d| d.remove_temp::<Frame>(ui.scope_id().with("scrubbed_from"))),
        Change::Nothing | Change::Code(_) => {}
    }
}

/// Only a number until the pointer is on it.
fn frame_number(ui: &mut Ui, comp: &Comp, place: Rect, frame: Frame) -> Change {
    let id = ui.scope_id().with("frame");
    let spec = ParamSpec::new("frames", DefaultValue::Number(0.0)).feel(PER_FRAME, FEW as f64, 0);
    let read = |typed: &str| parse_time(typed, comp.fps).map(|f| f.0 as f64);
    let number = NumberBox {
        shown: frame.0 as f64,
        spec: &spec,
        unit: "",
        slider: false,
        read: Some(&read),
        ink: Some(tokens::TEXT_MUTED),
    };
    number.show(ui, id, place, |hover, _| if hover { tokens::surface_raised() } else { Color32::TRANSPARENT }).1
}

/// Start, End and Length in the head of the panel, right of `left`. Gives where they begin.
pub fn range_fields(ui: &mut Ui, desk: &mut Desk, head: Rect) -> f32 {
    let mut right = head.right() - tokens::SPACE_2;
    let Some((range, fps)) = desk.app.comp().map(|c| (c.range, c.fps)) else { return right };
    for part in RangePart::ALL.into_iter().rev() {
        let top = head.center().y - tokens::HAIRLINE / 2.0 - tokens::CONTROL_SMALL / 2.0;
        let size = vec2(tokens::RANGE_FIELD, tokens::CONTROL_SMALL);
        let rect = Rect::from_min_size(pos2(right - size.x, top), size);
        right = rect.left() - 2.0;
        // A time he types for End is a point in time: the last frame before it is the end.
        let read = |typed: &str| {
            let is_time = typed.trim_end_matches(['f', ' ']).contains(|c: char| c == ':' || c.is_alphabetic());
            let back = Frame(i64::from(part == RangePart::End && is_time));
            parse_time(typed, fps).map(|f| f - back)
        };
        let shown = part.read(range);
        let done = match frames(ui, ui.scope_id().with(part), rect, shown, &read) {
            // What it was when the drag began, from what it is now.
            Change::Dragged(by) => {
                let id = ui.scope_id().with(("range_from", part));
                let from = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(id, || shown));
                desk.app.drag_range(part, from + nearest(by))
            }
            Change::Typed(to) => desk.app.set_range(part, nearest(to)),
            Change::Nonsense => {
                desk.say("message.not_a_number");
                Ok(())
            }
            end @ (Change::LetGo | Change::Cancelled) => {
                ui.ctx().data_mut(|d| d.remove::<Frame>(ui.scope_id().with(("range_from", part))));
                match desk.app.store.is_dragging() {
                    true if end == Change::LetGo => desk.app.store.end_drag(),
                    true => desk.app.store.cancel_drag(),
                    false => Ok(()),
                }
            }
            Change::Nothing | Change::Code(_) => Ok(()),
        };
        desk.check(done);
        let words = app_labels::text(match part {
            RangePart::Start => "time.start",
            RangePart::End => "time.end",
            RangePart::Length => "time.length",
        });
        let at = rect.left_center() + vec2(tokens::SPACE_2, -1.0);
        text(ui.painter(), at, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
    }
    right
}

/// Lines and numbers for time. `first` = the frame at the left edge, `middle` = the height of the numbers.
pub fn ticks(painter: &Painter, rect: Rect, (first, scale): (f64, f64), base: i64, color: Color32, middle: f32) {
    let [large, small] = ruler_steps(scale.abs(), base);
    let x = |frame: i64| rect.left() + ((frame as f64 - first) * scale).round() as f32;
    let far = first + f64::from(rect.width()) / scale;
    let last = first.max(far).ceil() as i64;
    let mut frame = (first.min(far) / small as f64).floor() as i64 * small;
    while frame <= last {
        let numbered = frame % large == 0;
        let tall = if numbered { 8.0 } else { 4.0 };
        standing_line(painter, x(frame), rect.bottom() - tall, rect.bottom(), color);
        if numbered {
            let words = if large >= base { format!("{}s", frame / base) } else { frame.to_string() };
            text(painter, pos2(x(frame) + 3.0, middle), Align2::LEFT_CENTER, words, Type::Ruler, color);
        }
        frame += small;
    }
}

pub fn menu_id() -> app_ui_kit::Id {
    app_ui_kit::Id::unique("ruler_menu")
}

/// Press anywhere beside a marker to move the playhead. `busy` = the hand holds something.
pub fn show(ui: &mut Ui, desk: &mut Desk, sight: &Sight, busy: bool) {
    let rect = sight.ruler;
    let response = ui.interact(rect, ui.scope_id().with("time"), Sense::click_and_drag());
    ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface());
    outside(ui.painter(), sight, rect);
    let ground = rect.with_max_y(rect.bottom() - tokens::HAIRLINE);
    let (first, base) = (sight.frame(rect.left()), sight.comp.fps.timecode_base());
    ticks(ui.painter(), ground, (first, sight.view.scale), base, tokens::TEXT_MUTED, rect.top() + 8.0);
    bottom_line(ui.painter(), rect, tokens::border());
    for marker in &sight.comp.markers {
        markers::draw(ui, desk, marker, sight.marker(marker, rect), false);
    }
    let (over_end, on_end) = ends(ui, desk, sight, rect, busy);
    let at = ui.ctx().pointer_latest_pos().filter(|p| rect.contains(*p));
    let on = at.map(|at| sight.hit(&desk.app, at)).filter(|hit| *hit != Hit::Nothing);
    let scrubs = ui.scope_id().with("scrubs");
    if ui.input(|i| i.pointer.button_pressed(PointerButton::Primary)) {
        let begins = response.is_pointer_button_down_on() && on.is_none() && !over_end && !busy;
        // Where the playhead was, so that he can change his mind.
        ui.ctx().data_mut(|d| d.insert_temp(scrubs, begins.then_some(desk.app.session.frame)));
    }
    let scrubbing = ui.ctx().data(|d| d.get_temp::<Option<Frame>>(scrubs)).flatten();
    if !ui.input(|i| i.pointer.primary_down()) {
        ui.ctx().data_mut(|d| d.remove::<Option<Frame>>(scrubs));
    } else if let Some(before) = scrubbing.filter(|_| keys::cancelled(ui.ctx())) {
        ui.ctx().data_mut(|d| d.remove::<Option<Frame>>(scrubs));
        desk.app.go_to(before);
    } else if scrubbing.is_some()
        && response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        desk.app.session.playing = false;
        desk.app.go_to(in_fives(ui, sight.frame(at.x)));
    }
    if let Some(at) = keys::menu_wanted(&response).or(on_end) {
        match &on {
            Some(Hit::Marker(m) | Hit::MarkerEnd(m)) => markers::open_menu(ui, desk, *m, at),
            _ => {
                ui.ctx().data_mut(|d| d.insert_temp(menu_id(), nearest(sight.frame(at.x))));
                menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
            }
        }
    }
}

/// After all panels: what can be done at the time he pointed at.
pub fn menus(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), menu_id(), |m| {
        let Some(at) = ui.ctx().data(|d| d.get_temp::<Frame>(menu_id())) else { return };
        if m.row(&Row { words: app_labels::text("menu.add_marker"), ..Row::default() }) == Pointed::Chosen {
            let done = desk.app.mark_comp(at);
            desk.check(done);
        }
        m.command(desk, "marker.goto");
        m.line();
        m.command_row(desk, "marker.delete_comp", &Row { danger: true, ..Row::default() });
    });
}

/// Start and End to drag, but not while the hand has something: a marker lies on top of them. Gives if the pointer
/// has one of them, and where he asks for a menu on it.
fn ends(ui: &Ui, desk: &mut Desk, sight: &Sight, rect: Rect, busy: bool) -> (bool, Option<Pos2>) {
    let (mut any, mut menu) = (false, None);
    let range = sight.comp.range;
    for (part, frame, side) in [(RangePart::Start, range.start, 1.0), (RangePart::End, range.end, -1.0)] {
        let at = sight.at(frame).round();
        let hit = Rect::from_center_size(pos2(at, rect.center().y), vec2(tokens::RANGE_HIT, rect.height()));
        let response = ui.interact(hit, ui.scope_id().with(("end", part)), Sense::click_and_drag());
        let on = !busy && (response.hovered() || response.dragged());
        any |= on;
        menu = menu.or(keys::menu_wanted(&response));
        let color = if on { tokens::TEXT } else { tokens::TEXT_MUTED };
        let (top, flag) = (rect.top(), tokens::RANGE_FLAG);
        let post = Rect::from_min_max(pos2(at - 1.0, top), pos2(at + 1.0, rect.bottom() - tokens::HAIRLINE));
        ui.painter().rect_filled(post, tokens::SQUARE, color);
        let flag = Rect::from_two_pos(pos2(at, top), pos2(at + flag * side, top + flag));
        ui.painter().rect_filled(flag, tokens::SQUARE, color);
        let done = if busy {
            Ok(())
        } else if (response.dragged() || response.drag_stopped()) && keys::cancelled(ui.ctx()) {
            ui.ctx().stop_dragging();
            if desk.app.store.is_dragging() { desk.app.store.cancel_drag() } else { Ok(()) }
        } else if let Some(pointer) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            let to = in_fives(ui, sight.frame(pointer.x));
            desk.app.drag_range(part, if part == RangePart::End { to - Frame(1) } else { to })
        } else if response.drag_stopped() && desk.app.store.is_dragging() {
            desk.app.store.end_drag()
        } else {
            Ok(())
        };
        desk.check(done);
    }
    (any, menu)
}
