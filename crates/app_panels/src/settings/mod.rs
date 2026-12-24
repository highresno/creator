//! The settings window: its pages to the left, what is on the page to the right.

mod keys_page;

use app_commands::{Preferences, SettingsPage};
use app_labels::text as label;
use app_ui_kit::buttons::{nav_row, switch};
use app_ui_kit::dialog::Dialog;
use app_ui_kit::paint::{standing_line, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Rect, Ui, vec2};
use keys_page::KeysPage;

const SIZE: [f32; 2] = [1100.0, 660.0];
const PAGES: f32 = 140.0;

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
            standing_line(ui.painter(), pages.right(), pages.top(), pages.bottom(), tokens::BORDER);
            let mut row = Rect::from_min_size(
                pages.min + vec2(tokens::SPACE_1, tokens::SPACE_1),
                vec2(PAGES - 2.0 * tokens::SPACE_1, tokens::CONTROL),
            );
            for one in SettingsPage::ALL {
                let words = label(match one {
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
                SettingsPage::Files => files(ui, &mut desk.app.preferences, room),
                SettingsPage::Keys => keys.show(ui, desk, room),
            }
        });
        self.open = stays;
    }
}

fn files(ui: &Ui, preferences: &mut Preferences, room: Rect) {
    let mut row = room.with_max_y(room.top() + tokens::CONTROL);
    let switches = [
        ("preference.auto_layer_colors", &mut preferences.auto_layer_colors),
        ("preference.media_row_colors", &mut preferences.media_row_colors),
    ];
    for (name, on) in switches {
        ui.painter().rect_filled(row, tokens::SQUARE, tokens::SURFACE_RAISED);
        let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
        text_in(ui.painter(), inside, Align2::LEFT_CENTER, label(name), Type::Label, tokens::TEXT_MUTED);
        if switch(ui, ui.scope_id().with(name), inside.right_center(), *on).clicked() {
            *on = !*on;
        }
        row = row.translate(vec2(0.0, tokens::CONTROL + tokens::SPACE_1));
    }
}
