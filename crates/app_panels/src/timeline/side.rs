//! The panel at the right of the clips and its pages: a map of the whole timeline, the groups of layers, and all markers.

use super::groups::Groups;
use super::map::{Map, Seen};
use super::markers;
use super::view::View;
use app_commands::SideTab;
use app_project::{Comp, LayerId, MarkerId};
use app_ui_kit::paint::standing_line;
use app_ui_kit::panel::{divider, icon_tabs, inside, pulled};
use app_ui_kit::{Desk, Rect, Ui, scroll, tokens, vec2};

/// Where he wants to be in the timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// This time, and so far up from the lowest row, in the middle.
    Look([f64; 2]),
    /// A layer, and the frame he pointed at on it.
    Layer(LayerId, Option<f64>),
    Marker(MarkerId),
    /// As it was before he took hold of the map, and whether he had moved it himself by then.
    Back(View, bool),
}

#[derive(Debug)]
pub struct Side {
    pub width: f32,
    groups: Groups,
    map: Map,
}

impl Default for Side {
    fn default() -> Self {
        Self { width: tokens::SIDE_WIDTH, groups: Groups::default(), map: Map::default() }
    }
}

impl Side {
    /// How wide it is in a panel as wide as this. It gives way to the names and the clips.
    pub fn room(&self, body: Rect) -> f32 {
        let most = (body.width() * tokens::SIDE_MOST).max(tokens::SIDE_LEAST);
        let free = (body.width() - tokens::NAMES_LEAST - tokens::CLIPS_LEAST).max(0.0);
        self.width.clamp(tokens::SIDE_LEAST, most).min(free)
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, comp: &Comp, seen: Seen, rect: Rect) -> Option<Ask> {
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface());
        standing_line(ui.painter(), rect.left(), rect.top(), rect.bottom(), tokens::border());
        let (page, strip) = rect.split_left_right_at_x((rect.right() - tokens::ICON_TABS).max(rect.left()));
        let page = page.with_min_x(page.left() + tokens::HAIRLINE);
        let shown = desk.app.session.timeline.side;
        icon_tabs(ui, desk, strip, &SideTab::ALL.map(SideTab::command), shown.command());
        let ask = inside(ui, page, shown.command(), |ui| match shown {
            SideTab::Map => self.map.show(ui, desk, comp, seen, &mut self.groups, page),
            SideTab::Groups => {
                self.groups.show(ui, desk, comp, page);
                self.groups.went.take().map(|l| Ask::Layer(l, None))
            }
            SideTab::Markers => scroll::down(ui, "markers", |ui| markers::list(ui, desk, comp.fps)).map(Ask::Marker),
        });
        self.grip(ui, rect);
        ask
    }

    fn grip(&mut self, ui: &Ui, rect: Rect) {
        let line = Rect::from_center_size(rect.left_center(), vec2(tokens::SPACE_1, rect.height()));
        let id = ui.scope_id().with("grip");
        let held = ui.ctx().is_being_dragged(id);
        let response = divider(ui, id, line, held);
        self.width = pulled(&response, self.width, -1.0).max(tokens::SIDE_LEAST);
    }
}
