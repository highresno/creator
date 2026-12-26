//! The Nodes panel: a graph on a canvas, the list of its inputs beside it, and which graph it is in the head. Render is
//! the same with graphs that make files, and the list of films beside the canvas.
//!
//! All that one panel remembers is in [`Nodes`], so each of them has one of these.

mod canvas;
mod details;
mod draw;
mod films;
mod menus;
mod output;
mod palette;
pub(crate) mod picker;
mod seen;
mod side;
mod words;

use crate::{corner, label_menu};
use app_commands::nodes::NodesRequest;
use app_project::{GraphId, Thing};
use app_ui_kit::buttons::{Button, count, tip, word_button};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::width;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Context, Desk, Id, Rect, Ui, panel, pos2, rename, vec2};
use canvas::Canvas;
use palette::Palette;

#[derive(Default)]
pub struct Nodes {
    canvas: Canvas,
    palette: Option<Palette>,
}

/// Both panels may be on screen: what floats belongs to one of them.
fn floating_id(desk: &Desk, name: &'static str) -> Id {
    Id::unique((name, desk.app.session.nodes.panel().code()))
}

fn colors(desk: &Desk) -> Id {
    floating_id(desk, "label_of_nodes")
}

fn kept_graphs(desk: &Desk) -> Id {
    floating_id(desk, "graphs_in_library")
}

impl Nodes {
    pub fn head(&self, ui: &mut Ui, desk: &mut Desk, head: Rect) {
        from_library(ui, desk, head);
        let shown = desk.app.shown_graph();
        if let Some(shown) = shown.as_ref().filter(|s| s.is_inside()) {
            return crumbs(ui, desk, head, (shown.root, &shown.path), shown.graph);
        }
        let wide = tokens::NODES_PICKER.min(head.width() - 2.0 * tokens::SPACE_4 - 2.0 * tokens::ICON);
        // In the middle of the panel, not of what its sign leaves.
        let middle = head.center() - vec2(tokens::CONTROL_SMALL / 2.0 + tokens::SPACE_1, 0.0);
        let room = Rect::from_center_size(middle, vec2(wide, tokens::CONTROL));
        picker::show(ui, desk, room, shown.map(|s| s.graph), None);
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect) {
        desk.app.keep_shown_graph();
        desk.app.session.nodes.over_line = None;
        let has_side = !desk.app.session.nodes.side_closed && desk.app.shown_graph().is_some();
        let beside = if has_side { tokens::NODES_SIDE.min(body.width() / 2.0) } else { 0.0 };
        let (canvas, side) = body.split_left_right_at_x(body.right() - beside);
        let dropped = panel::inside(ui, canvas, "canvas", |ui| self.canvas.show(ui, desk, canvas));
        if let Some(dropped) = dropped {
            let at = self.canvas.on_screen(dropped.at);
            self.palette = Some(Palette::for_wire(ui.ctx(), desk, at, &dropped));
        }
        if has_side && desk.app.session.nodes.in_render() {
            panel::inside(ui, side, "films", |ui| films::show(ui, desk, side));
        } else if has_side
            && let Some((key, at)) = panel::inside(ui, side, "side", |ui| side::show(ui, desk, side))
            && canvas.contains(at)
        {
            let [x, y] = self.canvas.on_board(at);
            // The pointer holds it where it would hold a new node.
            let done = desk.app.show_input_at(&key, [x - 24.0, y - 14.0]);
            desk.check(done);
        }
        not_all(ui, desk, body);
        self.floating(ui.ctx(), desk);
    }

    /// The panel is not on screen: what hung on the pointer goes back.
    pub fn away(&mut self, desk: &mut Desk) {
        self.canvas.leave(desk);
    }

    /// He looks for something to add.
    pub fn is_searching(&self) -> bool {
        self.palette.is_some()
    }

    /// What only the panel can do.
    pub fn asked(&mut self, ctx: &Context, desk: &Desk, what: NodesRequest) {
        let at = crate::layer_menus::by_the_pointer(ctx);
        match what {
            NodesRequest::Palette => self.palette = Some(Palette::all(ctx, desk, at)),
            NodesRequest::Swap => self.palette = Some(Palette::swap(ctx, desk, at)),
            NodesRequest::TakeFromLibrary => menu::open(ctx, kept_graphs(desk), at, tokens::NODES_PICKER),
            NodesRequest::PickColor => label_menu::open(ctx, colors(desk)),
            NodesRequest::FramePicked => self.canvas.bring_into_view(false),
            NodesRequest::FrameAll => self.canvas.bring_into_view(true),
        }
    }

    fn floating(&mut self, ctx: &Context, desk: &mut Desk) {
        if self.palette.as_mut().is_some_and(|p| !p.show(ctx, desk)) {
            self.palette = None;
        }
        let first = desk.app.picked_nodes().first().map(|n| n.id);
        let now = first.and_then(|n| desk.app.open_graph()?.look(n).color);
        let id = colors(desk);
        label_menu::show(ctx, desk, id, now.as_deref(), |app, color| app.color_nodes(color));
        menu::searched(ctx, kept_graphs(desk), |m, typed| {
            let library = desk.app.library.clone();
            for (number, kept) in library.iter() {
                let words = kept.name();
                if app_labels::find::fits(&words, typed).is_some()
                    && m.row(&Row { words: &words, icon: Some("delete"), ..Row::default() }) == Pointed::Chosen
                {
                    desk.app.library.remove(number);
                }
            }
        });
    }
}

/// Says in the corner that some nodes are alone, and that the viewer shows a node, until he ends it there.
fn not_all(ui: &Ui, desk: &mut Desk, body: Rect) {
    let (solo, looks) = (desk.app.session.nodes.solo.len(), desk.app.looked_at().is_some());
    let button = |words: &str, end: &str, up| {
        let (_, response) = corner::show(ui, body, words, None, 0, up);
        tip(response, app_labels::text(end), None).clicked()
    };
    if solo > 0 && button(&corner::solo_words(solo), "nodes.solo_end", 0) {
        desk.app.session.nodes.solo.clear();
    }
    if looks && button(app_labels::text("nodes.looking"), "nodes.stop_looking", usize::from(solo > 0)) {
        desk.app.session.nodes.looked_at = None;
    }
}

/// At the end of the head: that the library has something newer, and that what he looks at is as the library has it. A
/// press takes the new versions in, and makes this one his own.
fn from_library(ui: &Ui, desk: &mut Desk, head: Rect) {
    let mut right = head.right() - tokens::SPACE_2;
    let mut button = |words: &str, about: &str, strong| {
        let size = vec2(width(ui.painter(), words, Type::LabelStrong) + 2.0 * tokens::SPACE_2, tokens::CONTROL_SMALL);
        let place = Rect::from_min_size(pos2(right - size.x, head.center().y - size.y / 2.0), size);
        right = place.left() - tokens::SPACE_1;
        tip(word_button(ui, ui.scope_id().with(("library", strong)), place, words, strong), about, None).clicked()
    };
    let old = desk.app.outdated().len();
    if old > 0
        && button(
            &format!("{} {old}", app_labels::text("nodes.newer")),
            app_labels::text("command.nodes.update_all_linked"),
            true,
        )
    {
        desk.run("nodes.update_all_linked");
    }
    if let Some(shown) = desk.app.shown_graph().filter(|s| desk.app.is_locked_graph(s.graph))
        && button(app_labels::text("nodes.as_linked"), app_labels::text("command.nodes.make_own"), false)
    {
        let done = desk.app.make_own(shown.graph);
        desk.check(done);
    }
}

/// Inside a group: the way in, and its own name.
fn crumbs(ui: &mut Ui, desk: &mut Desk, head: Rect, (root, path): (GraphId, &[app_project::ItemId]), graph: GraphId) {
    let project = std::sync::Arc::clone(desk.app.store.project());
    let name = |graph: GraphId| app_labels::thing(&project, Thing::Graph(graph));
    let outer: Vec<String> = std::iter::once(root)
        .chain(path.iter().filter_map(|n| project.graph_of(project.item(*n)?)))
        .take(path.len())
        .map(|g| format!("{} \u{203a}", name(g)))
        .collect();
    let id = ui.scope_id().with("crumbs");
    let wide = |words: &str| width(ui.painter(), words, Type::Label) + 2.0 * tokens::SPACE_2;
    let own = wide(&name(graph)).max(tokens::FIELD_WIDTH);
    let users = project.users(graph).len();
    let whole = outer.iter().map(|w| wide(w) + tokens::SPACE_1).sum::<f32>() + own + 2.0 * tokens::CONTROL;
    let mut at = pos2((head.center().x - whole / 2.0).max(head.left() + 2.0 * tokens::CONTROL), head.center().y);
    let mut next = |wide: f32| {
        let half = tokens::CONTROL_SMALL / 2.0;
        let rect = Rect::from_min_max(at - vec2(0.0, half), at + vec2(wide, half));
        at.x = rect.right() + tokens::SPACE_1;
        rect
    };
    for (left, words) in outer.iter().enumerate() {
        let rect = next(wide(words));
        if word_button(ui, id.with(left), rect, words, false).clicked() {
            desk.app.leave_group(left);
        }
    }
    let place = next(own);
    app_ui_kit::paint::frame(ui.painter(), place, tokens::RADIUS, tokens::BORDER_CONTROL);
    let mut words = place.shrink2(vec2(tokens::SPACE_2, 0.0));
    if users > 1 {
        let badge = count(ui, id.with("users"), words.right_center(), users);
        words.max.x = badge.rect.left() - tokens::SPACE_1;
        if tip(badge, app_labels::text("nodes.own_copy"), None).clicked()
            && let Some(node) = path.last()
        {
            let done = desk.app.copy_group_of(*node);
            desk.check(done);
        }
    }
    rename::name(ui, desk, Thing::Graph(graph), words, Type::Label, tokens::TEXT);
    let cross = next(tokens::CONTROL_SMALL);
    let button = Button::new("close").icon_size(tokens::ICON_CLOSE).show(ui, id.with("delete"), cross);
    if tip(button, app_labels::text("nodes.unpack"), None).clicked() {
        let done = desk.app.delete_graph(graph);
        desk.check(done);
    }
}
