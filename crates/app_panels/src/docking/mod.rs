//! Moving the panels around: edges, corners, heads, windows that float, tabs and layouts, all by dragging.

mod drag;
mod layouts;
mod menus;
mod places;
mod tree;

pub use layouts::Layouts;

use app_commands::keys::Panel;
use app_commands::{LayoutFacts, LayoutRequest, Mode, Notice};
use app_ui_kit::panel::{self, Inside, TabAsk};
use app_ui_kit::{Area, Context, CursorIcon, Desk, Id, LayerId, Order, PointerButton, Pos2, Rect, Response, Sense, Ui};
use app_ui_kit::{keys, landing, menu, pos2, text_input, tokens, vec2};
use drag::Drag;
use layouts::{LayoutStep, Told};
use places::{AreaAt, DividerAt, Places};

#[derive(Default)]
pub struct Docking {
    pub layouts: Layouts,
    /// This one covers all the others for now.
    maximized: Option<Panel>,
    drag: Option<Drag>,
    /// The panel under the pointer. Keys go to it.
    hot: Option<Panel>,
    shown: Vec<(Panel, Rect)>,
    /// The current layout is new: he gives it a name.
    pub(crate) names_new: bool,
}

/// Draws what is in a panel.
pub type Draw<'a> = dyn FnMut(&mut Ui, &mut Desk, Panel, Inside) + 'a;

impl Docking {
    pub fn hot(&self) -> Option<Panel> {
        self.hot
    }

    pub fn shown(&self) -> &[(Panel, Rect)] {
        &self.shown
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect, draw: &mut Draw<'_>) {
        let places = self.places(room);
        self.shown = places.areas.iter().map(|a| (a.area.panel(), a.rect)).collect();
        let ctx = ui.ctx().clone();
        // While something is dragged it stays the panel where that began.
        if !ctx.input(|i| i.pointer.any_down()) {
            let under = ctx.pointer_latest_pos().and_then(|p| self.area_under(&ctx, &places, p, None));
            self.hot = under.map(|a| a.area.panel()).or(self.hot);
        }
        let typed_in = text_input::place(&ctx).map(|r| r.center());
        let is_first = |a: &&AreaAt| typed_in.is_some_and(|p| a.rect.contains(p));
        let ground = || places.areas.iter().filter(|a| a.tree == 0);
        for at in ground().filter(is_first).chain(ground().filter(|a| !is_first(a))) {
            self.area(ui, desk, at, draw);
        }
        self.dividers(ui, &places, 0);
        for (n, rect) in places.windows.iter().enumerate() {
            let Some(window) = self.layouts.current().now.floating.get(n).map(|f| f.id) else { continue };
            let area = Area::new(window_id(window)).order(Order::Middle).fixed_pos(rect.min).constrain(false);
            area.show(&ctx, |ui| {
                ui.set_clip_rect(rect.expand(tokens::SPACE_1));
                ui.allocate_rect(*rect, Sense::hover());
                panel::window(ui, *rect);
                for at in places.areas.iter().filter(|a| a.tree == n + 1) {
                    self.area(ui, desk, at, draw);
                }
                self.dividers(ui, &places, n + 1);
                self.window_edges(ui, *rect, window);
            });
        }
        drag::go_on(self, &ctx, &places, room);
        desk.app.layout = self.facts();
        if let Some(told) = self.layouts.current().take_told() {
            desk.app.notices.push(in_words(told));
        }
    }

    fn places(&mut self, room: Rect) -> Places {
        let now = &mut self.layouts.current().now;
        let mut places = Places::of(now, room);
        let Some(panel) = self.maximized else { return places };
        let Some(at) = places.area(panel).cloned() else {
            self.maximized = None;
            return places;
        };
        places.dividers.clear();
        places.windows.clear();
        places.areas = vec![AreaAt { tree: 0, rect: room, area: at.area }];
        places
    }

    /// The area seen at this point, but none of the tree that is left out.
    fn area_under<'a>(
        &mut self,
        ctx: &Context,
        places: &'a Places,
        at: Pos2,
        but: Option<usize>,
    ) -> Option<&'a AreaAt> {
        let layer = ctx.layer_id_at(at)?;
        let windows = &self.layouts.current().now.floating;
        let tree = windows.iter().position(|w| LayerId::new(Order::Middle, window_id(w.id)) == layer);
        // A board in a window has a layer of its own.
        let on_a_board = || {
            let over = places.areas.iter().rev().find(|a| a.tree > 0 && a.rect.contains(at));
            over.filter(|_| layer.order == Order::Middle).map(|a| a.tree - 1)
        };
        let tree = tree.or_else(on_a_board);
        let on_the_ground = layer.order == Order::Background;
        let tree = tree.map(|n| n + 1).or(on_the_ground.then_some(0));
        // A window that is being carried is not what it is carried over.
        let tree = match but {
            Some(_) => places.areas.iter().rev().filter(|a| Some(a.tree) != but).find(|a| a.rect.contains(at))?.tree,
            None => tree?,
        };
        places.areas.iter().find(|a| a.tree == tree && a.rect.contains(at))
    }

    fn area(&mut self, ui: &mut Ui, desk: &mut Desk, at: &AreaAt, draw: &mut Draw<'_>) {
        let (which, rect) = (at.area.panel(), at.rect);
        let id = Id::unique(("area", which.code()));
        let parts = panel::area(ui, rect, self.hot == Some(which), at.area.tabbed);
        // The head lies under what is in it, so that buttons come first.
        let head = ui.interact(parts.head, id.with("head"), Sense::click_and_drag());
        if head.drag_started_by(PointerButton::Primary) {
            self.take_hold(at, false, &head);
        }
        if head.double_clicked() {
            self.maximize(Some(which));
        }
        if let Some(at) = keys::menu_wanted(&head) {
            menu::open(ui.ctx(), id.with("menu"), at, tokens::MENU_MIN_WIDTH);
        }
        if let Some(row) = parts.tabs {
            self.tab_row(ui, at, row, id);
        }
        let (sign, rest) = panel::sign(ui, which, parts.head);
        if sign.clicked() {
            menu::open_by(ui.ctx(), id.with("sign"), sign.rect);
        }
        menus::area(self, ui.ctx(), id, at);
        draw(ui, desk, which, Inside { head: rest, body: parts.body });
        if self.maximized.is_none() {
            self.corners(ui, at, id);
        }
    }

    fn tab_row(&mut self, ui: &Ui, at: &AreaAt, row: Rect, id: Id) {
        match panel::tab_row(ui, row, &at.area.tabs, at.area.panel()) {
            Some(TabAsk::Show(panel)) => _ = self.layouts.current().now.show(panel),
            Some(TabAsk::Close(panel)) => {
                _ = self.layouts.current().change(LayoutStep::CloseTab, |a| a.close_tab(panel))
            }
            Some(TabAsk::Add(at)) => menu::open(ui.ctx(), id.with("add"), at, tokens::MENU_MIN_WIDTH),
            Some(TabAsk::Drag(panel)) => self.drag = Some(Drag::Panel { panel, only_tab: true }),
            None => {}
        }
    }

    /// The head: a window with only this in it moves, else the area is carried to a new place.
    fn take_hold(&mut self, at: &AreaAt, only_tab: bool, head: &Response) {
        let (panel, now) = (at.area.panel(), &self.layouts.current().now);
        if self.maximized.is_some() {
            return;
        }
        let window = at.tree.checked_sub(1).and_then(|n| now.floating.get(n)).filter(|w| w.root.areas().len() == 1);
        self.drag = Some(match (window, keys::pressed_at(&head.ctx)) {
            (Some(window), Some(pointer)) => {
                let grab = pointer - at.rect.min + vec2(tokens::AREA_GAP, tokens::AREA_GAP);
                Drag::Window { panel, id: window.id, grab, before: now.clone() }
            }
            _ => Drag::Panel { panel, only_tab },
        });
    }

    fn corners(&mut self, ui: &Ui, at: &AreaAt, id: Id) {
        for (corner, left, top) in places::corners(at.rect) {
            let size = tokens::AREA_CORNER;
            let to = |on: bool| if on { size } else { -size };
            let zone = Rect::from_two_pos(corner, corner + vec2(to(left), to(top)));
            let response = ui.interact(zone, id.with(("corner", left, top)), Sense::drag());
            let response = response.on_hover_and_drag_cursor(CursorIcon::Crosshair);
            if response.hovered() || response.dragged() {
                landing::corner(ui.painter(), corner, left, top);
            }
            if response.drag_started_by(PointerButton::Primary)
                && let Some(start) = keys::pressed_at(ui.ctx())
            {
                let panel = at.area.panel();
                self.drag = Some(Drag::corner(self.layouts.current(), ui.ctx(), at, panel, start, (left, top)));
            }
        }
    }

    fn dividers(&mut self, ui: &Ui, places: &Places, tree: usize) {
        for divider in places.dividers.iter().filter(|d| d.tree == tree) {
            let id = Id::unique(("divider", divider.tree, divider.split));
            let held = matches!(&self.drag, Some(Drag::Edge { line, .. }) if line.iter().any(|d| same(d, divider)));
            let response = panel::divider(ui, id, divider.rect, held);
            if let (true, Some(pointer)) =
                (response.drag_started_by(PointerButton::Primary), keys::pressed_at(ui.ctx()))
            {
                let from = if divider.across { pointer.x } else { pointer.y };
                let before = self.layouts.current().now.clone();
                self.drag = Some(Drag::Edge { line: places.in_line(divider), off: from - divider.at(), before });
            }
            if response.double_clicked() {
                self.on_split(LayoutStep::EqualSizes, divider, |s| s.part = 0.5);
            }
            if let Some(at) = keys::menu_wanted(&response) {
                menu::open(ui.ctx(), id.with("menu"), at, tokens::MENU_MIN_WIDTH);
            }
            menus::divider(self, ui.ctx(), id, divider);
        }
    }

    fn on_split(&mut self, step: LayoutStep, divider: &DividerAt, how: impl FnOnce(&mut tree::Split)) {
        self.layouts
            .current()
            .change(step, |a| a.tree(divider.tree).and_then(|t| t.nth_split(divider.split)).map(how).is_some());
    }

    /// The edges and corners of a window that floats.
    fn window_edges(&mut self, ui: &Ui, rect: Rect, id: u32) {
        let near = tokens::SPACE_1;
        let zone = |x: i8, y: i8| {
            let along = |n: i8, from: f32, to: f32| match n {
                -1 => (from - near, from + near),
                1 => (to - near, to + near),
                _ => (from + near, to - near),
            };
            let ((left, right), (top, bottom)) =
                (along(x, rect.left(), rect.right()), along(y, rect.top(), rect.bottom()));
            Rect::from_min_max(pos2(left, top), pos2(right, bottom))
        };
        for (x, y) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] {
            let cursor = match (x, y) {
                (_, 0) => CursorIcon::ResizeHorizontal,
                (0, _) => CursorIcon::ResizeVertical,
                (x, y) if x == y => CursorIcon::ResizeNwSe,
                _ => CursorIcon::ResizeNeSw,
            };
            let response = ui.interact(zone(x, y), window_id(id).with(("edge", x, y)), Sense::drag());
            if response.on_hover_and_drag_cursor(cursor).drag_started_by(PointerButton::Primary)
                && let Some(start) = keys::pressed_at(ui.ctx())
            {
                let before = self.layouts.current().now.clone();
                self.drag = Some(Drag::Size { id, side: [x, y], from: rect, start, before });
            }
        }
    }

    /// One panel over all the others, or back.
    fn maximize(&mut self, panel: Option<Panel>) {
        self.maximized = if self.maximized.is_some() { None } else { panel };
    }

    /// He is in another mode: it has layouts of its own.
    pub fn enter(&mut self, mode: Mode) {
        if self.layouts.enter(mode) {
            self.maximized = None;
        }
    }

    pub fn open_layout(&mut self, n: usize) {
        self.maximized = None;
        self.layouts.open(n);
    }

    pub fn request(&mut self, desk: &mut Desk, request: LayoutRequest) {
        if request != LayoutRequest::Maximize && request != LayoutRequest::Save {
            self.maximized = None;
        }
        match request {
            LayoutRequest::Undo => self.layouts.undo(),
            LayoutRequest::Redo => self.layouts.current().redo(),
            LayoutRequest::Save => {
                self.layouts.save();
                desk.app.notices.push(Notice::done("message.layout_saved", self.name_of_current()));
            }
            LayoutRequest::Revert => self.layouts.revert(),
            LayoutRequest::SaveAsNew => {
                self.layouts.save_as_new();
                self.names_new = true;
            }
            LayoutRequest::Delete => {
                let name = self.name_of_current();
                self.layouts.delete();
                desk.app.notices.push(Notice::done("message.layout_deleted", name).with_undo("layout.undo"));
            }
            LayoutRequest::Maximize => self.maximize(self.hot),
            LayoutRequest::Show(panel) => {
                self.layouts.current().change(LayoutStep::AddTab, |now| now.bring(panel));
            }
        }
    }

    fn name_of_current(&mut self) -> String {
        app_labels::name(&self.layouts.current().name, None)
    }

    fn facts(&mut self) -> LayoutFacts {
        let (others, can_undo) = (self.layouts.can_delete(), self.layouts.can_undo());
        let current = self.layouts.current();
        LayoutFacts {
            can_undo,
            can_redo: current.can_redo(),
            changed: current.is_changed(),
            others,
            areas: current.now.count(),
            away: Panel::ALL.map(|p| !self.shown.iter().any(|(shown, _)| *shown == p)),
        }
    }
}

fn in_words(told: Told) -> Notice {
    let name = |step: LayoutStep| app_labels::text(step.label());
    match told {
        Told::Did(step) => Notice::done(step.label(), "").with_undo("layout.undo"),
        Told::TakenBack(step) => Notice::done("message.undid", app_labels::inside(name(step))),
        Told::DoneAgain(step) => Notice::done("message.redid", app_labels::inside(name(step))),
    }
}

fn window_id(id: u32) -> Id {
    Id::unique(("window", id))
}

fn same(a: &DividerAt, b: &DividerAt) -> bool {
    (a.tree, a.split) == (b.tree, b.split)
}
