//! The numbers of a colour: its model with a line for each channel, alpha and brightness, and the field with the
//! whole colour written out.

use super::Open;
use super::area::Track;
use crate::buttons::{Button, Look, tip};
use crate::menu::{self, Pointed, Row};
use crate::number_box::{Change, NumberBox};
use crate::paint::{text_in, width};
use crate::text_input::{self, Typing};
use crate::tokens::{self, Type};
use crate::{icons, keys, paint};
use app_color::{Channel, Model, Picked, STOPS, Written, hex};
use app_commands::Shelf;
use app_project::schema::ParamSpec;
use egui::{Align, Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};

/// How many colours a track is drawn with.
const STEPS: usize = 13;
const NAME: f32 = 18.0;
const LONG_NAME: f32 = 64.0;
const NUMBER: f32 = 60.0;
const WRITTEN: f32 = 52.0;

/// The name of the model, which is a menu, and what there is to say about it.
pub fn models(ui: &Ui, shelf: &mut Shelf, rect: Rect) {
    let id = ui.scope_id().with("model");
    let name = |m: Model| app_labels::text(&format!("color_model.{}", m.code())).to_owned();
    let place = heading_menu(ui, id, rect, &name(shelf.model), "");
    if shelf.model == Model::Cmyk {
        let about = app_labels::text("picker.cmyk_about");
        text_in(ui.painter(), rect, Align2::RIGHT_CENTER, about, Type::Small, tokens::TEXT_MUTED);
    }
    if let Some(at) = place {
        menu::open(ui.ctx(), id, at, 0.0);
    }
    menu::show(ui.ctx(), id, |m| {
        for model in Model::ALL {
            let row = Row { words: &name(model), current: model == shelf.model, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                shelf.model = model;
            }
        }
    });
}

/// A small heading that opens a menu. `count` = small numbers after its name. Gives where the menu goes when pressed.
pub fn heading_menu(ui: &Ui, id: Id, rect: Rect, words: &str, count: &str) -> Option<egui::Pos2> {
    let painter = ui.painter();
    let gap = tokens::SPACE_1;
    let named = width(painter, words, Type::LabelStrong);
    let counted = if count.is_empty() { 0.0 } else { width(painter, count, Type::NumberSmall) + gap };
    let button = Rect::from_min_size(
        rect.min - vec2(gap, 0.0),
        vec2(named + counted + tokens::ICON_CLOSE + 3.0 * gap, tokens::CONTROL_SMALL),
    );
    let response = ui.interact(button, id.with("button"), Sense::click());
    if response.hovered() || menu::is_open(ui.ctx(), id) {
        painter.rect_filled(button, tokens::RADIUS, tokens::surface_raised());
    }
    text_in(painter, rect, Align2::LEFT_CENTER, words, Type::LabelStrong, tokens::TEXT);
    let after = rect.with_min_x(rect.left() + named + gap);
    text_in(painter, after, Align2::LEFT_CENTER, count, Type::NumberSmall, tokens::TEXT_MUTED);
    let arrow = pos2(button.right() - gap - tokens::ICON_CLOSE / 2.0, button.center().y);
    icons::icon(painter, "chevron_down", arrow, tokens::ICON_CLOSE, tokens::TEXT_MUTED);
    response.clicked().then(|| button.left_bottom() + vec2(0.0, gap))
}

/// A line for each number of the model. `next` gives the next row.
pub fn channels(ui: &mut Ui, now: &mut Open, model: Model, mut next: impl FnMut() -> Rect) {
    let picked = now.picked;
    let numbers = picked.numbers(model);
    for (i, (channel, number)) in model.channels().iter().zip(&numbers).enumerate() {
        let with = |picked: Picked, n: f64| {
            let mut all = picked.numbers(model);
            all.iter_mut().skip(i).take(1).for_each(|slot| *slot = n);
            picked.with_numbers(model, &all)
        };
        let most = if model == Model::Linear && now.bright { STOPS.exp2() } else { channel.max };
        let key = format!("color_channel.{}", channel.code);
        let line = Line {
            name: app_labels::text(&key),
            long: false,
            channel: Channel { max: channel.max, ..*channel },
            most,
            number: *number,
        };
        line.show(ui, now, next(), with);
    }
}

pub fn alpha(ui: &mut Ui, now: &mut Open, rect: Rect) {
    let line = Line {
        name: app_labels::text("picker.alpha"),
        long: true,
        channel: Channel { code: "alpha", max: 100.0, decimals: 0 },
        most: 100.0,
        number: now.picked.alpha * 100.0,
    };
    line.show(ui, now, rect, |picked, n| Picked { alpha: n / 100.0, ..picked });
}

pub fn brightness(ui: &mut Ui, now: &mut Open, rect: Rect) {
    let line = Line {
        name: app_labels::text("picker.brightness"),
        long: true,
        channel: Channel { code: "stops", max: STOPS, decimals: 2 },
        most: STOPS,
        number: now.picked.stops,
    };
    line.show(ui, now, rect, |picked, n| Picked { stops: n, ..picked });
}

struct Line<'a> {
    name: &'a str,
    /// The name is a word, not a letter.
    long: bool,
    /// Its `max` is the end of the track.
    channel: Channel,
    /// What he may type.
    most: f64,
    number: f64,
}

impl Line<'_> {
    fn show(&self, ui: &mut Ui, now: &mut Open, rect: Rect, with: impl Fn(Picked, f64) -> Picked) {
        let id = ui.scope_id().with(("line", self.channel.code, self.long));
        let gap = tokens::SPACE_2;
        let (named, look) = if self.long { (LONG_NAME, Type::Label) } else { (NAME, Type::NumberSmall) };
        text_in(ui.painter(), rect, Align2::LEFT_CENTER, self.name, look, tokens::TEXT_MUTED);
        let number = rect.with_min_x(rect.right() - NUMBER);
        let track =
            Rect::from_min_max(pos2(rect.left() + named + gap, rect.top()), pos2(number.left() - gap, rect.bottom()));
        let step = |i: usize| self.channel.max * i as f64 / (STEPS - 1) as f64;
        let colors: Vec<Color32> = (0..STEPS).map(|i| self.color(with(now.picked, step(i)), i)).collect();
        let thumb = tokens::screen(now.picked.screen());
        let at = self.number / self.channel.max;
        if let Some(to) = (Track { colors: &colors, at, thumb }).show(ui, id, track) {
            now.change(with(now.picked, to * self.channel.max));
        }
        let decimals = self.channel.decimals;
        let grain = self.channel.max / 200.0;
        let spec = ParamSpec::number(self.channel.code, 0.0).range(0.0, self.most).feel(grain, 10.0 * grain, decimals);
        let spec = spec.not_keyable();
        let shown = NumberBox { shown: self.number, spec: &spec, unit: "", slider: false, read: None, ink: None };
        let (_, change) = shown
            .show(ui, id.with("number"), number, |hover, plain| if hover { tokens::surface_overlay() } else { plain });
        match change {
            Change::Dragged(by) => {
                let start = *now.held.get_or_insert((now.picked, self.number));
                now.change(with(start.0, (start.1 + by).clamp(0.0, self.most)));
            }
            Change::LetGo => now.held = None,
            Change::Cancelled => {
                if let Some((before, _)) = now.held.take() {
                    now.change(before);
                }
            }
            Change::Typed(n) => now.change(with(now.picked, n.clamp(0.0, self.most))),
            Change::Nothing | Change::Nonsense | Change::Code(_) => {}
        }
    }

    /// The colour of the track there. Alpha shows how much is left, brightness goes from less to full.
    fn color(&self, there: Picked, step: usize) -> Color32 {
        let color = tokens::screen(there.screen());
        match self.channel.code {
            "alpha" => tokens::faded(color, there.alpha as f32),
            "stops" => tokens::mix(color, 0.55 + 0.45 * step as f32 / (STEPS - 1) as f32, tokens::NO_LIGHT),
            _ => color,
        }
    }
}

/// The whole colour in one field, how it is written, and a button that copies it.
pub fn written(ui: &mut Ui, shelf: &mut Shelf, now: &mut Open, rect: Rect) {
    let id = ui.scope_id().with("written");
    let how = if shelf.advanced { shelf.written } else { Written::Hex };
    let copy = Rect::from_min_size(pos2(rect.right() - tokens::TILE, rect.top()), vec2(tokens::TILE, tokens::TILE));
    let button = Button::new("copy").look(Look::Tile).show(ui, id.with("copy"), copy);
    if tip(button, app_labels::text("picker.copy"), None).clicked() {
        ui.ctx().copy_text(how.write(now.picked));
    }
    let inset = (rect.height() - tokens::CONTROL) / 2.0;
    let mut field = rect.with_max_x(copy.left() - tokens::SPACE_2).shrink2(vec2(0.0, inset));
    if shelf.advanced {
        let cycle = field.with_max_x(field.left() + WRITTEN);
        field.min.x = cycle.right() + tokens::SPACE_1;
        let response = ui.interact(cycle, id.with("cycle"), Sense::click());
        let color = if response.hovered() { tokens::TEXT } else { tokens::TEXT_MUTED };
        if response.hovered() {
            ui.painter().rect_filled(cycle, tokens::RADIUS, tokens::surface_raised());
        }
        let name = app_labels::text(&format!("color_written.{}", how.code())).to_owned();
        text_in(ui.painter(), cycle, Align2::CENTER_CENTER, &name, Type::NumberSmall, color);
        if response.clicked() {
            shelf.written = how.next();
        }
    }
    if let Some(mut typed) = now.typed.take() {
        let typing = text_input::over(ui, id.with("field"), field, &mut typed, Type::Number, Align::LEFT);
        let read = how.read(&typed, now.picked);
        if read.is_none() && typing == Typing::Going {
            paint::frame(ui.painter(), field, tokens::RADIUS, tokens::DANGER);
        }
        match typing {
            Typing::Going => now.typed = Some(typed),
            Typing::Done => {
                now.written = read.is_some() && keys::entered(ui.ctx());
                read.into_iter().for_each(|picked| now.change(picked));
            }
            Typing::Dropped => {}
        }
        return;
    }
    let response = ui.interact(field, id.with("at_rest"), Sense::click());
    let fill = if response.hovered() { tokens::surface_overlay() } else { tokens::surface_raised() };
    ui.painter().rect_filled(field, tokens::RADIUS, fill);
    let inside = field.shrink2(vec2(tokens::SPACE_2, 0.0));
    text_in(ui.painter(), inside, Align2::LEFT_CENTER, &how.write(now.picked), Type::Number, tokens::TEXT);
    if now.picked.stops > 0.005 {
        let more = format!("+{:.2} {}", now.picked.stops, app_labels::text("unit.stops"));
        text_in(ui.painter(), inside, Align2::RIGHT_CENTER, &more, Type::NumberSmall, tokens::TEXT_MUTED);
    }
    if response.clicked() {
        now.typed = Some(how.write(now.picked));
    }
}

/// What the colour was when the picker opened, beside what it is now. A click on the first brings it back.
pub fn compare(ui: &Ui, now: &mut Open, rect: Rect) {
    let (before, after) = rect.split_left_right_at_fraction(0.5);
    let first = now.first;
    paint::checker(ui.painter(), rect);
    ui.painter().rect_filled(before, tokens::LEFT_END, tokens::picked(first));
    ui.painter().rect_filled(after, tokens::RIGHT_END, tokens::picked(now.picked.color()));
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::SWATCH_EDGE);
    let response = ui.interact(before, ui.scope_id().with("before"), Sense::click());
    let was = Picked::of(first, Some(now.picked));
    if tip(response, &format!("{} {}", app_labels::text("picker.before"), hex(was)), None).clicked() {
        now.change(was);
    }
}
