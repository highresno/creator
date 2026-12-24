//! The settings window: its pages to the left, what is on the page to the right.

mod keys_page;

use app_commands::{Preferences, SettingsPage};
use app_labels::text as label;
use app_ui_kit::buttons::{nav_row, switch};
use app_ui_kit::dialog::Dialog;
use app_ui_kit::paint::{standing_line, text};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, rows, slider, tokens, vec2};
use keys_page::KeysPage;

const SIZE: [f32; 2] = [1100.0, 660.0];
const PAGES: f32 = 140.0;
/// The room for the number after a slider.
const VALUE: f32 = 36.0;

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
                });
                if nav_row(ui, ui.scope_id().with(one.code()), row, words, one == *page).clicked() {
                    *page = one;
                }
                row = row.translate(vec2(0.0, tokens::CONTROL + 2.0));
            }
            let room = room.with_min_x(room.left() + tokens::HAIRLINE).shrink(tokens::SPACE_2);
            match page {
                SettingsPage::Appearance => appearance(ui, &mut desk.app.preferences, room),
                SettingsPage::Files => files(ui, &mut desk.app.preferences, room),
                SettingsPage::Keys => keys.show(ui, desk, room),
            }
        });
        self.open = stays;
    }
}

fn appearance(ui: &Ui, preferences: &mut Preferences, room: Rect) {
    let row = room.with_max_y(room.top() + tokens::CONTROL);
    let inside = rows::plain(ui, row, label("preference.brightness"));
    let (now, id) = (preferences.brightness, ui.scope_id().with("brightness"));
    let bar = inside.with_max_x(inside.right() - VALUE);
    preferences.brightness = slider::steps(ui, id, bar, now, (tokens::NORMAL, tokens::LIGHTEST));
    let number = preferences.brightness.to_string();
    text(ui.painter(), inside.right_center(), Align2::RIGHT_CENTER, &number, Type::Number, tokens::TEXT);
}

fn files(ui: &Ui, preferences: &mut Preferences, room: Rect) {
    let mut row = room.with_max_y(room.top() + tokens::CONTROL);
    let switches = [
        ("preference.auto_layer_colors", &mut preferences.auto_layer_colors),
        ("preference.media_row_colors", &mut preferences.media_row_colors),
    ];
    for (name, on) in switches {
        let inside = rows::plain(ui, row, label(name));
        if switch(ui, ui.scope_id().with(name), inside.right_center(), *on).clicked() {
            *on = !*on;
        }
        row = row.translate(vec2(0.0, tokens::CONTROL + tokens::SPACE_1));
    }
}
