//! How a graph looks: its nodes, the wires between them, frames and repeats. EVERY node in every panel is drawn here, from
//! the rows its shape has (`app_commands::nodes::shape`), so nothing about a kind of node is written in here.

use super::canvas::{On, Press};
use app_commands::nodes::board::{Board, Wire};
use app_commands::nodes::shape::{self, Placed, Plug, Row, Shape as NodeShape, Side};
use app_commands::nodes::{Line, ShownGraph, is_new, wire};
use app_project::graph::{Flow, NodeLook, Port, Socket, kind};
use app_project::schema::ParamSpec;
use app_project::{Address, Family, GraphId, Item, ItemId, Name, Thing};
use app_ui_kit::buttons::{Button, count, tip, word_button};
use app_ui_kit::icons::{icon, of_part};
use app_ui_kit::paint::{frame, hairline, text_in, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, CursorIcon, Desk, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};
use app_ui_kit::{keys, lines, pointer, rename, rows};

/// What is on the canvas now, and what the hand does with it.
pub(super) struct Scene<'a> {
    pub board: &'a Board<'a>,
    pub shown: &'a ShownGraph,
    /// The node the viewer shows.
    pub looked_at: Option<ItemId>,
    pub zoom: f32,
    /// The socket a wire would go on if he let go now.
    pub target: Option<(Side, Socket)>,
    /// The wires something would go on, by where they go.
    pub hot: Vec<Socket>,
    /// The wire he has pulled out, by where it goes.
    pub pulled: Option<Socket>,
}

pub(super) fn point([x, y]: [f64; 2]) -> Pos2 {
    pos2(x as f32, y as f32)
}

pub(super) fn numbers(at: Pos2) -> [f64; 2] {
    [f64::from(at.x), f64::from(at.y)]
}

fn line_of(line: &[[f64; 2]]) -> Vec<Pos2> {
    line.iter().map(|p| point(*p)).collect()
}

impl Scene<'_> {
    /// So far away that no word can be read.
    fn is_far(&self) -> bool {
        self.zoom < tokens::NODES_FAR
    }

    pub fn rect(&self, node: ItemId) -> Rect {
        Rect::from_min_size(point(self.board.graph.place(node)), {
            let [w, h] = self.board.size(node);
            vec2(w as f32, h as f32)
        })
    }

    fn is_picked(&self, desk: &Desk, node: ItemId) -> bool {
        desk.app.session.parts.contains(&node)
    }

    /// Everything, from the back to the front. Gives what he pressed on.
    pub fn draw(&self, ui: &mut Ui, desk: &mut Desk) -> Option<Press> {
        let mut press = None;
        let nodes = self.board.graph.nodes();
        for item in nodes.iter().filter(|n| self.board.is_frame(n.id)) {
            press = self.frame(ui, desk, item).or(press);
        }
        self.repeats(ui);
        for wire in self.board.wires() {
            self.wire(ui, &wire);
        }
        for item in nodes.iter().filter(|n| !self.board.is_frame(n.id)) {
            // Its sockets stand out on both sides.
            if ui.is_rect_visible(self.rect(item.id).expand(tokens::SOCKET)) {
                press = self.node(ui, desk, item).or(press);
            }
        }
        press
    }

    // ---------- wires and what lies behind ----------

    fn wire(&self, ui: &Ui, wire: &Wire) {
        let points = line_of(&wire.line);
        if !ui.is_rect_visible(Rect::from_points(&points).expand(tokens::WIRE_HOT)) {
            return;
        }
        let is_hot = self.hot.contains(&wire.to);
        let left = if self.pulled.as_ref() == Some(&wire.to) { tokens::PULLED_OUT } else { 1.0 };
        let is_value = wire.flow.is_value();
        let plain = if wire.flow == Flow::File { tokens::WIRE_FILE } else { tokens::TEXT_MUTED };
        let (wide, color) = match (is_hot, is_value) {
            (true, _) => (tokens::WIRE_HOT, tokens::accent()),
            (_, true) => (tokens::WIRE_VALUE, tokens::TEXT_MUTED),
            _ => (tokens::WIRE, plain),
        };
        // Never thinner than a pixel.
        let wide = wide.max(self.zoom.recip());
        let stroke = Stroke::new(wide, tokens::faded(color, left));
        if is_value && !self.is_far() {
            let [dash, gap] = tokens::WIRE_DASH;
            ui.painter().extend(Shape::dashed_line(&points, stroke, dash, gap));
        } else {
            ui.painter().add(Shape::line(points, stroke));
        }
    }

    /// A box around everything that is done again, larger for each repeat inside it.
    fn repeats(&self, ui: &Ui) {
        let graph = self.board.graph;
        let bodies: Vec<_> = graph.repeats.iter().map(|(a, b)| (*a, *b, graph.repeated(*a))).collect();
        for (start, end, body) in &bodies {
            let inside = bodies.iter().filter(|(_, e, _)| body.contains(e)).count();
            let all = body.iter().copied().chain([*start, *end]);
            let Some([low, high]) = self.board.around(all) else { continue };
            let rect = Rect::from_min_max(point(low), point(high)).expand(tokens::REPEAT_ROOM * (inside as f32 + 1.0));
            ui.painter().rect_filled(rect, tokens::RADIUS_SMALL, tokens::faded(tokens::accent(), tokens::LANDING));
            frame(ui.painter(), rect, tokens::RADIUS_SMALL, tokens::faded(tokens::accent(), tokens::TINT_EDGE));
        }
    }

    fn frame(&self, ui: &mut Ui, desk: &mut Desk, item: &Item) -> Option<Press> {
        let (rect, id) = (self.rect(item.id), ui.scope_id().with(("frame", item.id)));
        let (is_picked, tint) = (self.is_picked(desk, item.id), tint(&self.board.graph.look(item.id)));
        let title = rect.with_max_y(rect.top() + shape::HEAD as f32);
        let grip = Rect::from_min_max(rect.max - vec2(tokens::SPACE_3, tokens::SPACE_3), rect.max);
        let move_it = ui.interact(title, id, Sense::click_and_drag());
        let size_it = ui.interact(grip, id.with("size"), Sense::click_and_drag());
        let size_it = size_it.on_hover_and_drag_cursor(CursorIcon::ResizeNwSe);
        let painter = ui.painter();
        let ground = tokens::faded(tint.unwrap_or(tokens::surface()), tokens::FRAME_FILL);
        painter.rect_filled(rect, tokens::RADIUS_SMALL, ground);
        let edge = if is_picked { tokens::faded(tokens::accent(), tokens::TINT_EDGE) } else { tokens::border() };
        frame(painter, rect, tokens::RADIUS_SMALL, edge);
        let color = match (is_picked, tint) {
            (true, _) => tokens::accent(),
            (_, Some(_)) => tokens::TEXT,
            _ => tokens::TEXT_MUTED,
        };
        let words = title.shrink2(vec2(tokens::SPACE_2, 0.0));
        rename::name(ui, desk, Thing::Item(item.id), words, Type::Menu, color);
        if let Some(at) = keys::menu_wanted(&move_it) {
            return Some(Press { on: On::Menu(item.id), at: numbers(at) });
        }
        pressed(&size_it, On::Corner(item.id)).or_else(|| pressed(&move_it, On::Node(item.id)))
    }

    // ---------- a node ----------

    fn node(&self, ui: &mut Ui, desk: &mut Desk, item: &Item) -> Option<Press> {
        let shape = self.board.shapes.get(&item.id)?;
        let (rect, id) = (self.rect(item.id), ui.scope_id().with(("node", item.id)));
        // Under everything on it, and over all nodes behind it.
        let whole = ui.interact(rect, id, Sense::click_and_drag());
        let mut press = pressed(&whole, On::Node(item.id));
        if item.kind.as_str() == kind::REROUTE {
            self.reroute(ui, desk, item, rect);
        } else if self.is_far() {
            let was = ui.opacity();
            if self.is_off(desk, item) {
                ui.multiply_opacity(tokens::DISABLED);
            }
            // An edge is too thin to be seen, so what it says is said by all of the node.
            let look = self.board.graph.look(item.id);
            let plain = tokens::mix(tokens::BORDER_CONTROL, 0.5, tokens::surface());
            let is_on = self.is_picked(desk, item.id) || self.looked_at == Some(item.id);
            let color = if is_on { tokens::accent() } else { tint(&look).unwrap_or(plain) };
            ui.painter().rect_filled(rect, tokens::RADIUS_SMALL, color);
            for placed in shape.rows.iter().filter(|p| matches!(p.row, Row::Picture)) {
                super::seen::picture(ui, desk, self.shown, item.id, row_of(rect, placed));
            }
            ui.set_opacity(was);
        } else {
            self.ground(ui, desk, item, rect);
            let names = shape.rows.iter().filter_map(|placed| match &placed.row {
                Row::Value { spec, .. } => Some(width(ui.painter(), &rows::name_of(spec), Type::Label)),
                _ => None,
            });
            let names = names.fold(0.0, f32::max);
            for (n, placed) in shape.rows.iter().enumerate() {
                let row = row_of(rect, placed);
                if ui.is_rect_visible(row) {
                    self.row(ui, desk, item, (placed, names), row);
                    if n + 1 < shape.rows.len() && matches!(placed.row, Row::Value { .. }) {
                        app_ui_kit::paint::bottom_line(ui.painter(), row, tokens::border());
                    }
                }
            }
            if shape::has_width(item.kind.as_str()) {
                let half = tokens::NODE_GRIP / 2.0;
                let edge = rect.with_min_x(rect.right() - half).with_max_x(rect.right() + half);
                let edge = ui.interact(edge, id.with("edge"), Sense::click_and_drag());
                let edge = edge.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
                press = pressed(&edge, On::Edge(item.id)).or(press);
            }
        }
        if self.board.graph.look(item.id).time && !self.is_far() {
            super::seen::time(ui, desk, self.shown, item.id, rect.left_top());
        }
        if !self.is_far() {
            press = self.sockets(ui, item, shape, rect).or(press);
        }
        if whole.double_clicked() && self.board.graph.is_kind(item.id, kind::GROUP) {
            let named = shape::named(self.board.wiring.project, item);
            if desk.app.session.pointed.name != Some(named) && !rename::is_writing_word(ui.ctx()) {
                return Some(Press { on: On::Inside(item.id), at: numbers(whole.interact_pointer_pos()?) });
            }
        }
        if let Some(at) = keys::menu_wanted(&whole) {
            return Some(Press { on: On::Menu(item.id), at: numbers(at) });
        }
        press
    }

    fn ground(&self, ui: &Ui, desk: &Desk, item: &Item, rect: Rect) {
        let look = self.board.graph.look(item.id);
        let painter = ui.painter();
        painter.rect_filled(rect, tokens::RADIUS_SMALL, tokens::surface());
        let head = rect.with_max_y(rect.top() + shape::HEAD as f32);
        if let Some(tint) = tint(&look) {
            painter.rect_filled(head.shrink(tokens::HAIRLINE), tokens::RADIUS_SMALL, tint);
        }
        if !look.folded {
            app_ui_kit::paint::bottom_line(painter, head, tokens::border());
        }
        let is_on = self.is_picked(desk, item.id) || self.looked_at == Some(item.id);
        frame(painter, rect, tokens::RADIUS_SMALL, if is_on { tokens::accent() } else { tokens::BORDER_CONTROL });
    }

    fn reroute(&self, ui: &Ui, desk: &Desk, item: &Item, rect: Rect) {
        let edge = if self.is_picked(desk, item.id) { tokens::accent() } else { tokens::TEXT_MUTED };
        let (at, radius) = (rect.center(), rect.width() / 2.0);
        ui.painter().circle(at, radius - tokens::HAIRLINE / 2.0, tokens::surface_raised(), hairline(edge));
    }

    /// It gives on what it gets: turned off, or another one is looked at alone.
    fn is_off(&self, desk: &Desk, item: &Item) -> bool {
        let solo = &desk.app.session.nodes.solo;
        let is_beside = !solo.is_empty() && !solo.contains(&item.id);
        let works = !matches!(item.kind.as_str(), kind::IN | kind::OUT);
        !item.enabled || (is_beside && works && self.board.graph.nodes().iter().any(|n| solo.contains(&n.id)))
    }

    fn row(&self, ui: &mut Ui, desk: &mut Desk, item: &Item, (placed, names): (&Placed, f32), row: Rect) {
        match &placed.row {
            Row::Head => self.head(ui, desk, item, row),
            Row::File => super::output::file(ui, desk, item.id, row),
            Row::Export => super::output::export(ui, desk, item.id, row),
            Row::Picture => super::seen::picture(ui, desk, self.shown, item.id, row),
            Row::Port(side, port) => self.port(ui, desk, item, (*side, port), row),
            Row::New(_) => {}
            Row::Section { section, open, switch } => {
                if lines::section(ui, desk, item.id, (section, *open, switch.as_ref()), row) {
                    let done = desk.app.turn_section(item.id, &section.key);
                    desk.check(done);
                }
            }
            Row::Value { spec, dim } => {
                let at = Address::new(Thing::Item(item.id), &spec.key);
                let was = ui.opacity();
                if *dim || self.is_off(desk, item) || rows::is_switched_off(desk, &at) {
                    ui.multiply_opacity(tokens::DISABLED);
                }
                self.value(ui, desk, item, (spec, names), row);
                ui.set_opacity(was);
            }
            Row::Line { spec, place, of, dim } => {
                let was = ui.opacity();
                if *dim || self.is_off(desk, item) {
                    ui.multiply_opacity(tokens::DISABLED);
                }
                let counts = matches!(item.kind.as_str(), kind::NAME | kind::FILE);
                super::words::line(ui, desk, (item.id, spec), (*place, *of, counts), row);
                ui.set_opacity(was);
            }
            Row::FilmName => super::words::film_name(ui, desk, self.shown, item.id, row),
            Row::AddLine => {
                let id = ui.scope_id().with(("add_line", item.id));
                let button = Rect::from_center_size(
                    row.center(),
                    vec2(row.width() - 2.0 * tokens::SPACE_2, tokens::CONTROL_SMALL),
                );
                if word_button(ui, id, button, app_labels::text(adds(item.kind.as_str())), false).clicked() {
                    let done = desk.app.add_menu_lines(&[item.id]);
                    desk.check(done);
                }
            }
        }
    }

    fn head(&self, ui: &mut Ui, desk: &mut Desk, item: &Item, row: Rect) {
        let (id, kind) = (ui.scope_id().with(("head", item.id)), item.kind.as_str());
        let look = self.board.graph.look(item.id);
        let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
        let shade = if self.is_off(desk, item) { tokens::DISABLED } else { 1.0 };
        let color = if self.is_picked(desk, item.id) { tokens::accent() } else { tokens::TEXT };
        let sign = if tint(&look).is_some() { tokens::TEXT } else { tokens::TEXT_MUTED };
        let at = inside.left_center() + vec2(tokens::ICON / 2.0, 0.0);
        icon(ui.painter(), &of_part(Family::Node, kind), at, tokens::ICON, tokens::faded(sign, shade));
        let mut words = inside.with_min_x(inside.left() + tokens::ICON + tokens::SPACE_2);
        let named = shape::named(self.board.wiring.project, item);
        if let Thing::Graph(inner) = named {
            words.max.x = self.link(ui, desk, inner, words, id);
            let users = self.board.wiring.project.users(inner).len();
            if users > 1 {
                let badge = count(ui, id.with("users"), words.right_center(), users);
                words.max.x = badge.rect.left() - tokens::SPACE_1;
                if tip(badge, app_labels::text("nodes.own_copy"), None).clicked() {
                    let done = desk.app.copy_group_of(item.id);
                    desk.check(done);
                }
            }
        }
        if self.looked_at == Some(item.id) {
            let eye = Rect::from_center_size(
                pos2(words.right() - tokens::ICON / 2.0, row.center().y),
                vec2(tokens::ICON, tokens::ICON),
            );
            words.max.x = eye.left() - tokens::SPACE_1;
            let button = Button::new("eye").icon_size(tokens::ICON_SMALL).color(tokens::accent());
            if tip(button.show(ui, id.with("eye"), eye), app_labels::text("nodes.stop_looking"), None).clicked() {
                desk.app.session.nodes.looked_at = None;
            }
        }
        let color = tokens::faded(color, shade);
        if shape::has_name(kind) {
            rename::name(ui, desk, named, words, Type::Menu, color);
        } else {
            let own = app_labels::thing(self.board.wiring.project, Thing::Item(item.id));
            text_in(ui.painter(), words, Align2::LEFT_CENTER, &own, Type::Menu, color);
        }
    }

    /// At the end of the head of a group that is linked: that it is, or the button that takes the newer version in. Gives
    /// where it begins.
    fn link(&self, ui: &Ui, desk: &mut Desk, graph: GraphId, words: Rect, id: app_ui_kit::Id) -> f32 {
        let asset = self.board.wiring.project.graph(graph).and_then(|g| g.asset.as_ref());
        if !asset.is_some_and(|a| a.linked) {
            return words.right();
        }
        let place = pos2(words.right() - tokens::ICON / 2.0, words.center().y);
        let place = Rect::from_center_size(place, vec2(tokens::ICON, tokens::ICON));
        let is_old = desk.app.has_newer(Thing::Graph(graph));
        let (sign, says, color) = if is_old {
            ("command.asset.update", "command.asset.update", tokens::accent())
        } else {
            ("link", "nodes.is_linked", tokens::TEXT_MUTED)
        };
        let button = Button::new(sign).icon_size(tokens::ICON_SMALL).color(color);
        if tip(button.show(ui, id.with("link"), place), app_labels::text(says), None).clicked() && is_old {
            let done = desk.app.update_linked("asset.update", &[Thing::Graph(graph)]);
            desk.check(done);
        }
        place.left() - tokens::SPACE_1
    }

    /// The graph and the line in it that a socket or a value of this node is named by, when he may change that name.
    fn line(&self, item: &Item, side: Side, key: &app_project::ParamKey) -> Option<(GraphId, Line)> {
        let (project, open) = (self.board.wiring.project, self.board.graph);
        let own = Some(open.id);
        let (graph, line) = match (item.kind.as_str(), side) {
            (kind::IN, _) => (own, Line::Input(key.clone())),
            (kind::OUT, _) => (own, Line::Output(key.clone())),
            (kind::GROUP, Side::In) => (project.graph_of(item), Line::Input(key.clone())),
            (kind::GROUP, Side::Out) => (project.graph_of(item), Line::Output(key.clone())),
            (kind::REPEAT_IN | kind::REPEAT_OUT | kind::MENU, _) => (own, Line::Of(item.id, key.clone())),
            _ => return None,
        };
        let graph = graph?;
        let home = project.graph(graph)?;
        let is_there = match &line {
            Line::Input(key) => home.input(key.as_str()).is_some(),
            Line::Output(key) => home.outputs.iter().flatten().any(|e| e.key == *key),
            Line::Of(node, key) => home.list(*node).iter().any(|e| e.key == *key),
            Line::Section(key) => home.section(key.as_str()).is_some(),
        };
        is_there.then_some((graph, line))
    }

    fn port(&self, ui: &mut Ui, desk: &mut Desk, item: &Item, (side, port): (Side, &Port), row: Rect) {
        let inside = row.shrink2(vec2(tokens::SPACE_3, 0.0));
        let words = app_labels::name(&port.name, None);
        let (place, color) = match side {
            Side::In => (inside, tokens::TEXT_MUTED),
            Side::Out => {
                let own = width(ui.painter(), &words, Type::Small).min(inside.width());
                (inside.with_min_x(inside.right() - own), tokens::TEXT)
            }
        };
        let line = self.line(item, side, &port.key);
        lines::name(ui, desk, line.as_ref(), &words, place, (Type::Small, color));
        if let Some((graph, line)) = line.filter(|_| ui.rect_contains_pointer(row)) {
            super::menus::point_at_line(ui, item.id, graph, line);
        }
    }

    fn value(&self, ui: &mut Ui, desk: &mut Desk, item: &Item, (spec, names): (&ParamSpec, f32), row: Rect) {
        let at = Address::new(Thing::Item(item.id), &spec.key);
        let wired = desk.app.wired(&at).is_some_and(|w| w.parts != [false; 2]);
        let color = if wired { tokens::accent() } else { tokens::TEXT_MUTED };
        let line = self.line(item, Side::In, &at.param);
        rows::one(ui, desk, (&at, spec, names), row, |ui, desk, place, words| {
            lines::name(ui, desk, line.as_ref(), words, place, (Type::Label, color));
        });
        let usual = shape::VALUE_ROW as f32;
        let high = f64::from(rows::height_of_one(ui, desk, (&at, spec), row.width(), usual));
        let sizes = &mut desk.app.session.nodes.sizes.rows;
        let was = sizes.get(&at).copied().unwrap_or(shape::VALUE_ROW);
        if (high - was).abs() > 0.01 {
            sizes.insert(at, high);
            ui.ctx().request_repaint();
        }
    }

    // ---------- sockets ----------

    fn sockets(&self, ui: &Ui, item: &Item, shape: &NodeShape, rect: Rect) -> Option<Press> {
        let mut press = None;
        let is_dot = item.kind.as_str() == kind::REROUTE;
        // Those of a reroute are only seen when he is there, or pulls a wire to it.
        let near = ui.rect_contains_pointer(rect.expand(tokens::SPACE_1));
        for plug in &shape.plugs {
            let at = rect.min + point(plug.at).to_vec2();
            let is_target = self.target.as_ref().is_some_and(|(side, s)| *side == plug.side && *s == plug.socket);
            let id = ui.scope_id().with(("socket", item.id, plug.side, &plug.socket));
            let place = Rect::from_center_size(at, vec2(tokens::SOCKET, tokens::SOCKET) + vec2(2.0, 2.0));
            let response = ui.interact(place, id, Sense::click_and_drag());
            if !is_dot || near || is_target {
                socket(ui, plug, at, (response.hovered(), is_target, is_dot));
            }
            press = pressed(&response, On::Socket(plug.side, plug.socket.clone())).or(press);
        }
        press
    }
}

fn row_of(node: Rect, placed: &Placed) -> Rect {
    let top = node.top() + placed.top as f32;
    node.with_min_y(top).with_max_y(top + placed.high as f32)
}

fn socket(ui: &Ui, plug: &Plug, at: Pos2, (hovered, is_target, is_dot): (bool, bool, bool)) {
    let painter = ui.painter();
    let is_new = is_new(&plug.socket);
    let is_on = hovered || is_target;
    let left = if is_new && !is_on { tokens::SOCKET_NEW } else { 1.0 };
    let (fill, edge) = if is_on && !is_new {
        (tokens::accent(), tokens::accent())
    } else {
        let plain = if plug.flow == Flow::File { tokens::WIRE_FILE } else { tokens::TEXT_MUTED };
        let edge = if is_on { tokens::accent() } else { plain };
        (tokens::surface_overlay(), edge)
    };
    let (fill, line) = (tokens::faded(fill, left), hairline(tokens::faded(edge, left)));
    let size = match (is_dot, plug.flow.is_value() && !is_new) {
        (true, _) => tokens::SOCKET_SMALL,
        (_, true) => tokens::SOCKET_VALUE,
        _ => tokens::SOCKET,
    };
    let radius = (size - tokens::HAIRLINE) / 2.0;
    if is_new {
        painter.circle_filled(at, radius, fill);
        let ring = app_ui_kit::paint::arc(at, radius, [0.0, 360.0]);
        painter.extend(Shape::dashed_line(&ring, line, 3.0, 2.0));
    } else if plug.flow.is_value() && !is_dot {
        let square = Rect::from_center_size(at, vec2(size, size));
        painter.rect_filled(square, tokens::RADIUS_SMALL, fill);
        frame(painter, square, tokens::RADIUS_SMALL, line.color);
    } else {
        painter.circle(at, radius, fill, line);
    }
    if is_target {
        painter.circle_stroke(at, size / 2.0 + tokens::SPACE_1, hairline(tokens::accent()));
    }
}

/// What one more line of a node is.
fn adds(node: &str) -> &'static str {
    match node {
        kind::COMP => "nodes.add_comp",
        kind::MEDIA => "nodes.add_file",
        kind::NAME => "nodes.add_rule",
        kind::FILE => "nodes.add_subfolder",
        _ => "nodes.add_line",
    }
}

fn tint(look: &NodeLook) -> Option<Color32> {
    let color = look.color.as_deref().and_then(tokens::label)?;
    Some(tokens::mix(color, tokens::NODE_TINT, tokens::surface()))
}

fn pressed(response: &Response, on: On) -> Option<Press> {
    pointer::pressed(response).map(|at| Press { on, at: numbers(at) })
}

/// The line of a wire he pulls, a knife, and the like.
pub(super) fn dashed(ui: &Ui, line: &[[f64; 2]], color: Color32) {
    let [dash, gap] = tokens::PULL_DASH;
    ui.painter().extend(Shape::dashed_line(&line_of(line), Stroke::new(tokens::WIRE, color), dash, gap));
}

pub(super) fn pull(ui: &Ui, from: [f64; 2], to: [f64; 2]) {
    dashed(ui, &wire::loose(from, to), tokens::accent());
}

/// The name of an input as he gave it, or the app's.
pub(super) fn words(name: &Name) -> String {
    app_labels::name(name, None)
}
