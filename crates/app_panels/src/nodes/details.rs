//! What one input of a graph is like: seen or not, his own words about it, what new users start with, how far it goes.

use super::draw::{line_name, words};
use app_commands::nodes::Line;
use app_project::graph::{Flow, GraphInput};
use app_project::schema::ParamSpec;
use app_project::{Graph, ParamKey, Value};
use app_ui_kit::buttons::{small_dropdown, switch};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::paint::{frame, text, text_in};
use app_ui_kit::picker::{self, Answer, Asked};
use app_ui_kit::swatch::swatch;
use app_ui_kit::text_input::{self, Typing};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Align2, Color32, Desk, Id, Rect, Sense, Ui, numbers, pos2, vec2};

/// The words before the fields share one column.
const NAMES: f32 = 55.0;

struct Rows {
    room: Rect,
    top: f32,
}

impl Rows {
    /// The next row: its words, and where its field stands.
    fn next(&mut self, ui: &Ui, label: &str) -> Rect {
        let row = Rect::from_min_size(pos2(self.room.left(), self.top), vec2(self.room.width(), tokens::CONTROL));
        self.top += tokens::CONTROL;
        text(
            ui.painter(),
            row.left_center(),
            Align2::LEFT_CENTER,
            app_labels::text(label),
            Type::Label,
            tokens::TEXT_MUTED,
        );
        let field = row.with_min_x(row.left() + NAMES + tokens::SPACE_2);
        field.shrink2(vec2(0.0, (tokens::CONTROL - tokens::CONTROL_SMALL) / 2.0))
    }
}

pub(super) fn show(ui: &mut Ui, desk: &mut Desk, graph: &Graph, input: &GraphInput, room: Rect) {
    let top = ui.cursor().top();
    let edge = room.with_max_y(top + tokens::HAIRLINE);
    ui.painter().rect_filled(edge.with_min_y(top), tokens::SQUARE, tokens::border());
    let room = room.shrink2(vec2(tokens::SPACE_2, 0.0));
    let head = Rect::from_min_size(pos2(room.left(), top + tokens::SPACE_1), vec2(room.width(), tokens::CONTROL));
    let line = (graph.id, Line::Input(input.key.clone()));
    let id = ui.scope_id().with((graph.id, &input.key));
    ui.scope(|ui| {
        line_name(ui, desk, Some(&line), &words(&input.name), head, (Type::LabelStrong, tokens::TEXT));
    });
    let mut rows = Rows { room, top: head.bottom() };
    let place = rows.next(ui, "nodes.input_shown");
    if switch(ui, id.with("shown"), place.right_center(), !input.hidden).clicked() {
        change(desk, input, |i| i.hidden ^= true);
    }
    let place = rows.next(ui, "nodes.input_note");
    note(ui, desk, input, (id.with("note"), place));
    match input.flow() {
        Flow::Picture => {
            let place = rows.next(ui, "nodes.input_layer");
            let choices = [("nodes.layer_in_comp", false), ("nodes.layer_source", true)];
            let all: Vec<_> = choices.iter().map(|(label, from)| (app_labels::text(label).to_owned(), *from)).collect();
            if let Some(from) = choose(ui, id.with("from"), place, &all, &input.from_source) {
                change(desk, input, |i| i.from_source = from);
            }
        }
        _ => start(ui, desk, input, id, &mut rows),
    }
    if matches!(input.default, Value::Number(_)) {
        ends(ui, desk, input, id, &mut rows);
    }
    let _ = ui.allocate_space(vec2(1.0, rows.top - top + tokens::SPACE_2));
}

fn change(desk: &mut Desk, input: &GraphInput, change: impl FnOnce(&mut GraphInput)) {
    let done = desk.app.change_input(&input.key, change);
    desk.check(done);
}

/// Words he sees when he holds the pointer on its name in Properties.
fn note(ui: &mut Ui, desk: &mut Desk, input: &GraphInput, (id, place): (Id, Rect)) {
    let was = input.note.clone().unwrap_or_default();
    if let Some(mut typed) = ui.ctx().data(|d| d.get_temp::<String>(id)) {
        match text_input::over(ui, id.with("field"), place, &mut typed, Type::Label, Align::LEFT) {
            Typing::Going => {
                ui.ctx().data_mut(|d| d.insert_temp(id, typed));
            }
            Typing::Dropped => ui.ctx().data_mut(|d| d.remove::<String>(id)),
            Typing::Done => {
                ui.ctx().data_mut(|d| d.remove::<String>(id));
                let typed = typed.trim().to_owned();
                if typed != was {
                    change(desk, input, |i| i.note = Some(typed).filter(|t| !t.is_empty()));
                }
            }
        }
        return;
    }
    let response = ui.interact(place, id, Sense::click());
    let painter = ui.painter();
    painter.rect_filled(place, tokens::RADIUS, tokens::surface_raised());
    let edge = if response.hovered() { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL };
    frame(painter, place, tokens::RADIUS, edge);
    let inside = place.shrink2(vec2(tokens::SPACE_1, 0.0));
    text_in(painter, inside, Align2::LEFT_CENTER, &was, Type::Label, tokens::TEXT);
    if response.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id, was));
    }
}

fn choose<T: Clone + PartialEq>(ui: &Ui, id: Id, place: Rect, all: &[(String, T)], now: &T) -> Option<T> {
    let shown = all.iter().find(|(_, v)| v == now).map_or("", |(words, _)| words);
    let response = small_dropdown(ui, id, place, shown);
    if response.clicked() {
        menu::open_under(ui.ctx(), id, response.rect);
    }
    let mut chosen = None;
    menu::show(ui.ctx(), id, |m| {
        for (words, value) in all {
            let row = Row { words, current: value == now, to_the_right: true, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                chosen = Some(value.clone());
            }
        }
    });
    chosen
}

/// What new users start with.
fn start(ui: &mut Ui, desk: &mut Desk, input: &GraphInput, id: Id, rows: &mut Rows) {
    let spec = input.spec();
    match &input.default {
        Value::Number(now) => {
            let place = rows.next(ui, "nodes.input_default");
            number(ui, desk, &input.key, (id.with("default"), place), (&spec, *now), Value::Number);
        }
        Value::Pair([x, y]) => {
            let place = rows.next(ui, "nodes.input_default");
            let half = (place.width() - tokens::SPACE_1) / 2.0;
            let (left, right) = (place.with_max_x(place.left() + half), place.with_min_x(place.right() - half));
            let (x, y) = (*x, *y);
            number(ui, desk, &input.key, (id.with("x"), left), (&spec, x), move |n| Value::Pair([n, y]));
            number(ui, desk, &input.key, (id.with("y"), right), (&spec, y), move |n| Value::Pair([x, n]));
        }
        Value::Bool(on) => {
            let place = rows.next(ui, "nodes.input_default");
            if switch(ui, id.with("default"), place.right_center(), *on).clicked() {
                change(desk, input, |i| i.default = Value::Bool(!on));
            }
        }
        Value::Choice(now) => {
            let place = rows.next(ui, "nodes.input_default");
            let all: Vec<_> = input.choices.iter().map(|(code, name)| (words(name), code.as_str().into())).collect();
            if let Some(code) = choose(ui, id.with("default"), place, &all, now) {
                change(desk, input, |i| i.default = Value::Choice(code));
            }
        }
        Value::Color(now) => {
            let place = rows.next(ui, "nodes.input_default");
            color(ui, desk, input, (id.with("default"), place), *now);
        }
        _ => {}
    }
}

fn number(
    ui: &mut Ui,
    desk: &mut Desk,
    key: &ParamKey,
    (id, place): (Id, Rect),
    (spec, now): (&ParamSpec, f64),
    value: impl Fn(f64) -> Value,
) {
    let slider = spec.min.is_some() && spec.max.is_some();
    let field = NumberBox { shown: now, spec, unit: numbers::unit(spec.unit), slider, read: None, quiet: false };
    let held = ui.ctx().data(|d| d.get_temp::<f64>(id));
    let (_, what) = field.show(ui, id, place, ground);
    let done = match what {
        Change::Nothing | Change::Code(_) => Ok(()),
        Change::Dragged(by) => {
            let from = held.unwrap_or(now);
            ui.ctx().data_mut(|d| d.insert_temp(id, from));
            desk.app.drag_input_default(key, &value(from + by))
        }
        Change::LetGo | Change::Cancelled => {
            ui.ctx().data_mut(|d| d.remove::<f64>(id));
            match what {
                _ if !desk.app.store.is_dragging() => Ok(()),
                Change::LetGo => desk.app.store.end_drag(),
                _ => desk.app.store.cancel_drag(),
            }
        }
        Change::Typed(to) => desk.app.change_input(key, |i| i.default = value(to)),
        Change::Nonsense => {
            desk.say("message.not_a_number");
            Ok(())
        }
    };
    desk.check(done);
}

fn ground(hover: bool, plain: Color32) -> Color32 {
    if hover { tokens::surface_overlay() } else { plain }
}

fn color(ui: &Ui, desk: &mut Desk, input: &GraphInput, (id, place): (Id, Rect), now: [f64; 4]) {
    if swatch(ui, id, place, now, picker::is_open_for(ui.ctx(), id)).clicked() {
        let title = words(&input.name);
        picker::open(ui.ctx(), &Asked { id, title: &title, anchor: place, color: now, alpha: true, bright: true });
    }
    while let Some(answer) = picker::answer(ui.ctx(), id) {
        let done = match answer {
            Answer::Going(color) => desk.app.drag_input_default(&input.key, &Value::Color(color)),
            _ if !desk.app.store.is_dragging() => Ok(()),
            Answer::Kept => desk.app.store.end_drag(),
            Answer::Dropped => desk.app.store.cancel_drag(),
        };
        desk.check(done);
    }
}

/// How far it goes. Ends he sets himself stay when what it drives changes.
fn ends(ui: &mut Ui, desk: &mut Desk, input: &GraphInput, id: Id, rows: &mut Rows) {
    let free = ParamSpec { min: None, max: None, ..input.spec() };
    for (label, is_low) in [("nodes.input_min", true), ("nodes.input_max", false)] {
        let place = rows.next(ui, label);
        let end = if is_low { input.range.min } else { input.range.max };
        let field = NumberBox {
            shown: end.unwrap_or(0.0),
            spec: &free,
            unit: numbers::unit(free.unit),
            slider: false,
            read: None,
            quiet: false,
        };
        // An end is typed, not dragged: in between, the values it drives would be cut.
        if let (_, Change::Typed(to)) = field.show(ui, id.with(label), place, ground) {
            let other = if is_low { input.range.max } else { input.range.min };
            if other.is_some_and(|other| if is_low { to >= other } else { to <= other }) {
                desk.say("message.min_below_max");
                continue;
            }
            change(desk, input, |i| {
                *(if is_low { &mut i.range.min } else { &mut i.range.max }) = Some(to);
                i.range.own = true;
            });
        }
    }
}
