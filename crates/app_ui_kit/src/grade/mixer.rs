//! The colours one by one: a page each for hue, saturation and luminance.

use super::Tool;
use crate::Desk;
use crate::buttons::{Button, chosen_tab, tip};
use crate::paint::width;
use crate::tokens::{self, Type};
use app_project::ItemId;
use app_project::schema::{MIXED, ParamSpec};
use egui::{Color32, Rect, Response, Ui, pos2, vec2};

/// Where each colour is on the circle, in the order of [`MIXED`].
pub(super) const HUES: [f64; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 270.0, 300.0];

/// The page a value is on, and its colour.
pub(super) fn parts(spec: &ParamSpec) -> Option<(usize, &'static str)> {
    let (what, color) = spec.key.strip_prefix("mix_")?.split_once('_')?;
    let [pages, colors] = MIXED;
    Some((pages.iter().position(|p| *p == what)?, colors.iter().find(|c| **c == color)?))
}

/// The colour itself.
pub(super) fn hue(spec: &ParamSpec) -> Option<f64> {
    let [_, colors] = MIXED;
    HUES.get(colors.iter().position(|c| *c == parts(spec).map_or("", |(_, color)| color))?).copied()
}

pub(super) fn track(spec: &ParamSpec) -> Option<Vec<Color32>> {
    let (page, _) = parts(spec)?;
    let own = hue(spec)?;
    let at = HUES.iter().position(|h| *h == own)?;
    let near = |by: usize| HUES.get((at + by) % HUES.len()).copied().unwrap_or_default();
    Some(match page {
        0 => [7, 0, 1].map(|by| tokens::tone(near(by), 0.65, 0.55)).to_vec(),
        1 => vec![tokens::tone(own, 0.0, 0.55), tokens::tone(own, 0.9, 0.55)],
        _ => vec![tokens::tone(own, 0.6, 0.18), tokens::tone(own, 0.7, 0.8)],
    })
}

/// The names of the pages, and the button for pulling at a colour in the picture.
pub(super) fn pages(ui: &mut Ui, desk: &mut Desk, effect: ItemId, place: Rect) -> f32 {
    let row = Rect::from_min_size(
        pos2(place.left() + tokens::SPACE_2, place.top() + tokens::SPACE_1),
        vec2(place.width() - 2.0 * tokens::SPACE_2, tokens::CONTROL_SMALL),
    );
    let wide_of = |words: &str| width(ui.painter(), words, Type::Menu) + 2.0 * tokens::SPACE_2 + 2.0;
    let whole = ["grade.hue", "grade.saturation", "grade.luminance"].map(app_labels::text);
    let needed = whole.map(wide_of).iter().sum::<f32>() + 3.0 * tokens::SPACE_1 + tokens::CONTROL_SMALL;
    // Where there is little room they have shorter names, and share it evenly.
    let evenly = (row.width() - tokens::CONTROL_SMALL - 3.0 * tokens::SPACE_1) / 3.0;
    let tabs = if needed <= row.width() {
        whole.map(|words| (words, wide_of(words)))
    } else {
        ["grade.hue", "grade.saturation_tight", "grade.luminance_tight"].map(|name| (app_labels::text(name), evenly))
    };
    let mut left = row.left();
    for (page, (words, wide)) in tabs.into_iter().enumerate() {
        let tab = Rect::from_min_size(pos2(left, row.top()), vec2(wide, row.height()));
        let id = ui.scope_id().with(("mixer_page", effect, page));
        if chosen_tab(ui, id, tab, words, desk.grading.page == page).clicked() {
            desk.grading.page = page;
        }
        left = tab.right() + tokens::SPACE_1;
    }
    let place_of_button = Rect::from_min_size(
        pos2(row.right() - tokens::CONTROL_SMALL, row.top()),
        egui::Vec2::splat(tokens::CONTROL_SMALL),
    );
    button(ui, desk, effect, Tool::Mixer, place_of_button);
    row.height() + 2.0 * tokens::SPACE_1
}

/// Takes a tool, or puts it back.
pub(crate) fn button(ui: &Ui, desk: &mut Desk, effect: ItemId, tool: Tool, rect: Rect) -> Response {
    let on = desk.grading.tool == Some((effect, tool));
    let button = Button::new(tool.icon()).on(on).icon_size(tokens::ICON_SMALL);
    let response = button.show(ui, ui.scope_id().with(("take_from_picture", effect, tool.words())), rect);
    if response.clicked() {
        desk.grading.tool = (!on).then_some((effect, tool));
    }
    tip(response, app_labels::text(tool.words()), None)
}

impl Tool {
    pub(super) fn icon(self) -> &'static str {
        if self == Self::Mixer { "pull_color" } else { "pipette" }
    }

    fn words(self) -> &'static str {
        match self {
            Self::White => "grade.pick_white",
            Self::Haze => "grade.pick_haze",
            Self::Mixer => "grade.pull_color",
        }
    }
}
