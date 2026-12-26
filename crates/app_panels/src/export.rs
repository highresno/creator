//! The window for making a film: what of, which kind, where to, and how far it has come.

use app_commands::{ExportChoice, ExportProgress, FileRequest, FilmKind, Notice};
use app_labels::text as label;
use app_ui_kit::buttons::{dropdown, small_dropdown, switch, tip, word_button};
use app_ui_kit::dialog::Opened;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{progress, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, pos2, rows, vec2};

const SIZE: [f32; 2] = [460.0, 288.0];
const BUTTON: f32 = 116.0;

#[derive(Default)]
pub struct ExportWindow(pub Opened);

impl ExportWindow {
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        self.0.show(ctx, "export", label("export.title"), SIZE, |ui, body| inside(ui, desk, body));
    }
}

fn inside(ui: &mut Ui, desk: &mut Desk, body: Rect) {
    let room = body.shrink(tokens::SPACE_2);
    let mut top = room.top();
    let mut row = |ui: &Ui, name: &str| {
        let rect = Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), tokens::CONTROL));
        top = rect.bottom() + tokens::SPACE_1;
        rows::plain(ui, rect, label(name))
    };
    if desk.app.film_facts().is_none() {
        desk.app.ready_for_export();
    }
    let Some(film) = desk.app.film_facts() else { return };
    let words = |ui: &Ui, place: Rect, words: &str, look| {
        text_in(ui.painter(), place, Align2::RIGHT_CENTER, words, look, tokens::TEXT);
    };
    words(ui, row(ui, "export.comp"), &film.name, Type::LabelStrong);
    let [w, h] = film.size;
    let rate = app_labels::media::rate(film.fps);
    let facts = format!("{w} \u{d7} {h} \u{b7} {rate} {} \u{b7} {}", label("unit.fps"), film.frames);
    words(ui, row(ui, "export.frames"), &facts, Type::Number);
    let working = desk.app.export.is_working();
    let [size_row, kind_row, alpha_row, place_row] =
        ["export.size", "export.kind", "export.alpha", "export.place"].map(|name| row(ui, name));
    ui.scope(|ui| {
        if working {
            ui.disable();
        }
        size(ui, desk, size_row);
        kind(ui, desk, kind_row);
        let choice = &mut desk.app.export.choice;
        ui.scope(|ui| {
            if !choice.kind().can_have_alpha() {
                ui.disable();
            }
            if switch(ui, ui.scope_id().with("alpha"), alpha_row.right_center(), choice.keeps_alpha()).clicked() {
                choice.alpha = !choice.alpha;
            }
        });
        let path = desk.app.export.path.clone();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let place = small_dropdown(ui, ui.scope_id().with("place"), place_row, &name);
        if tip(place, &path.display().to_string(), None).clicked() {
            desk.app.file_requests.push(FileRequest::ChooseExportPlace);
        }
    });
    end(ui, desk, room.with_min_y(room.bottom() - tokens::TILE));
}

fn size(ui: &Ui, desk: &mut Desk, place: Rect) {
    let name = |divide: u32| format!("{} %", 100 / divide.max(1));
    let now = desk.app.export.choice.divide();
    if let Some(divide) = one_of(ui, "size", place, now, ExportChoice::DIVIDES, name) {
        desk.app.export.choice.set_divide(divide);
    }
}

fn kind(ui: &Ui, desk: &mut Desk, place: Rect) {
    let name = |kind: FilmKind| label(&format!("film_kind.{}", kind.code())).to_owned();
    if let Some(kind) = one_of(ui, "kind", place, desk.app.export.choice.kind(), FilmKind::prores(), name) {
        desk.app.export.choice.set_kind(kind);
    }
}

/// The one that is chosen, with the others in a menu under it.
fn one_of<T: Copy + PartialEq>(
    ui: &Ui,
    id: &str,
    place: Rect,
    now: T,
    all: impl IntoIterator<Item = T>,
    name: impl Fn(T) -> String,
) -> Option<T> {
    let (id, button) = (ui.scope_id().with(id), place.with_min_x(place.right() - 160.0));
    if dropdown(ui, id, button, &name(now)).clicked() {
        menu::open_below(ui, id, button);
    }
    let mut chosen = None;
    menu::show(ui.ctx(), id, |m| {
        for one in all {
            let row = Row { words: &name(one), current: one == now, to_the_right: true, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                chosen = Some(one);
            }
        }
    });
    chosen
}

/// How far it is, and the button that fits.
fn end(ui: &Ui, desk: &mut Desk, room: Rect) {
    let button = room.with_min_x(room.right() - BUTTON);
    let left = room.with_max_x(button.left() - tokens::SPACE_3);
    let press =
        |words: &str, strong| word_button(ui, ui.scope_id().with("run"), button, label(words), strong).clicked();
    let say = |words: &str, color| {
        text_in(ui.painter(), left, Align2::LEFT_CENTER, words, Type::Label, color);
    };
    let said = |words: &str| say(words, tokens::TEXT_MUTED);
    let now = desk.app.export.progress.clone();
    match &now {
        ExportProgress::None | ExportProgress::Failed(..) => {
            // It stands there until he tries again: he may not have been here when it stopped.
            say(&state(&now).0, tokens::DANGER);
            if press("export.start", true) {
                desk.app.start_export();
            }
        }
        ExportProgress::Waiting => {
            said(&state(&now).0);
            if press("export.cancel", false) {
                desk.app.export.progress = ExportProgress::Stopping;
            }
        }
        ExportProgress::Working { .. } | ExportProgress::Checking { .. } => {
            let (words, bar) = left.split_top_bottom_at_y(left.bottom() - tokens::SPACE_2);
            let (far, part) = state(&now);
            // Else it looks the same as when it has stopped for good.
            let far = [far].into_iter().chain(crate::scenes::waits(desk)).collect::<Vec<_>>().join(" \u{b7} ");
            text_in(ui.painter(), words, Align2::LEFT_CENTER, &far, Type::Number, tokens::TEXT);
            progress(ui.painter(), bar, part.unwrap_or_default());
            if press("export.cancel", false) {
                desk.app.export.progress = ExportProgress::Stopping;
            }
        }
        ExportProgress::Stopping => said(&state(&now).0),
        ExportProgress::Done(_) => {
            said(&state(&now).0);
            if press("export.show", false) {
                desk.app.file_requests.push(FileRequest::ShowExport);
            }
        }
    }
}

/// How it goes with a film, in words, and how much of it is done while it is being made.
pub(crate) fn state(now: &ExportProgress) -> (String, Option<f32>) {
    let words = |code: &str| (label(code).to_owned(), None);
    match now {
        ExportProgress::None => Default::default(),
        ExportProgress::Waiting => words("export.waiting"),
        ExportProgress::Working { done, all, left } => {
            let rest = left.map(|s| format!(" \u{b7} {}", length(s))).unwrap_or_default();
            (format!("{done} / {all}{rest}"), Some(*done as f32 / (*all).max(1) as f32))
        }
        ExportProgress::Checking { done, all } => {
            let words = format!("{} {done} / {all}", label("export.checking"));
            (words, Some(*done as f32 / (*all).max(1) as f32))
        }
        ExportProgress::Stopping => words("export.stopping"),
        ExportProgress::Done(_) => words("export.done"),
        ExportProgress::Failed(why, about) => {
            let why = Notice::new(why, about.as_str()).text();
            (format!("{} \u{b7} {why}", label("export.failed")), None)
        }
    }
}

/// 75 s as `1:15`.
pub(crate) fn length(seconds: f64) -> String {
    app_time::format_clock(seconds.ceil().max(0.0) as u64)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_time_that_is_left_can_be_read() {
        assert_eq!([4.2, 75.0, 3661.0].map(super::length), ["0:05", "1:15", "1:01:01"]);
    }
}
