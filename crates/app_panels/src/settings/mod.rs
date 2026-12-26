//! The settings window: its pages to the left, what is on the page to the right.

mod keys_page;

use app_commands::{AiProgram, App, FileRequest, Preferences, SettingsPage};
use app_labels::text as label;
use app_ui_kit::buttons::{nav_row, switch, tip, word_button};
use app_ui_kit::dialog::Dialog;
use app_ui_kit::paint::{end_of, standing_line, text, width};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, rows, slider, tokens, vec2};
use keys_page::KeysPage;

const SIZE: [f32; 2] = [1100.0, 660.0];
const PAGES: f32 = 140.0;
/// The room for the number after a slider.
const VALUE: f32 = 36.0;
/// The button that connects an AI.
const CONNECT: f32 = 96.0;

#[derive(Default)]
pub struct Settings {
    pub dialog: Dialog,
    open: bool,
    page: SettingsPage,
    keys: KeysPage,
}

impl Settings {
    pub fn open(&mut self, page: Option<SettingsPage>) {
        self.open = true;
        self.page = page.unwrap_or(self.page);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        if !self.open {
            return;
        }
        let Self { dialog, page, keys, .. } = self;
        let (_, stays) = dialog.show(ctx, "settings", label("settings.title"), SIZE.into(), |ui, body| {
            let (pages, room) = body.split_left_right_at_x(body.left() + PAGES);
            standing_line(ui.painter(), pages.right(), pages.top(), pages.bottom(), tokens::border());
            let mut row = Rect::from_min_size(
                pages.min + vec2(tokens::SPACE_1, tokens::SPACE_1),
                vec2(PAGES - 2.0 * tokens::SPACE_1, tokens::CONTROL),
            );
            for one in SettingsPage::ALL {
                let words = label(match one {
                    SettingsPage::Appearance => "settings_page.appearance",
                    SettingsPage::Files => "settings_page.files",
                    SettingsPage::Keys => "settings_page.keys",
                    SettingsPage::Ai => "settings_page.ai",
                });
                if nav_row(ui, ui.scope_id().with(one.code()), row, words, one == *page).clicked() {
                    *page = one;
                }
                row = row.translate(vec2(0.0, tokens::CONTROL + 2.0));
            }
            let room = room.with_min_x(room.left() + tokens::HAIRLINE).shrink(tokens::SPACE_2);
            match page {
                SettingsPage::Appearance => appearance(ui, &mut desk.app.preferences, room),
                SettingsPage::Files => files(ui, &mut desk.app, room),
                SettingsPage::Keys => keys.show(ui, desk, room),
                SettingsPage::Ai => ai(ui, &mut desk.app, room),
            }
        });
        self.open = stays;
    }
}

fn appearance(ui: &Ui, preferences: &mut Preferences, room: Rect) {
    let inside = rows::plain(ui, first_row(room), label("preference.brightness"));
    let (now, id) = (preferences.brightness, ui.scope_id().with("brightness"));
    let bar = inside.with_max_x(inside.right() - VALUE);
    preferences.brightness = slider::steps(ui, id, bar, now, (tokens::NORMAL, tokens::LIGHTEST));
    let number = preferences.brightness.to_string();
    text(ui.painter(), inside.right_center(), Align2::RIGHT_CENTER, &number, Type::Number, tokens::TEXT);
}

fn files(ui: &Ui, app: &mut App, room: Rect) {
    let preferences = &mut app.preferences;
    let colors = ("preference.auto_layer_colors", &mut preferences.auto_layer_colors);
    let row = switch_row(ui, room, colors);
    let row = switch_row(ui, row, ("preference.media_row_colors", &mut preferences.media_row_colors));
    let row = switch_row(ui, row, ("preference.new_layers_at_playhead", &mut preferences.new_layers_at_playhead));
    let inside = rows::plain(ui, first_row(row), label("preference.library"));
    let words = label("settings.choose");
    let wide = width(ui.painter(), words, Type::LabelStrong) + 2.0 * tokens::SPACE_3;
    let button = inside.with_min_x(inside.right() - wide).shrink2(vec2(0.0, 2.0));
    if word_button(ui, ui.scope_id().with("library"), button, words, false).clicked() {
        app.file_requests.push(FileRequest::ChooseLibrary);
    }
    if let Some(folder) = &app.library_folder {
        let path = folder.display().to_string();
        let room = inside.with_max_x(button.left() - tokens::SPACE_2);
        let short = end_of(ui.painter(), &path, room.width(), Type::Label);
        text(ui.painter(), room.right_center(), Align2::RIGHT_CENTER, &short, Type::Label, tokens::TEXT);
        tip(ui.interact(room, ui.scope_id().with("library_path"), app_ui_kit::Sense::hover()), &path, None);
    }
}

/// Whether an AI may work in the app, and the programs it is asked from.
fn ai(ui: &Ui, app: &mut App, room: Rect) {
    let mut left = switch_row(ui, room, ("preference.ai_may_work", &mut app.preferences.ai_may_work));
    for program in AiProgram::ALL {
        let inside = rows::plain(ui, first_row(left), label(program.label()));
        let button = inside.with_min_x(inside.right() - CONNECT).shrink2(vec2(0.0, 2.0));
        if word_button(ui, ui.scope_id().with(program.label()), button, label("settings.connect"), false).clicked() {
            app.preferences.ai_may_work = true;
            app.file_requests.push(FileRequest::ConnectAi(program));
        }
        left = under_row(left);
    }
}

/// Gives the room under it.
fn switch_row(ui: &Ui, room: Rect, (name, on): (&str, &mut bool)) -> Rect {
    let inside = rows::plain(ui, first_row(room), label(name));
    if switch(ui, ui.scope_id().with(name), inside.right_center(), *on).clicked() {
        *on = !*on;
    }
    under_row(room)
}

fn first_row(room: Rect) -> Rect {
    room.with_max_y(room.top() + tokens::CONTROL)
}

fn under_row(room: Rect) -> Rect {
    room.with_min_y(room.top() + tokens::CONTROL + tokens::SPACE_1)
}
