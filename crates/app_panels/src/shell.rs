//! What is where in the window, and which panel the keys go to.

use crate::assets::Assets;
use crate::assets::save::SaveAssetWindow;
use crate::closing::{ClosingWindow, SaveWindow};
use crate::docking::Docking;
use crate::easing::{self, Easing};
use crate::export::ExportWindow;
use crate::files::FilesWindow;
use crate::media::Media;
use crate::nodes::Nodes;
use crate::notices::Notices;
use crate::properties::Properties;
use crate::scenes::ScenesWindow;
use crate::search::Search;
use crate::settings::Settings;
use crate::timeline::Timeline;
use crate::top_bar::TopBar;
use crate::viewer::Viewer;
use app_commands::keys::Panel;
use app_commands::places::Bounds;
use app_commands::{App, DrawnKind, ViewRequest};
use app_geom::space::View;
use app_project::CompId;
use app_ui_kit::panel::inside;
use app_ui_kit::window_frame;
use app_ui_kit::{
    Desk, Rect, TextureId, Ui, carry, cursors, fields, keys, paint, panel as frames, rename, tokens, vec2,
};

/// A finished picture from the engine, ready to be shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownPicture {
    pub texture: TextureId,
    pub comp: CompId,
    /// The part of the endless picture it shows, when space is looked at from outside. `None` = the comp.
    pub area: Option<Bounds>,
    /// A film or a scene is slow, and what is seen of it is not the right frame yet.
    pub is_late: bool,
}

/// What the engine has for the viewer now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShownPictures {
    pub main: Option<ShownPicture>,
    /// The film as the camera sees it, for the corner while he looks at space from outside.
    pub film: Option<ShownPicture>,
}

/// The picture the viewer needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WantedPicture {
    /// The largest halving that still gives a pixel for every pixel on the screen.
    pub divide: u32,
    /// He is so near that he wants to see each pixel, and not a smooth picture.
    pub has_edges: bool,
    /// Space seen from outside, and the part of that picture that is on the screen.
    pub free: Option<(View, Bounds)>,
    /// He also sees the film small in a corner: its halving.
    pub film: Option<u32>,
}

/// Everything on screen that is not the project: views, open lists, sizes.
#[derive(Default)]
pub struct Shell {
    pub(crate) docking: Docking,
    top_bar: TopBar,
    viewer: Viewer,
    pub(crate) timeline: Timeline,
    pub(crate) properties: Properties,
    media: Media,
    assets: Assets,
    save_asset: SaveAssetWindow,
    nodes: Nodes,
    render: Nodes,
    easing: Easing,
    search: Search,
    pub(crate) settings: Settings,
    pub(crate) export: ExportWindow,
    pub(crate) scenes: ScenesWindow,
    pub(crate) files: FilesWindow,
    closing: ClosingWindow,
    save: SaveWindow,
    notices: Notices,
}

impl Shell {
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, pictures: ShownPictures) {
        frames::begin(ui.ctx(), desk);
        carry::begin(ui.ctx());
        self.viewer.begin();
        tokens::set_brightness(ui.ctx(), desk.app.preferences.brightness);
        tokens::set_mode(ui.ctx(), desk.app.mode());
        desk.app.settle_tracks();
        let whole = ui.max_rect();
        ui.painter().rect_filled(whole, tokens::SQUARE, tokens::bg());
        let (bar, rest) = whole.split_top_bottom_at_y(whole.top() + tokens::TOP_BAR);
        inside(ui, bar, "top_bar", |ui| self.top_bar.show(ui, desk, bar, &mut self.docking));
        let room = Rect::from_min_max(rest.min + vec2(tokens::AREA_GAP, 0.0), rest.max - vec2(tokens::AREA_GAP, 0.0));
        let Self { docking, viewer, timeline, properties, media, assets, nodes, render, easing, .. } = self;
        easing::stop_picking(ui.ctx(), desk);
        let mut away = vec![Panel::Nodes, Panel::Render, Panel::Media];
        // The panel it hangs in says so again.
        desk.app.session.hangs = false;
        docking.show(ui, desk, room, &mut |ui, desk, which, room| {
            away.retain(|panel| *panel != which);
            // While a panel is drawn its own nodes are at hand.
            desk.app.session.nodes.turn_to(Some(which));
            app_ui_kit::number_box::new_panel(ui.ctx());
            inside(ui, room.head, &format!("{}_head", which.code()), |ui| match which {
                Panel::Viewer => viewer.head(ui, desk, room.head),
                Panel::Timeline => timeline.head(ui, desk, room.head),
                Panel::Media => media.head(ui, desk, room.head),
                Panel::Assets => assets.head(ui, desk, room.head),
                Panel::Nodes => nodes.head(ui, desk, room.head),
                Panel::Render => render.head(ui, desk, room.head),
                Panel::Easing => easing::head(ui, desk, room.head),
                Panel::Properties => {}
            });
            inside(ui, room.body, which.code(), |ui| match which {
                Panel::Viewer => viewer.body(ui, desk, room.body, pictures),
                Panel::Timeline => timeline.body(ui, desk, room.body),
                Panel::Properties => properties.body(ui, desk, room.body),
                Panel::Media => media.body(ui, desk, room.body),
                Panel::Assets => assets.body(ui, desk, room.body),
                Panel::Nodes => nodes.body(ui, desk, room.body),
                Panel::Render => render.body(ui, desk, room.body),
                Panel::Easing => easing.body(ui, desk, room.body),
            });
        });
        self.mark(ui, desk);
        for panel in away {
            if panel == Panel::Media {
                self.media.away(ui, desk);
                continue;
            }
            desk.app.session.nodes.turn_to(Some(panel));
            let canvas = if panel == Panel::Render { &mut self.render } else { &mut self.nodes };
            canvas.away(desk);
        }
        desk.app.enter_panel(self.docking.hot());
        carry::end(ui.ctx());
        crate::layer_menus::show(ui.ctx(), desk);
        crate::comp_menus::show(ui.ctx(), desk);
        fields::floating(ui, desk);
        // The key that closes it does nothing else.
        let chooses = desk.app.browse.open.is_some();
        let dialog_open = chooses || self.has_dialog() || desk.app.stays.is_some() || desk.app.asks_to_save;
        self.settings.show(ui.ctx(), desk);
        self.export.show(ui.ctx(), desk);
        self.scenes.show(ui.ctx(), desk);
        self.files.show(ui.ctx(), desk);
        // Before the one it waits for, else the same Esc would close both.
        self.save.show(ui.ctx(), desk);
        self.closing.show(ui.ctx(), desk);
        self.save_asset.show(ui.ctx(), desk);
        self.search.show(ui, desk);
        self.notices.show(ui, desk);
        // Last, when it is known what is under the pointer.
        desk.app.enter_panel(self.docking.hot());
        if !dialog_open {
            keys::run(ui.ctx(), desk, desk.app.panel);
        }
        self.requests(ui, desk);
        self.viewer.end(desk);
        Viewer::pie(ui, desk);
        window_frame::edges(ui.ctx());
        cursors::finish(ui.ctx());
    }

    fn has_dialog(&self) -> bool {
        self.settings.is_open()
            || self.export.0.is_open()
            || self.scenes.0.is_open()
            || self.save_asset.window.is_open()
    }

    /// The panel a search is about has a thin violet edge, and a dashed one where some layers, effects or nodes are alone.
    fn mark(&self, ui: &Ui, desk: &Desk) {
        let area_of =
            |which| self.docking.shown().iter().find(|(panel, _)| Some(*panel) == which).map(|(_, area)| *area);
        let alone = [
            (Panel::Viewer, desk.app.solo_in_viewer().is_some()),
            (Panel::Properties, !desk.app.solo_parts().is_empty()),
            (Panel::Nodes, !desk.app.session.nodes.of(Panel::Nodes).solo.is_empty()),
        ];
        for area in alone.into_iter().filter(|a| a.1).filter_map(|a| area_of(Some(a.0))) {
            paint::solo_frame(ui.painter(), area);
        }
        let open = [
            (Timeline::is_searching(ui.ctx()), Panel::Timeline),
            (self.nodes.is_searching(), Panel::Nodes),
            (self.render.is_searching(), Panel::Render),
        ];
        let about = self.search.about().or_else(|| open.into_iter().find(|(is_open, _)| *is_open).map(|(_, p)| p));
        if let Some(area) = area_of(about) {
            paint::frame(ui.painter(), area, tokens::RADIUS, tokens::accent());
        }
    }

    /// The picture the viewer needs now.
    pub fn wanted_picture(&self, app: &App) -> WantedPicture {
        self.viewer.wanted(app)
    }

    /// How large the comp is seen: 1 = a pixel on the screen for every pixel of it.
    pub fn viewer_zoom(&self) -> f32 {
        self.viewer.zoom()
    }

    /// Where a point of the comp is on the screen. `None` = the viewer is not seen.
    pub fn seen_at(&self, at: app_geom::Point) -> Option<app_ui_kit::Pos2> {
        self.viewer.seen_at(at)
    }

    /// The panels that are seen, and where. From the picture he sees now.
    pub fn panels(&self) -> Vec<(Panel, Rect)> {
        self.docking.shown().to_vec()
    }

    /// The names of his layouts, from the left.
    pub fn layouts(&self) -> Vec<String> {
        self.docking.layouts.all().iter().map(|l| app_labels::name(&l.name, None)).collect()
    }

    /// The short messages that are on screen.
    pub fn messages(&self) -> Vec<String> {
        self.notices.texts()
    }

    /// What commands ask of the window.
    fn requests(&mut self, ui: &Ui, desk: &mut Desk) {
        for request in std::mem::take(&mut desk.app.requests) {
            match request {
                ViewRequest::OpenSearch => self.search.open(ui, desk),
                ViewRequest::FrameAll(Panel::Timeline) => self.timeline.fit(),
                ViewRequest::Layout(what) => self.docking.request(desk, what),
                ViewRequest::Rename(thing) => rename::start(ui.ctx(), desk, thing),
                ViewRequest::EditExpression => {
                    if let Some(at) = desk.app.session.pointed.value.clone() {
                        fields::code::open(ui.ctx(), desk, &at, "");
                    }
                }
                ViewRequest::FrameSelected(Panel::Properties) => self.properties.look(true),
                ViewRequest::FrameAll(Panel::Properties) => self.properties.look(false),
                ViewRequest::ToggleList(Panel::Properties) => self.properties.toggle_list(),
                ViewRequest::ToggleList(_) => {}
                ViewRequest::PickParent => crate::layer_menus::parent(ui.ctx(), None),
                ViewRequest::PickMask => crate::layer_menus::drawn(ui.ctx(), DrawnKind::Mask),
                ViewRequest::PickPainting => crate::layer_menus::drawn(ui.ctx(), DrawnKind::Painting),
                ViewRequest::PickLabel => crate::layer_menus::label(ui.ctx()),
                ViewRequest::PickComp => crate::comp_menus::choose(ui.ctx()),
                ViewRequest::OpenUpdates => self.top_bar.updates.open(),
                ViewRequest::OpenExport => self.export.0.open(),
                ViewRequest::OpenScenes => self.scenes.0.open(),
                ViewRequest::OpenSettings(page) => self.settings.open(page),
                ViewRequest::SaveAsset(what) => self.save_asset.open(desk, what),
                ViewRequest::RenameAsset => self.assets.rename(ui.ctx(), desk),
                ViewRequest::SearchMedia => self.media.search_asked(),
                ViewRequest::PickColorProfile => self.media.pick_color_profile(ui),
                ViewRequest::OpenTools(Panel::Viewer) => Viewer::open_pie(ui),
                ViewRequest::Nodes(panel, what) => {
                    let was = desk.app.session.nodes.turn_to(Some(panel));
                    let asked = if panel == Panel::Render { &mut self.render } else { &mut self.nodes };
                    asked.asked(ui.ctx(), desk, what);
                    desk.app.session.nodes.turn_to(Some(was));
                }
                other => {
                    if !self.viewer.asked(ui, desk, other) {
                        self.timeline.ask(other);
                    }
                }
            }
            ui.ctx().request_repaint();
        }
        if let Some(names) = desk.app.copied_names.take() {
            ui.ctx().copy_text(names);
        }
    }
}
