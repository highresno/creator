//! What is where in the window, and which panel the keys go to.

use crate::playback::Playback;
use crate::properties::Properties;
use crate::search::Search;
use crate::timeline::Timeline;
use crate::top_bar;
use crate::viewer::Viewer;
use app_commands::ViewRequest;
use app_commands::keys::Panel;
use app_project::CompId;
use app_ui_kit::panel::{divider, inside, panel};
use app_ui_kit::{Desk, Rect, TextureId, Ui, keys, panel as frames, pos2, tokens, vec2};

/// A finished picture from the engine, ready to be shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownPicture {
    pub texture: TextureId,
    pub comp: CompId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    #[default]
    Edit,
    PanelLeft,
    ViewerOnly,
}

/// Everything on screen that is not the project: views, open lists, sizes.
pub struct Shell {
    pub(crate) layout: Layout,
    /// How much of the width the viewer has beside Properties, and of the height above the timeline.
    split: [f32; 2],
    hot: Option<Panel>,
    viewer: Viewer,
    timeline: Timeline,
    properties: Properties,
    search: Search,
    playback: Playback,
}

impl Default for Shell {
    fn default() -> Self {
        let split = [0.76, 0.68];
        let (viewer, timeline, properties) = (Viewer::default(), Timeline::default(), Properties);
        let (search, playback) = (Search::default(), Playback::default());
        Self { layout: Layout::Edit, split, hot: None, viewer, timeline, properties, search, playback }
    }
}

const SMALLEST: f32 = 0.15;

impl Shell {
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, picture: Option<ShownPicture>) {
        frames::begin(ui.ctx(), desk);
        self.playback.run(ui, desk);
        let whole = ui.max_rect();
        ui.painter().rect_filled(whole, tokens::SQUARE, tokens::BG);
        let (bar, rest) = whole.split_top_bottom_at_y(whole.top() + tokens::TOP_BAR);
        inside(ui, bar, "top_bar", |ui| top_bar::show(ui, desk, bar, &mut self.layout));
        let room = Rect::from_min_max(rest.min + vec2(tokens::AREA_GAP, 0.0), rest.max - vec2(tokens::AREA_GAP, 0.0));
        let places = self.places(ui, room);
        let pointer = ui.ctx().pointer_latest_pos();
        // While something is dragged it stays the panel where that began.
        if !ui.ctx().input(|i| i.pointer.any_down()) {
            let under = places.iter().find(|(_, r)| pointer.is_some_and(|p| r.contains(p)));
            self.hot = under.map(|(p, _)| *p).or(self.hot);
        }
        for (which, rect) in places {
            let inner = panel(ui, which, rect, self.hot == Some(which));
            inside(ui, inner.head, "head", |ui| match which {
                Panel::Viewer => self.viewer.head(ui, desk, inner.head),
                Panel::Timeline => self.timeline.head(ui, desk, inner.head),
                Panel::Properties | Panel::Nodes | Panel::Media => {}
            });
            inside(ui, inner.body, which.code(), |ui| match which {
                Panel::Viewer => self.viewer.body(ui, desk, inner.body, picture),
                Panel::Timeline => self.timeline.body(ui, desk, inner.body),
                Panel::Properties => self.properties.body(ui, desk, inner.body),
                Panel::Nodes | Panel::Media => {}
            });
        }
        self.search.show(ui, desk);
        // Last, when it is known what is under the pointer.
        keys::run(ui.ctx(), desk, self.hot);
        self.requests(ui, desk);
    }

    /// How much smaller than the comp its picture may be made now.
    pub fn picture_divide(&self) -> u32 {
        self.viewer.divide()
    }

    fn places(&mut self, ui: &Ui, room: Rect) -> Vec<(Panel, Rect)> {
        let gap = tokens::AREA_GAP;
        let [across, down] = self.split;
        if self.layout == Layout::ViewerOnly {
            return vec![(Panel::Viewer, room)];
        }
        let y = room.top() + ((room.height() - gap) * down).round();
        let (above, below) = (room.with_max_y(y), room.with_min_y(y + gap));
        let part = if self.layout == Layout::PanelLeft { 1.0 - across } else { across };
        let x = above.left() + ((above.width() - gap) * part).round();
        let (left, right) = (above.with_max_x(x), above.with_min_x(x + gap));
        let standing = Rect::from_min_max(pos2(x, above.top()), pos2(x + gap, above.bottom()));
        let lying = Rect::from_min_max(pos2(room.left(), y), pos2(room.right(), y + gap));
        let id = ui.scope_id();
        let turned = if self.layout == Layout::PanelLeft { -1.0 } else { 1.0 };
        let by = [
            divider(ui, id.with("across"), standing) * turned / room.width(),
            divider(ui, id.with("down"), lying) / room.height(),
        ];
        let [more_across, more_down] = by;
        let fits = |n: f32| n.clamp(SMALLEST, 1.0 - SMALLEST);
        self.split = [fits(across + more_across), fits(down + more_down)];
        let (viewer, properties) = if self.layout == Layout::PanelLeft { (right, left) } else { (left, right) };
        vec![(Panel::Viewer, viewer), (Panel::Properties, properties), (Panel::Timeline, below)]
    }

    fn requests(&mut self, ui: &Ui, desk: &mut Desk) {
        for request in std::mem::take(&mut desk.app.requests) {
            match request {
                ViewRequest::OpenSearch => self.search.open(ui),
                ViewRequest::FrameAll(Panel::Timeline) => self.timeline.fit(),
                ViewRequest::FrameAll(_) => self.viewer.fit(),
                // Writing in the viewer comes with the text tool.
                ViewRequest::EditText => {}
            }
            ui.ctx().request_repaint();
        }
    }
}
