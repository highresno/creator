//! The canvas a graph lies on: which part of it is seen, and what he does on it with the pointer.

use super::draw::{Scene, dashed, numbers, point, pull};
use super::menus;
use app_commands::nodes::board::{Board, WIRE_NEAR};
use app_commands::nodes::shape::{self, Side};
use app_commands::nodes::{Cut, Hand, OfferFrom, Placing, ShownGraph, What, is_new, makes_loop, may_join, wire};
use app_commands::{App, Reason};
use app_project::graph::{Socket, kind};
use app_project::{GraphId, ItemId, Thing};
use app_ui_kit::board::{self, View, dots};
use app_ui_kit::paint::{frame, ghost};
use app_ui_kit::pointer::{self, Moved};
use app_ui_kit::{Context, Desk, PointerButton, Pos2, Rect, Sense, Ui, carry, keys, tokens};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Where he pressed, and what was there. In the measure of the canvas, but for menus: on the screen.
pub(super) struct Press {
    pub on: On,
    pub at: [f64; 2],
}

pub(super) enum On {
    Board,
    Node(ItemId),
    /// The right edge.
    Edge(ItemId),
    /// Of a frame.
    Corner(ItemId),
    Socket(Side, Socket),
    /// Twice on a group.
    Inside(ItemId),
    /// Twice on nothing.
    Outside,
    /// The right button; `None` = on nothing.
    Menu(ItemId),
    BoardMenu,
}

/// What he is doing.
enum Act {
    /// Nodes he pressed on: they move once he has gone a little way.
    Move {
        anchor: ItemId,
        from: [f64; 2],
        goes: bool,
    },
    /// Something hangs on the pointer until he clicks.
    Hang,
    Wire(Pull),
    Box {
        from: [f64; 2],
        before: BTreeSet<ItemId>,
    },
    Width {
        nodes: Vec<ItemId>,
        was: f64,
        from: f64,
    },
    Size {
        frame: ItemId,
        was: [f64; 2],
        from: [f64; 2],
    },
    /// The right button with Ctrl or Shift: cuts wires, or puts reroutes on them.
    Line {
        from: [f64; 2],
        cuts: bool,
    },
}

/// A wire that hangs on the pointer with one end.
struct Pull {
    /// Its end that stays, and which way it goes from there.
    end: Socket,
    side: Side,
    /// Where it went before.
    was: Option<Socket>,
    from: [f64; 2],
    /// Where he pressed. Until he has gone a little way from there it is a press, and nothing is seen of it.
    pressed: [f64; 2],
    goes: bool,
    target: Option<Socket>,
}

/// A wire he let go of over nothing: a list with what could be on its end opens there.
pub(super) struct Dropped {
    pub from: OfferFrom,
    pub at: [f64; 2],
}

#[derive(Default)]
pub(super) struct Canvas {
    views: BTreeMap<GraphId, View>,
    act: Option<Act>,
    /// The graph he does it in.
    act_in: Option<GraphId>,
    /// The last place it hung in, so nothing is worked out again while he holds still.
    hand: Option<Hand>,
    hanging: app_commands::nodes::Hanging,
    /// The canvas was under the pointer in the last picture.
    is_over: bool,
    /// Where it was last drawn.
    last: Option<(View, Rect)>,
    /// To be brought into view: everything, or what is picked.
    frame: Option<bool>,
}

impl Canvas {
    pub fn on_screen(&self, at: [f64; 2]) -> Pos2 {
        self.last.map_or(point(at), |(view, room)| view.to_screen(room, point(at)))
    }

    pub fn on_board(&self, at: Pos2) -> [f64; 2] {
        numbers(self.last.map_or(at, |(view, room)| view.to_board(room, at)))
    }

    /// `all` = everything, else what is picked.
    pub fn bring_into_view(&mut self, all: bool) {
        self.frame = Some(all);
    }

    pub fn leave(&mut self, desk: &mut Desk) {
        desk.app.session.nodes.pointer = None;
        if let Some(act) = self.act.take() {
            self.drop_it(desk, act);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) -> Option<Dropped> {
        let shown = desk.app.shown_graph();
        // Another layer, another graph: what he was doing in this one is as if it never began.
        if self.act.is_some() && self.act_in != shown.as_ref().map(|s| s.graph) {
            self.leave(desk);
        }
        let shown = shown?;
        self.act_in = Some(shown.graph);
        let is_going = self.act.is_some();
        let view = self.look(desk, &shown, room);
        self.last = Some((view, room));
        ui.painter().rect_filled(room, tokens::SQUARE, tokens::bg());
        // Where nodes snap.
        let step = board::dots_apart(app_commands::nodes::board::GRID as f32, view.zoom);
        dots(ui.painter(), room, view.to_screen(room, Pos2::ZERO), step);
        let at = ui.ctx().pointer_latest_pos().map(|p| numbers(view.to_board(room, p)));
        self.tell(&mut desk.app, &view, room, at);
        let mut dropped = None;
        if let Some(at) = at {
            dropped = self.go_on(ui.ctx(), desk, &view, at);
        }
        let project = Arc::clone(desk.app.store.project());
        let sizes = desk.app.session.nodes.sizes.clone();
        let Some(board) = Board::new(&project, shown.graph, &sizes) else { return dropped };
        let looked_at = desk.app.looked_at().map(|(_, spot, _)| spot).filter(|s| *s == shown.spot(s.node));
        let scene = Scene {
            board: &board,
            shown: &shown,
            looked_at: looked_at.map(|s| s.node),
            zoom: view.zoom,
            target: self.target(),
            hot: self.hot(&board, at, view.zoom, ui.ctx()),
            pulled: self.pull().and_then(|p| p.was.clone()),
        };
        let mut moved = None;
        let press = board::show(ui, desk.app.session.nodes.panel().code(), room, &view, |ui| {
            let seen = view.seen(room);
            let ground = ui.interact(seen, ui.scope_id().with("ground"), Sense::click_and_drag());
            let on_ground = pointer::pressed(&ground).map(|at| Press { on: On::Board, at: numbers(at) });
            let mut press = scene.draw(ui, desk).or(on_ground);
            self.overlay(ui, &scene, at);
            self.is_over = ui.rect_contains_pointer(seen);
            // After the nodes: a file may be for a field on one of them.
            let fits = |t: &[Thing]| !desk.app.for_nodes(t).is_empty();
            if carry::carried(ui.ctx()).is_some_and(|t| fits(&t))
                && let Some((things, at)) = carry::dropped_on(ui, seen).zip(at)
            {
                let done = desk.app.add_media_nodes(&things, at);
                desk.check(done);
            }
            if carry::assets(ui.ctx()).is_some_and(|a| !desk.app.for_open_nodes(&a).is_empty())
                && let Some((assets, at)) = carry::assets_dropped_on(ui, seen).zip(at)
            {
                let done = desk.app.drop_assets_in_nodes(&assets, at);
                desk.check(done);
            }
            if ground.double_clicked() {
                press = ground.interact_pointer_pos().map(|at| Press { on: On::Outside, at: numbers(at) });
            } else if let Some(at) = keys::menu_wanted(&ground) {
                press = Some(Press { on: On::BoardMenu, at: numbers(at) });
            }
            if !is_going {
                self.line(ui, seen, at);
            } else if matches!(self.act, Some(Act::Hang)) {
                // The click that puts it down does nothing else.
                ui.interact(seen, ui.scope_id().with("shield"), Sense::click_and_drag());
            }
            moved = wanted_view(ui, seen, &view, room);
            press
        });
        if let Some(new) = moved.filter(|_| !matches!(self.act, Some(Act::Line { .. }))) {
            self.views.insert(shown.graph, new);
            ui.ctx().request_repaint();
        }
        // Letting go of the second press is both the end of a box and a double-click.
        let is_twice = |press: &Press| matches!(press.on, On::Inside(_) | On::Outside);
        if let Some(press) = press.filter(|p| self.act.is_none() && (!is_going || is_twice(p))) {
            self.begin(ui.ctx(), desk, &scene, press, view.zoom);
        }
        menus::show(ui.ctx(), desk, &shown);
        dropped
    }

    /// The part of this graph he looks at. One he has not seen before is shown whole.
    fn look(&mut self, desk: &Desk, shown: &ShownGraph, room: Rect) -> View {
        let is_new = !self.views.contains_key(&shown.graph);
        if let Some(all) = self.frame.take().or(is_new.then_some(true))
            && let Some(board) = desk.app.board()
        {
            let nodes = board.graph.nodes().iter().map(|n| n.id);
            let picked: Vec<_> = nodes.clone().filter(|n| desk.app.session.parts.contains(n)).collect();
            let wanted: Vec<_> = if all || picked.is_empty() { nodes.collect() } else { picked };
            if let Some([low, high]) = board.around(wanted) {
                let what = Rect::from_min_max(point(low), point(high));
                self.views.insert(shown.graph, View::around(room, what, tokens::NODES_MARGIN, tokens::NODES_FIT));
            }
        }
        self.views.get(&shown.graph).copied().unwrap_or_default()
    }

    /// What commands need to know: where he points and where he looks.
    fn tell(&self, app: &mut App, view: &View, room: Rect, at: Option<[f64; 2]>) {
        let nodes = &mut app.session.nodes;
        nodes.pointer = at.filter(|_| self.is_over);
        nodes.middle = numbers(view.to_board(room, room.center()));
    }

    /// The wire he pulls, once it goes.
    fn pull(&self) -> Option<&Pull> {
        if let Some(Act::Wire(pull)) = &self.act { Some(pull).filter(|p| p.goes) } else { None }
    }

    fn target(&self) -> Option<(Side, Socket)> {
        let pull = self.pull()?;
        let other = if pull.side == Side::Out { Side::In } else { Side::Out };
        Some((other, pull.target.clone()?))
    }

    /// The wires that light up.
    fn hot(&self, board: &Board<'_>, at: Option<[f64; 2]>, zoom: f32, ctx: &Context) -> Vec<Socket> {
        if let Some(on) = &self.hanging.on {
            return vec![on.clone()];
        }
        let free = |p: &&Pull| p.side == Side::Out && p.was.is_none() && p.target.is_none() && !keys::alone(ctx);
        let Some((pull, at)) = self.pull().filter(free).zip(at) else { return Vec::new() };
        let near = f64::from(zoom).recip() * WIRE_NEAR;
        let own = board.wires().into_iter().filter(|w| w.from == pull.end && wire::distance(at, &w.line) < near);
        own.map(|w| w.to).take(1).collect()
    }

    // ---------- beginning ----------

    /// The right button with Ctrl or Shift, anywhere on the canvas.
    fn line(&mut self, ui: &Ui, seen: Rect, at: Option<[f64; 2]>) {
        let (cuts, puts) = (keys::in_steps(ui.ctx()), keys::fine(ui.ctx()));
        if let Some(from) = at.filter(|_| (cuts || puts) && pointer::pressed_right(ui, seen)) {
            keys::no_menu_now(ui.ctx());
            self.act = Some(Act::Line { from, cuts });
        }
    }

    fn begin(&mut self, ctx: &Context, desk: &mut Desk, scene: &Scene<'_>, press: Press, zoom: f32) {
        let Press { on, at } = press;
        match on {
            On::Menu(node) => {
                if !desk.app.session.parts.contains(&node) {
                    desk.app.pick_nodes([node]);
                }
                menus::open(ctx, desk, node, point(at));
            }
            On::BoardMenu => menus::open_board(ctx, desk, point(at)),
            On::Inside(node) => desk.app.enter_group(node),
            On::Outside => {
                let done = desk.app.add_reroute_at(at, f64::from(zoom));
                let is_on_wire = matches!(done, Ok(true));
                desk.check(done.map(|_| ()));
                if !is_on_wire && scene.shown.is_inside() {
                    desk.app.leave_group(scene.shown.path.len() - 1);
                }
            }
            On::Socket(side, socket) => self.act = Some(Act::Wire(pull_from(scene.board, side, socket, at))),
            On::Board => match near_socket(scene.board, at, zoom, |_, _| true) {
                Some((side, socket)) => self.act = Some(Act::Wire(pull_from(scene.board, side, socket, at))),
                None => {
                    let before = if keys::adds_to_pick(ctx) { picked(&desk.app) } else { BTreeSet::new() };
                    desk.app.pick_nodes(before.iter().copied());
                    self.act = Some(Act::Box { from: at, before });
                }
            },
            On::Node(node) => self.press_node(ctx, desk, node, at),
            On::Edge(node) => {
                let all = picked(&desk.app);
                let nodes = if all.contains(&node) { all.into_iter().collect() } else { vec![node] };
                let has_width =
                    |n: &ItemId| scene.board.graph.node(*n).is_some_and(|i| shape::has_width(i.kind.as_str()));
                let nodes = nodes.into_iter().filter(has_width).collect();
                self.act = Some(Act::Width { nodes, was: scene.board.width(node), from: at[0] });
            }
            On::Corner(frame) => {
                self.act = Some(Act::Size { frame, was: scene.board.size(frame), from: at });
            }
        }
    }

    fn press_node(&mut self, ctx: &Context, desk: &mut Desk, node: ItemId, at: [f64; 2]) {
        let mut all = picked(&desk.app);
        if keys::in_steps(ctx) && keys::fine(ctx) {
            desk.app.look_at(node);
            return;
        }
        if keys::adds_to_pick(ctx) {
            if !all.remove(&node) {
                all.insert(node);
            }
            desk.app.pick_nodes(all.iter().copied());
        } else if !all.contains(&node) {
            all = BTreeSet::from([node]);
            desk.app.pick_nodes([node]);
        }
        if all.contains(&node) {
            self.act = Some(Act::Move { anchor: node, from: at, goes: false });
        }
    }

    // ---------- going on ----------

    fn go_on(&mut self, ctx: &Context, desk: &mut Desk, view: &View, at: [f64; 2]) -> Option<Dropped> {
        let zoom = f64::from(view.zoom);
        // A command gave him something to put down.
        if self.act.is_none()
            && let Some(placing) = desk.app.session.nodes.placing.take()
        {
            let done = desk.app.begin_placing(placing);
            desk.check(done);
            (self.act, self.hand) = (Some(Act::Hang), None);
            ctx.request_repaint();
        }
        let act = self.act.take()?;
        if keys::cancelled(ctx) {
            self.drop_it(desk, act);
            return None;
        }
        let hand = Hand { at, zoom, inserts: !keys::alone(ctx), rewires: keys::fine(ctx) };
        let held = ctx.input(|i| i.pointer.button_down(PointerButton::Primary));
        let is_far = |from: [f64; 2], far: f64| (at[0] - from[0]).hypot(at[1] - from[1]) * zoom >= far;
        match act {
            Act::Hang => {
                self.hang(desk, hand);
                let clicked = ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary));
                if clicked && self.is_over { self.put_down(desk, hand) } else { self.act = Some(Act::Hang) }
            }
            Act::Move { anchor, from, goes } => {
                let mut goes = goes;
                if !goes && is_far(from, 3.0) {
                    goes = pick_up(desk, anchor, from);
                    self.hand = None;
                }
                if goes {
                    self.hang(desk, hand);
                }
                match (held, goes) {
                    (true, _) => self.act = Some(Act::Move { anchor, from, goes }),
                    (false, true) => self.put_down(desk, hand),
                    (false, false) => {}
                }
            }
            Act::Wire(mut pull) => {
                pull.goes |= is_far(pull.pressed, tokens::PULL_STARTS);
                if pull.goes {
                    pull.target = desk.app.board().and_then(|b| near_target(&b, &pull, at, view.zoom));
                }
                if held {
                    self.act = Some(Act::Wire(pull));
                } else if pull.goes && is_far(pull.pressed, tokens::PULL_STARTS) {
                    return self.let_go(desk, pull, at, view.zoom);
                }
            }
            Act::Box { from, before } => {
                let found = desk.app.board().map(|b| in_box(&b, from, at)).unwrap_or_default();
                if is_far(from, 2.0) {
                    desk.app.pick_nodes(before.union(&found).copied());
                }
                if held {
                    self.act = Some(Act::Box { from, before });
                }
            }
            Act::Width { nodes, was, from } => {
                if is_far([from, at[1]], 3.0) || desk.app.store.is_dragging() {
                    let done = desk.app.drag_node_width(&nodes, was + at[0] - from);
                    desk.check(done);
                }
                self.keep_or_end(desk, held, Act::Width { nodes, was, from });
            }
            Act::Size { frame, was, from } => {
                if is_far(from, 3.0) || desk.app.store.is_dragging() {
                    let done = desk.app.drag_frame_size(frame, [was[0] + at[0] - from[0], was[1] + at[1] - from[1]]);
                    desk.check(done);
                }
                self.keep_or_end(desk, held, Act::Size { frame, was, from });
            }
            Act::Line { from, cuts } => {
                if ctx.input(|i| i.pointer.button_down(PointerButton::Secondary)) {
                    self.act = Some(Act::Line { from, cuts });
                } else {
                    let line: Cut = [from, at];
                    let done = if cuts { desk.app.cut_wires(line) } else { desk.app.add_reroutes(line, zoom) };
                    desk.check(done);
                }
            }
        }
        None
    }

    fn keep_or_end(&mut self, desk: &mut Desk, held: bool, act: Act) {
        if held {
            self.act = Some(act);
        } else if desk.app.store.is_dragging() {
            let done = desk.app.store.end_drag();
            desk.check(done);
        }
    }

    fn hang(&mut self, desk: &mut Desk, hand: Hand) {
        if self.hand == Some(hand) {
            return;
        }
        self.hand = Some(hand);
        match desk.app.hang(hand) {
            Ok(hanging) => self.hanging = hanging,
            Err(why) => desk.check(Err(why)),
        }
    }

    fn put_down(&mut self, desk: &mut Desk, hand: Hand) {
        let done = desk.app.put_down(hand);
        desk.check(done);
        self.hanging = Default::default();
        self.hand = None;
    }

    fn drop_it(&mut self, desk: &mut Desk, act: Act) {
        let done = match act {
            Act::Hang | Act::Move { goes: true, .. } => desk.app.drop_placing(),
            Act::Width { .. } | Act::Size { .. } if desk.app.store.is_dragging() => desk.app.store.cancel_drag(),
            Act::Box { before, .. } => {
                desk.app.pick_nodes(before);
                Ok(())
            }
            _ => Ok(()),
        };
        desk.check(done);
        self.hanging = Default::default();
        self.hand = None;
    }

    /// On a socket it is a wire; over nothing one that had a place comes out, and a new one asks what goes there.
    fn let_go(&mut self, desk: &mut Desk, pull: Pull, at: [f64; 2], zoom: f32) -> Option<Dropped> {
        if let Some(target) = &pull.target {
            let (from, to) = if pull.side == Side::Out { (&pull.end, target) } else { (target, &pull.end) };
            // Back where it was is no change.
            let done = if pull.was.as_ref() == Some(to) { Ok(()) } else { desk.app.join(from, to, pull.was.as_ref()) };
            desk.check(done);
            return None;
        }
        let loops = |side: Side, socket: &Socket, board: &Board<'_>| {
            let (from, to) = if pull.side == Side::Out { (&pull.end, socket) } else { (socket, &pull.end) };
            side != pull.side && makes_loop(&board.wiring, from, to)
        };
        let is_loop = desk
            .app
            .board()
            .is_some_and(|b| near_socket(&b, at, zoom, |side, socket| loops(side, socket, &b)).is_some());
        if is_loop && self.is_over {
            desk.refuse(&Reason("in_a_loop"));
            return None;
        }
        let is_on_node = desk.app.board().is_none_or(|b| node_at(&b, at).is_some());
        if !self.is_over || is_on_node {
            return None;
        }
        if let Some(was) = &pull.was {
            let done = desk.app.unplug(was);
            desk.check(done);
            return None;
        }
        if is_new(&pull.end) {
            return None;
        }
        let from = if pull.side == Side::Out { OfferFrom::Output(pull.end) } else { OfferFrom::Input(pull.end) };
        Some(Dropped { from, at })
    }

    // ---------- what is seen of it ----------

    fn overlay(&self, ui: &Ui, scene: &Scene<'_>, at: Option<[f64; 2]>) {
        for (node, to) in &self.hanging.makes_room {
            ghost(ui.painter(), Rect::from_min_size(point(*to), scene.rect(*node).size()));
        }
        let Some(at) = at else { return };
        match &self.act {
            Some(Act::Wire(pull_of)) if pull_of.goes => {
                let end = match self.target() {
                    Some((side, socket)) => scene.board.socket_at(side, &socket),
                    None => at,
                };
                if pull_of.side == Side::Out { pull(ui, pull_of.from, end) } else { pull(ui, end, pull_of.from) }
            }
            Some(Act::Box { from, .. }) => {
                let rect = Rect::from_two_pos(point(*from), point(at));
                ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::accent(), tokens::PICK_FILL));
                frame(ui.painter(), rect, tokens::SQUARE, tokens::accent());
            }
            Some(Act::Line { from, .. }) => dashed(ui, &[*from, at], tokens::TEXT),
            _ => {}
        }
    }
}

fn wanted_view(ui: &Ui, seen: Rect, view: &View, room: Rect) -> Option<View> {
    if let Some((times, at)) = pointer::zoomed_by_hand(ui, seen) {
        return Some(view.zoomed(room, times, at, tokens::NODES_ZOOM));
    }
    match pointer::moved(ui, seen)? {
        Moved::Zoom(times, at) => Some(view.zoomed(room, times, at, tokens::NODES_ZOOM)),
        Moved::Pan(by) => Some(View { from: view.from + by, ..*view }),
        Moved::Time(_) => None,
    }
}

fn picked(app: &App) -> BTreeSet<ItemId> {
    app.picked_nodes().iter().map(|n| n.id).collect()
}

/// He goes on with the nodes he pressed on: they hang on the pointer while he holds the button.
fn pick_up(desk: &mut Desk, anchor: ItemId, from: [f64; 2]) -> bool {
    let Some(board) = desk.app.board() else { return false };
    let (graph, nodes) = (board.graph.id, board.with_framed(&picked(&desk.app)));
    let what = What::Moved { anchor, nodes };
    let done = desk.app.begin_placing(Placing { graph, what, pulled: None, from, number: None });
    let goes = done.is_ok();
    desk.check(done);
    goes
}

/// A wire in this socket comes along; a free one begins a new wire.
fn pull_from(board: &Board<'_>, side: Side, socket: Socket, pressed: [f64; 2]) -> Pull {
    let linked = if side == Side::In { board.wiring.link_to(&socket).cloned() } else { None };
    match linked {
        Some(from) => {
            let at = board.socket_at(Side::Out, &from);
            Pull { end: from, side: Side::Out, was: Some(socket), from: at, pressed, goes: false, target: None }
        }
        None => {
            let from = board.socket_at(side, &socket);
            Pull { end: socket, side, was: None, from, pressed, goes: false, target: None }
        }
    }
}

/// The nearest socket that is meant from here.
fn near_socket(
    board: &Board<'_>,
    at: [f64; 2],
    zoom: f32,
    fits: impl Fn(Side, &Socket) -> bool,
) -> Option<(Side, Socket)> {
    let reach = f64::from(tokens::SOCKET_NEAR / zoom);
    let mut best: Option<(f64, Side, Socket)> = None;
    for (node, shape) in &board.shapes {
        let [x, y] = board.graph.place(*node);
        for plug in &shape.plugs {
            let far = (x + plug.at[0] - at[0]).hypot(y + plug.at[1] - at[1]);
            let is_better = far < best.as_ref().map_or(reach, |b| b.0);
            if is_better && fits(plug.side, &plug.socket) {
                best = Some((far, plug.side, plug.socket.clone()));
            }
        }
    }
    best.map(|(_, side, socket)| (side, socket))
}

fn near_target(board: &Board<'_>, pull: &Pull, at: [f64; 2], zoom: f32) -> Option<Socket> {
    let fits = |side: Side, socket: &Socket| match pull.side {
        Side::Out => side == Side::In && may_join(&board.wiring, &pull.end, socket),
        Side::In => side == Side::Out && may_join(&board.wiring, socket, &pull.end),
    };
    near_socket(board, at, zoom, fits).map(|(_, socket)| socket)
}

fn node_at(board: &Board<'_>, at: [f64; 2]) -> Option<ItemId> {
    let mut nodes = board.graph.nodes().iter().rev().map(|n| n.id);
    nodes.find(|n| {
        let ([x, y], [w, h]) = (board.graph.place(*n), board.size(*n));
        (x..=x + w).contains(&at[0]) && (y..=y + h).contains(&at[1])
    })
}

/// Every node the box touches. A frame only with all of it, or he could not pick what lies in it.
fn in_box(board: &Board<'_>, a: [f64; 2], b: [f64; 2]) -> BTreeSet<ItemId> {
    let (low, high) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
    let touched = |n: &ItemId| {
        let ([x, y], [w, h]) = (board.graph.place(*n), board.size(*n));
        if board.graph.is_kind(*n, kind::FRAME) {
            return x >= low[0] && y >= low[1] && x + w <= high[0] && y + h <= high[1];
        }
        x <= high[0] && y <= high[1] && x + w >= low[0] && y + h >= low[1]
    };
    board.graph.nodes().iter().map(|n| n.id).filter(touched).collect()
}
