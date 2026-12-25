//! The inputs of the open graph, in the order they have in Properties, and the outputs of a group.

use super::draw::words;
use app_commands::nodes::Line;
use app_project::graph::{Entry, Flow, GraphInput, Section};
use app_project::{Graph, Name, ParamKey, Value};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::paint::{standing_line, text, text_in, width};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Id, Pos2, Rect, Sense, Ui, keys, lines, panel, pos2, rename, scroll, vec2};

/// What is a row in the list.
enum Of<'a> {
    Input(&'a GraphInput),
    Section(&'a Section),
}

impl Of<'_> {
    fn key(&self) -> &ParamKey {
        match self {
            Self::Input(input) => &input.key,
            Self::Section(section) => &section.key,
        }
    }

    fn line(&self) -> Line {
        match self {
            Self::Input(input) => Line::Input(input.key.clone()),
            Self::Section(section) => Line::Section(section.key.clone()),
        }
    }
}

/// An input he dragged out of the list, and where he let it go on the screen.
pub(super) type Taken = (ParamKey, Pos2);

fn inputs_list() -> Id {
    Id::unique("inputs_of_graph")
}

fn list_menu() -> Id {
    Id::unique("menu_of_inputs")
}

fn row_menu() -> Id {
    Id::unique("menu_of_input")
}

/// The details have this much of the height, and what is left for the outputs of a group.
const DETAILS: f32 = 0.4;
const OUTPUTS: f32 = 0.3;

pub(super) fn show(ui: &mut Ui, desk: &mut Desk, room: Rect) -> Option<Taken> {
    let graph = desk.app.open_graph().cloned()?;
    ui.painter().rect_filled(room, tokens::SQUARE, tokens::surface());
    standing_line(ui.painter(), room.left(), room.top(), room.bottom(), tokens::border());
    let picked = desk.app.session.nodes.input.as_ref().and_then(|key| graph.input(key.as_str()));
    let picked = picked.or(graph.inputs.first());
    let below = if picked.is_some() { room.height() * DETAILS } else { 0.0 };
    let (top, details) = room.split_top_bottom_at_y(room.bottom() - below);
    let outputs = graph.outputs.as_deref().unwrap_or_default();
    let high = if graph.is_group() {
        (tokens::CONTROL + tokens::CONTROL * outputs.len() as f32).min(top.height() * OUTPUTS)
    } else {
        0.0
    };
    let (inputs, below) = top.split_top_bottom_at_y(top.bottom() - high);
    heading(ui, inputs, "node.in");
    let list = inputs.with_min_y(inputs.top() + tokens::TILE);
    let mut taken = None;
    panel::inside(ui, list, "inputs", |ui| {
        let ground = ui.interact(list, ui.scope_id().with("ground"), Sense::click());
        if let Some(at) = keys::menu_wanted(&ground) {
            menu::open(ui.ctx(), list_menu(), at, tokens::MENU_MIN_WIDTH);
        }
        taken = scroll::down(ui, "inputs", |ui| rows(ui, desk, &graph, (list, room), picked));
    });
    if graph.is_group() {
        heading(ui, below, "nodes.outputs");
        let list = below.with_min_y(below.top() + tokens::TILE);
        panel::inside(ui, list, "outputs", |ui| {
            scroll::down(ui, "outputs", |ui| self::outputs(ui, desk, &graph, (outputs, list)));
        });
    }
    if let Some(input) = picked {
        panel::inside(ui, details, "details", |ui| {
            scroll::down(ui, "details", |ui| super::details::show(ui, desk, &graph, input, details));
        });
    }
    menus(ui.ctx(), desk, &graph);
    taken
}

pub(super) fn heading(ui: &Ui, room: Rect, label: &str) {
    let at = pos2(room.left() + tokens::SPACE_2, room.top() + tokens::TILE / 2.0);
    text(ui.painter(), at, Align2::LEFT_CENTER, app_labels::text(label), Type::LabelStrong, tokens::TEXT);
}

fn row_at(list: Rect, top: f32, n: usize) -> Rect {
    let top = top + tokens::CONTROL_SMALL * n as f32;
    Rect::from_min_size(pos2(list.left() + tokens::HAIRLINE, top), vec2(list.width(), tokens::CONTROL_SMALL))
}

fn rows(
    ui: &mut Ui,
    desk: &mut Desk,
    graph: &Graph,
    (list, room): (Rect, Rect),
    picked: Option<&GraphInput>,
) -> Option<Taken> {
    let mut all: Vec<Of<'_>> = graph.inputs.iter().filter(|i| i.section.is_none()).map(Of::Input).collect();
    for section in &graph.sections {
        all.push(Of::Section(section));
        all.extend(graph.inputs.iter().filter(|i| i.section.as_ref() == Some(&section.key)).map(Of::Input));
    }
    let top = ui.cursor().top();
    let places: Vec<Rect> = (0..all.len()).map(|n| row_at(list, top, n)).collect();
    let id = inputs_list();
    let taken = taken_out(ui, &all, room);
    let order = reorder::run(ui, id, Along::Y, &places);
    let plain = (0..all.len()).filter(|n| !order.carried.contains(n));
    for n in plain.chain(order.carried.iter().copied()) {
        let (Some(of), Some(rect)) = (all.get(n), order.places.get(n)) else { continue };
        let with: Vec<usize> = match of {
            // What is in a section goes with it.
            Of::Section(section) => {
                let inside = |o: &Of<'_>| matches!(o, Of::Input(i) if i.section.as_ref() == Some(&section.key));
                all.iter().enumerate().filter(|(m, o)| *m == n || inside(o)).map(|(m, _)| m).collect()
            }
            Of::Input(_) => vec![n],
        };
        row(ui, desk, graph, (of, *rect), picked, (n, &with));
    }
    if let Some(new) = order.dropped {
        let keys: Vec<ParamKey> = new.iter().filter_map(|n| Some(all.get(*n)?.key().clone())).collect();
        let done = desk.app.order_inputs(&keys);
        desk.check(done);
    }
    let _ = ui.allocate_space(vec2(1.0, tokens::CONTROL_SMALL * all.len() as f32 + tokens::SPACE_4));
    taken
}

/// Let go outside the list it is an Inputs node on the canvas, and the list stays as it is.
fn taken_out(ui: &Ui, all: &[Of<'_>], room: Rect) -> Option<Taken> {
    let carried = reorder::carried(ui.ctx(), inputs_list())?;
    let at = ui.ctx().pointer_latest_pos().filter(|at| at.x < room.left())?;
    if !ui.input(|i| i.pointer.primary_released()) {
        return None;
    }
    let [one] = carried.as_slice() else { return None };
    let Of::Input(input) = all.get(*one)? else { return None };
    reorder::stop(ui.ctx());
    Some((input.key.clone(), at))
}

fn row(
    ui: &mut Ui,
    desk: &mut Desk,
    graph: &Graph,
    (of, rect): (&Of<'_>, Rect),
    picked: Option<&GraphInput>,
    (n, with): (usize, &[usize]),
) {
    let response = ui.interact(rect, ui.scope_id().with(("row", of.key())), Sense::click_and_drag());
    reorder::grab(inputs_list(), &response, n, with);
    let is_picked = matches!(of, Of::Input(i) if picked.is_some_and(|p| p.key == i.key));
    let painter = ui.painter();
    let is_carried = reorder::carried(ui.ctx(), inputs_list()).is_some_and(|c| c.contains(&n));
    if response.hovered() {
        desk.app.session.nodes.over_line = Some(of.line());
    }
    if response.hovered() || is_picked || is_carried {
        painter.rect_filled(rect, tokens::SQUARE, tokens::surface_raised());
    }
    let mut inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
    let (name, note, color) = match of {
        Of::Section(section) => {
            let line = rect.with_max_y(rect.top() + tokens::HAIRLINE);
            painter.rect_filled(line, tokens::SQUARE, tokens::border());
            (&section.name, None, tokens::TEXT)
        }
        Of::Input(input) => {
            if input.section.is_some() {
                inside.min.x += tokens::SPACE_4 - tokens::SPACE_2;
            }
            let from = if input.from_source { "nodes.from_source" } else { "nodes.from_layer" };
            let note = (input.flow() == Flow::Picture).then(|| app_labels::text(from));
            let color = if is_picked { tokens::accent() } else { tokens::TEXT };
            (&input.name, note, if input.hidden { tokens::faded(color, 0.5) } else { color })
        }
    };
    if let Some(note) = note {
        let wide = width(painter, note, Type::Small);
        text_in(painter, inside, Align2::RIGHT_CENTER, note, Type::Small, tokens::TEXT_MUTED);
        inside.max.x -= wide + tokens::SPACE_2;
    }
    let line = (graph.id, of.line());
    lines::name(ui, desk, Some(&line), &words(name), inside, (Type::Label, color));
    if response.clicked()
        && let Of::Input(input) = of
    {
        desk.app.session.nodes.input = Some(input.key.clone());
    }
    if let Some(at) = keys::menu_wanted(&response) {
        ui.ctx().data_mut(|d| d.insert_temp(row_menu(), of.line()));
        menu::open(ui.ctx(), row_menu(), at, tokens::MENU_MIN_WIDTH);
    }
}

fn outputs(ui: &mut Ui, desk: &mut Desk, graph: &Graph, (entries, list): (&[Entry], Rect)) {
    let id = Id::unique("outputs_of_graph");
    let top = ui.cursor().top();
    let places: Vec<Rect> = (0..entries.len()).map(|n| row_at(list, top, n)).collect();
    let order = reorder::run(ui, id, Along::Y, &places);
    let plain = (0..entries.len()).filter(|n| !order.carried.contains(n));
    for n in plain.chain(order.carried.iter().copied()) {
        let (Some(entry), Some(rect)) = (entries.get(n), order.places.get(n)) else { continue };
        let response = ui.interact(*rect, ui.scope_id().with(("output", &entry.key)), Sense::click_and_drag());
        reorder::grab(id, &response, n, &[]);
        if response.hovered() {
            desk.app.session.nodes.over_line = Some(Line::Output(entry.key.clone()));
        }
        if response.hovered() || order.carried.contains(&n) {
            ui.painter().rect_filled(*rect, tokens::SQUARE, tokens::surface_raised());
        }
        let line = (graph.id, Line::Output(entry.key.clone()));
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        lines::name(ui, desk, Some(&line), &words(&entry.name), inside, (Type::Label, tokens::TEXT));
        if let Some(at) = keys::menu_wanted(&response) {
            ui.ctx().data_mut(|d| d.insert_temp(row_menu(), line.1));
            menu::open(ui.ctx(), row_menu(), at, tokens::MENU_MIN_WIDTH);
        }
    }
    if let Some(new) = order.dropped {
        let done = desk.app.order_outputs(&new);
        desk.check(done);
    }
    let _ = ui.allocate_space(vec2(1.0, tokens::CONTROL_SMALL * entries.len() as f32 + tokens::SPACE_2));
}

// ---------- menus ----------

fn menus(ctx: &Context, desk: &mut Desk, graph: &Graph) {
    menu::show(ctx, list_menu(), |m| {
        let word = |key: &str| Name::Word(key.into());
        let new = [
            ("nodes.new_number", GraphInput::value(word("port.value"), Value::Number(0.5))),
            ("nodes.new_color", GraphInput::value(word("node.color"), Value::Color([1.0; 4]))),
            ("nodes.new_switch", GraphInput::value(word("node.switch"), Value::Bool(true))),
            ("nodes.new_layer", GraphInput::picture(word("name.layer"))),
        ];
        for (label, input) in new {
            if m.row(&Row { words: app_labels::text(label), ..Row::default() }) == Pointed::Chosen {
                let done = desk.app.add_input(input);
                desk.check(done);
            }
        }
        m.line();
        m.command(desk, "nodes.add_section");
    });
    let Some(line) = ctx.data(|d| d.get_temp::<Line>(row_menu())) else { return };
    menu::show(ctx, row_menu(), |m| match &line {
        Line::Input(key) => {
            if let Some(input) = graph.input(key.as_str()) {
                input_rows(m, ctx, desk, graph, input);
            }
        }
        Line::Section(key) => {
            if let Some(section) = graph.section(key.as_str()) {
                section_rows(m, ctx, desk, graph, section);
            }
        }
        Line::Output(key) => {
            if let Some(output) = graph.outputs.iter().flatten().find(|e| e.key == *key) {
                rename_row(m, ctx, graph, &line, &output.name);
                delete_row(m, desk, &line, "nodes.delete_output");
            }
        }
        Line::Of(..) => {}
    });
}

fn rename_row(m: &mut Menu<'_>, ctx: &Context, graph: &Graph, line: &Line, name: &Name) {
    if m.row(&Row { words: app_labels::text("in_menu.layer.rename"), ..Row::default() }) == Pointed::Chosen {
        rename::start_word(ctx, lines::id(graph.id, line), &words(name));
    }
}

fn delete_row(m: &mut Menu<'_>, desk: &mut Desk, line: &Line, label: &str) {
    let why_not = desk.app.can_delete_line(line).err().and_then(|why| app_labels::key("reason", why.0));
    let caption = why_not.map_or("", app_labels::text);
    let row = Row { words: app_labels::text(label), caption, grey: why_not.is_some(), danger: true, ..Row::default() };
    if m.row(&row) == Pointed::Chosen {
        let done = desk.app.delete_line(line);
        desk.check(done);
    }
}

fn input_rows(m: &mut Menu<'_>, ctx: &Context, desk: &mut Desk, graph: &Graph, input: &GraphInput) {
    let row = |label: &'static str, current: bool| Row { words: app_labels::text(label), current, ..Row::default() };
    if input.flow() == Flow::Picture {
        for (label, from_source) in [("nodes.layer_in_comp", false), ("nodes.layer_source", true)] {
            if m.row(&row(label, input.from_source == from_source)) == Pointed::Chosen {
                let done = desk.app.change_input(&input.key, |i| i.from_source = from_source);
                desk.check(done);
            }
        }
        m.line();
    }
    if m.row(&row("nodes.add_as_node", false)) == Pointed::Chosen {
        let done = desk.app.show_input_at(&input.key, desk.app.session.nodes.middle);
        desk.check(done);
    }
    rename_row(m, ctx, graph, &Line::Input(input.key.clone()), &input.name);
    if m.row(&row("nodes.hide_in_properties", input.hidden)) == Pointed::Chosen {
        let done = desk.app.change_input(&input.key, |i| i.hidden ^= true);
        desk.check(done);
    }
    if m.row(&row("command.nodes.add_section", false)) == Pointed::Chosen {
        let done = desk.app.add_section(Some(&input.key));
        desk.check(done);
    }
    m.line();
    delete_row(m, desk, &Line::Input(input.key.clone()), "nodes.delete_input");
}

fn section_rows(m: &mut Menu<'_>, ctx: &Context, desk: &mut Desk, graph: &Graph, section: &Section) {
    let row = |label: &'static str, current: bool| Row { words: app_labels::text(label), current, ..Row::default() };
    let line = Line::Section(section.key.clone());
    rename_row(m, ctx, graph, &line, &section.name);
    let done = [
        (row("nodes.section_switch", section.switch.is_some()), 0),
        (row("nodes.section_closed", section.closed), 1),
        (row("command.nodes.add_section", false), 2),
    ]
    .into_iter()
    .filter(|(row, _)| m.row(row) == Pointed::Chosen)
    .map(|(_, what)| match what {
        0 => desk.app.switch_section(&section.key),
        1 => desk.app.close_section(&section.key),
        _ => desk.app.add_section(None),
    })
    .next();
    if let Some(done) = done {
        desk.check(done);
    }
    m.line();
    delete_row(m, desk, &line, "nodes.delete_section");
}
