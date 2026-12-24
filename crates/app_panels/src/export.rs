//! The window for making a film: what of, which kind, where to, and how far it has come.

use app_commands::{ExportProgress, FileRequest, FilmKind};
use app_labels::text as label;
use app_ui_kit::buttons::{dropdown, small_dropdown, switch, tip, word_button};
use app_ui_kit::dialog::Dialog;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{progress, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, pos2, rows, vec2};

const SIZE: [f32; 2] = [460.0, 256.0];
const BUTTON: f32 = 116.0;

#[derive(Default)]
pub struct ExportWindow {
    pub dialog: Dialog,
    open: bool,
}

impl ExportWindow {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        if self.open {
            let title = label("export.title");
            let (_, stays) = self.dialog.show(ctx, "export", title, SIZE.into(), |ui, body| inside(ui, desk, body));
            self.open = stays;
        }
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
    let project = desk.app.store.project();
    let Some(comp) = desk.app.export.comp.and_then(|c| project.comp(c)) else { return };
    let words = |ui: &Ui, place: Rect, words: &str, look| {
        text_in(ui.painter(), place, Align2::RIGHT_CENTER, words, look, tokens::TEXT);
    };
    words(ui, row(ui, "export.comp"), &app_labels::name(&comp.name, None), Type::LabelStrong);
    let frames = comp.range.end.0 - comp.range.start.0;
    let [w, h] = comp.size;
    let rate = comp.fps.per_second();
    let facts = format!("{w} \u{d7} {h} \u{b7} {rate} {} \u{b7} {frames}", label("unit.fps"));
    words(ui, row(ui, "export.frames"), &facts, Type::Number);
    let working = desk.app.export.is_working();
    let (kind_row, alpha_row, place_row) = (row(ui, "export.kind"), row(ui, "export.alpha"), row(ui, "export.place"));
    ui.scope(|ui| {
        if working {
            ui.disable();
        }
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

fn kind(ui: &Ui, desk: &mut Desk, place: Rect) {
    let name = |kind: FilmKind| label(&format!("film_kind.{}", kind.code())).to_owned();
    let (id, now) = (ui.scope_id().with("kind"), desk.app.export.choice.kind());
    let button = place.with_min_x(place.right() - 160.0);
    if dropdown(ui, id, button, &name(now)).clicked() {
        menu::open(ui.ctx(), id, button.left_bottom() + vec2(0.0, tokens::SPACE_1), button.width());
    }
    menu::show(ui.ctx(), id, |m| {
        for kind in FilmKind::ALL {
            let row = Row { words: &name(kind), current: kind == now, to_the_right: true, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                desk.app.export.choice.set_kind(kind);
            }
        }
    });
}

/// How far it is, and the button that fits.
fn end(ui: &Ui, desk: &mut Desk, room: Rect) {
    let button = room.with_min_x(room.right() - BUTTON);
    let left = room.with_max_x(button.left() - tokens::SPACE_3);
    let press =
        |words: &str, strong| word_button(ui, ui.scope_id().with("run"), button, label(words), strong).clicked();
    let said = |words: &str| {
        text_in(ui.painter(), left, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
    };
    match desk.app.export.progress.clone() {
        ExportProgress::None => {
            if press("export.start", true) {
                desk.app.start_export();
            }
        }
        ExportProgress::Working { done, all, left: seconds } => {
            let (words, bar) = left.split_top_bottom_at_y(left.bottom() - tokens::SPACE_2);
            let part = done as f32 / all.max(1) as f32;
            let rest = seconds.map(|s| format!(" \u{b7} {}", length(s))).unwrap_or_default();
            let far = format!("{done} / {all}{rest}");
            text_in(ui.painter(), words, Align2::LEFT_CENTER, &far, Type::Number, tokens::TEXT);
            progress(ui.painter(), bar, part);
            if press("export.cancel", false) {
                desk.app.export.progress = ExportProgress::Stopping;
            }
        }
        ExportProgress::Stopping => said(label("export.stopping")),
        ExportProgress::Done(_) => {
            said(label("export.done"));
            if press("export.show", false) {
                desk.app.file_requests.push(FileRequest::ShowExport);
            }
        }
    }
}

/// 75 s as `1:15`.
fn length(seconds: f64) -> String {
    let all = seconds.ceil().max(0.0) as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_time_that_is_left_can_be_read() {
        assert_eq!([4.2, 75.0, 3661.0].map(super::length), ["0:05", "1:15", "1:01:01"]);
    }
}
