use crate::shell::Layout;
use app_project::CompId;
use app_ui_kit::buttons::{Button, command_button, word_tab};
use app_ui_kit::icons::icon;
use app_ui_kit::paint::{frame, standing_line, text, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, brand, pos2, vec2};

const LAYOUTS: [(Layout, &str); 3] = [
    (Layout::Edit, "layout.edit"),
    (Layout::PanelLeft, "layout.panel_left"),
    (Layout::ViewerOnly, "layout.viewer_only"),
];

pub fn show(ui: &Ui, desk: &mut Desk, bar: Rect, layout: &mut Layout) {
    brand(ui.painter(), Rect::from_min_size(bar.min + vec2(8.0, 4.0), vec2(tokens::TILE, tokens::TILE)));
    let after = tabs(ui, desk, bar);
    let plus = Rect::from_min_size(pos2(after + 4.0, bar.top() + 7.0), vec2(tokens::TAB, tokens::TAB));
    command_button(ui, desk, Button::new("plus_thin").icon_size(tokens::ICON_LARGE), "comp.new", plus);
    layouts(ui, bar, layout);
}

/// The open comps. Gives where the last one ends.
fn tabs(ui: &Ui, desk: &mut Desk, bar: Rect) -> f32 {
    let mut left = bar.left() + 52.0;
    let comps: Vec<(CompId, String)> =
        desk.app.store.project().comps().map(|c| (c.id, app_labels::name(&c.name, None))).collect();
    for (id, name) in comps {
        let wide = width(ui.painter(), &name, Type::Menu) + 64.0;
        let rect = Rect::from_min_size(pos2(left, bar.top() + 7.0), vec2(wide, tokens::TAB));
        let current = desk.app.session.comp == Some(id);
        let response = ui.interact(rect, ui.scope_id().with(id), Sense::click());
        let (painter, color) = (ui.painter(), if current { tokens::TEXT } else { tokens::TEXT_MUTED });
        if current || response.hovered() {
            painter.rect_filled(rect, tokens::RADIUS, tokens::SURFACE_RAISED);
        }
        if current {
            frame(painter, rect, tokens::RADIUS, tokens::BORDER);
        }
        let sign = if current { tokens::ACCENT } else { color };
        icon(painter, "command.comp.switch", rect.left_center() + vec2(17.0, 0.0), tokens::ICON, sign);
        text(painter, rect.left_center() + vec2(33.0, 0.0), Align2::LEFT_CENTER, &name, Type::Menu, color);
        if response.clicked() && !current {
            desk.app.open_comp(id);
        }
        left = rect.right() + 2.0;
    }
    left - 2.0
}

fn layouts(ui: &Ui, bar: Rect, layout: &mut Layout) {
    let mut right = bar.right() - 8.0;
    for (which, label) in LAYOUTS.iter().rev() {
        let words = app_labels::text(label);
        let wide = width(ui.painter(), words, Type::Menu) + 24.0;
        let rect = Rect::from_min_size(pos2(right - wide, bar.top() + 6.0), vec2(wide, tokens::CONTROL));
        if word_tab(ui, ui.scope_id().with(label), rect, words, *which == *layout).clicked() {
            *layout = *which;
        }
        right = rect.left() - 2.0;
    }
    standing_line(ui.painter(), right - 7.0, bar.top() + 6.0, bar.top() + 34.0, tokens::BORDER);
}
