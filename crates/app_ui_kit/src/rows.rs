//! Rows of values: a name to the left, its field to the right. The names of a block share one column.

use crate::buttons::tip;
use crate::fields::{self, Columns, Field, code, control, font_style, named, named_and_dragged, tall};
use crate::paint::{bottom_line, text_in, width};
use crate::tokens::{self, Type};
use crate::{Desk, grade, lines};
use app_project::graph::Section;
use app_project::schema::{self, Control, ParamSpec, Unit};
use app_project::{Address, Family, GraphId, ItemId, ParamKey, Thing, Value};
use egui::{Align2, Rect, Response, Ui, pos2, vec2};

/// Every value of one thing, in the order its description has. Gives the height it took.
pub fn block(ui: &mut Ui, desk: &mut Desk, owner: Thing, place: Rect) -> f32 {
    let high = if matches!(owner, Thing::Item(_)) { tokens::PART_ROW } else { tokens::TILE };
    some(ui, desk, (owner, high), place, |_| true)
}

/// Only those that are `wanted`: the letters of a text apart from where it stands. `high` = how high a row is.
pub fn some(
    ui: &mut Ui,
    desk: &mut Desk,
    (owner, high): (Thing, f32),
    place: Rect,
    wanted: impl Fn(&ParamSpec) -> bool,
) -> f32 {
    let mut specs = desk.app.rows_in_properties(owner);
    specs.retain(|s| wanted(s));
    let pairs = specs.iter().any(|s| {
        s.control() == Control::NumberPair || (s.unit == Unit::Degrees && s.control() == Control::NumberField)
    });
    let columns = Columns::of(place.width(), pairs);
    let grade = grade::of(desk, owner);
    let names = specs.iter().filter(|s| tall(ui, desk, &address(owner, s), s, place.width()).is_none());
    let names = names.filter(|s| !grade::is_drawn_apart(desk, s)).map(|s| room_of_name(ui, s)).fold(0.0, f32::max);
    let names = names.min((place.width() - tokens::SPACE_3 - tokens::SPACE_2) / 2.0 + tokens::SPACE_1);
    let is_effect = is_effect(desk, owner);
    // What he drags, types in or has a list open for goes on when its row is out of sight.
    let ctx = ui.ctx();
    let at_work = desk.app.store.is_dragging()
        || ctx.dragged_id().is_some()
        || ctx.text_edit_focused()
        || crate::menu::any_open(ctx);
    let mut top = place.top();
    top += grade.map_or(0.0, |effect| grade::on_top(ui, desk, effect, place));
    let mut section: Option<OpenSection> = None;
    for (i, spec) in specs.iter().enumerate() {
        if is_effect && spec.key == OUTPUT && i > 0 {
            top += output_heading(ui, place, top);
        }
        if spec.apart && i > 0 {
            top += tokens::APART;
        }
        let at = address(owner, spec);
        let own = section_of(desk, &at);
        if own.as_ref().map(|s| &s.key) != section.as_ref().map(|s| &s.section.key) {
            section = own.map(|own| {
                let row = Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), high));
                top = row.bottom();
                OpenSection::show(ui, desk, owner, own, row)
            });
            if let (Some(effect), Some(section)) = (grade, section.as_ref().filter(|s| s.open)) {
                let was = ui.opacity();
                if section.off {
                    ui.multiply_opacity(tokens::DISABLED);
                }
                top += grade::under_heading(ui, desk, effect, section.section.key.as_str(), place.with_min_y(top));
                ui.set_opacity(was);
            }
        }
        if section.as_ref().is_some_and(|s| s.hides(spec)) || grade::is_drawn_apart(desk, spec) {
            continue;
        }
        let was = ui.opacity();
        if section.as_ref().is_some_and(|s| s.off) {
            ui.multiply_opacity(tokens::DISABLED);
        }
        let tall = tall(ui, desk, &at, spec, place.width());
        let row = Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tall.unwrap_or(high)));
        let under = code::height(ui, desk, &at, place.width());
        let whole = row.with_max_y(row.bottom() + under);
        if ui.is_rect_visible(whole) || at_work {
            if tall.is_some() {
                let id = ui.scope_id().with(("value", &at));
                control(ui, desk, &Field { at: &at, spec, id, small: false }, row, columns);
            } else {
                value_row(ui, desk, (&at, spec, &shown_name(spec)), row, (names, columns));
            }
            if under > 0.0 {
                code::line(ui, desk, &at, whole.with_min_y(row.bottom()));
            }
            if i + 1 < specs.len() {
                bottom_line(ui.painter(), whole, tokens::border());
            }
        }
        ui.set_opacity(was);
        top = whole.bottom();
        if spec.control() == Control::Font {
            let row = row.translate(vec2(0.0, top - row.top()));
            let (id, inside) = (ui.scope_id().with(("font_style", &at)), insides(row));
            let words = app_labels::text("font.style");
            font_style(ui, desk, &at, id, after_name(ui, inside, words));
            text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
            bottom_line(ui.painter(), row, tokens::border());
            top = row.bottom();
        }
    }
    top - place.top()
}

/// A section of an effect: its own, or one of the inputs of the graph it uses.
struct OpenSection {
    section: Section,
    open: bool,
    /// Its switch is off: what is in it does nothing.
    off: bool,
}

impl OpenSection {
    fn show(ui: &mut Ui, desk: &mut Desk, owner: Thing, section: Section, row: Rect) -> Self {
        let at = |key: &ParamKey| Address { owner, param: key.clone() };
        let switch = section.switch.as_ref().and_then(|key| desk.app.store.project().spec(&at(key)));
        let switch = switch.map(std::borrow::Cow::into_owned);
        let off = is_off(desk, owner, &section);
        let Thing::Item(user) = owner else { return Self { section, open: true, off } };
        let turned = (user, section.key.clone());
        let open = section.closed == desk.app.session.turned_sections.contains(&turned);
        if lines::section(ui, desk, user, (&section, open, switch.as_ref()), row) {
            let all = &mut desk.app.session.turned_sections;
            if !all.remove(&turned) {
                all.insert(turned);
            }
            ui.ctx().request_repaint();
        }
        bottom_line(ui.painter(), row, tokens::border());
        Self { section, open, off }
    }

    /// The switch stands on the line of the section itself.
    fn hides(&self, spec: &ParamSpec) -> bool {
        !self.open || self.section.switch.as_ref().is_some_and(|s| s.as_str() == spec.key)
    }
}

fn is_off(desk: &Desk, owner: Thing, section: &Section) -> bool {
    let at = section.switch.clone().map(|param| Address { owner, param });
    at.is_some_and(|at| fields::now(desk, &at) == Some(Value::Bool(false)))
}

/// Is this value in a section that is switched off?
pub fn is_switched_off(desk: &Desk, at: &Address) -> bool {
    section_of(desk, at).is_some_and(|s| is_off(desk, at.owner, &s))
}

/// The graph an effect or a group uses.
pub(crate) fn graph_used(desk: &Desk, user: ItemId) -> Option<GraphId> {
    let project = desk.app.store.project();
    project.graph_of(project.items(project.holder(user)?)?.get(user)?.1)
}

fn section_of(desk: &Desk, at: &Address) -> Option<Section> {
    let Thing::Item(user) = at.owner else { return None };
    let project = desk.app.store.project();
    let Some(graph) = graph_used(desk, user) else { return schema::section(project.spec(at)?.section?) };
    let graph = project.graph(graph)?;
    let key = graph.input(at.param.as_str())?.section.as_ref()?;
    graph.section(key.as_str()).cloned()
}

/// What he has written himself about an input comes when the pointer rests on its name.
fn with_note(desk: &Desk, at: &Address, response: Response) {
    let Thing::Item(user) = at.owner else { return };
    let graph = graph_used(desk, user).and_then(|g| desk.app.store.project().graph(g));
    if let Some(note) = graph.and_then(|g| g.input(at.param.as_str())).and_then(|i| i.note.as_deref()) {
        tip(response, note, None);
    }
}

/// The first of the values every effect has after its own.
const OUTPUT: &str = "blend";

fn address(owner: Thing, spec: &ParamSpec) -> Address {
    Address { owner, param: ParamKey::new(&spec.key) }
}

fn is_effect(desk: &Desk, owner: Thing) -> bool {
    let project = desk.app.store.project();
    let Thing::Item(id) = owner else { return false };
    project.holder(id).and_then(|h| project.items(h)?.get(id)).is_some_and(|(family, _)| family == Family::Effect)
}

fn output_heading(ui: &Ui, place: Rect, top: f32) -> f32 {
    let row = Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tokens::PART_HEADING));
    let words = row.with_min_x(row.left() + tokens::CONTROL).translate(vec2(0.0, 3.0));
    text_in(
        ui.painter(),
        words,
        Align2::LEFT_CENTER,
        app_labels::text("section.output"),
        Type::Label,
        tokens::TEXT_MUTED,
    );
    row.height()
}

fn insides(row: Rect) -> Rect {
    let least = row.min + vec2(tokens::SPACE_3, 1.5);
    Rect::from_min_max(least, row.max - vec2(tokens::SPACE_2, tokens::HAIRLINE + 1.5))
}

/// What its name leaves free. A name that is too long is cut, never what is chosen.
fn after_name(ui: &Ui, inside: Rect, name: &str) -> Rect {
    let end = inside.left() + width(ui.painter(), name, Type::Label) + tokens::SPACE_2;
    inside.with_min_x(end.min(inside.right() - tokens::FIELD_WIDTH).max(inside.left()))
}

/// One value in a row by itself that takes all of it, with only as much of its name as is not said over it.
pub(crate) fn alone(ui: &mut Ui, desk: &mut Desk, of: (&Address, &ParamSpec), row: Rect) {
    let name = shown_name(of.1);
    let names = room_of_name(ui, of.1);
    // Where there is hardly room for the value it stands alone.
    let has_room = names + tokens::SPACE_2 + tokens::FIELD_WIDTH <= insides(row).width();
    let (name, names) = if has_room { (name, names) } else { (String::new(), 0.0) };
    value_row(ui, desk, (of.0, of.1, &name), row, (names, Columns { pair: None }));
}

/// The name in front of a value, and a button beside it for taking the value from the picture.
fn room_of_name(ui: &Ui, spec: &ParamSpec) -> f32 {
    let button = grade::tool_of(spec).map_or(0.0, |_| tokens::CONTROL_TINY + tokens::SPACE_1);
    let dot = grade::dot(spec).map_or(0.0, |_| tokens::COLOR_DOT + tokens::SPACE_2);
    width(ui.painter(), &shown_name(spec), Type::Label) + button + dot
}

fn shown_name(spec: &ParamSpec) -> String {
    grade::short_name(spec).map_or_else(|| name_of(spec), str::to_owned)
}

fn value_row(
    ui: &mut Ui,
    desk: &mut Desk,
    (at, spec, name): (&Address, &ParamSpec, &str),
    row: Rect,
    (names, columns): (f32, Columns),
) {
    let inside = insides(row);
    let id = ui.scope_id().with(("value", at));
    let field_of = Field { at, spec, id, small: false };
    let columns = columns.holding(ui, desk, &field_of, inside.width());
    let wide = columns.width().unwrap_or(inside.width() - names - tokens::SPACE_2);
    let field = match spec.control() {
        Control::Slider | Control::NumberField | Control::NumberPair => inside.with_min_x(inside.right() - wide),
        // These may use all the room their name leaves free, and the button for a line to another value.
        _ => {
            let free = after_name(ui, inside, name);
            let button = if spec.can_have_code() { tokens::ICON } else { 0.0 };
            free.with_min_x((free.left() + button).min(inside.right() - tokens::FIELD_WIDTH).max(free.left()))
        }
    };
    // One number leaves the room of the other for the name.
    let is_one = spec.control() == Control::NumberField && spec.unit != Unit::Degrees;
    let end = if is_one { columns.single(inside).left() } else { field.left() };
    let label = inside.with_max_x(end - tokens::SPACE_2);
    let was = ui.opacity();
    if !desk.app.store.project().counts(at.owner, spec) {
        ui.multiply_opacity(tokens::DISABLED);
    }
    // What he sees of these is smaller than their room, and what is left is the value too.
    let is_wide = matches!(
        spec.control(),
        Control::Switch | Control::Color | Control::Path | Control::Drawing | Control::Hints | Control::Folder
    );
    let response = named_and_dragged(ui, desk, &field_of, if is_wide { row } else { label });
    with_note(desk, at, response);
    let mut begins = control(ui, desk, &field_of, field, columns);
    let mut label = label;
    if let (Some(tool), Thing::Item(effect)) = (grade::tool_of(spec), at.owner) {
        let middle = pos2(begins - tokens::SPACE_1 - tokens::CONTROL_TINY / 2.0, row.center().y);
        let button = Rect::from_center_size(middle, egui::Vec2::splat(tokens::CONTROL_TINY));
        grade::tool_button(ui, desk, effect, tool, button);
        begins = button.left();
        label.max.x = label.right().min(begins);
    }
    let ink = if desk.app.is_changed_by_hand(at) { tokens::accent() } else { tokens::TEXT_MUTED };
    let dimmed = ui.opacity();
    ui.set_opacity(was);
    if spec.can_have_code()
        && let Some(end) = code::whip_from_row(ui, desk, at, (row, begins), id)
    {
        label.max.x = label.right().min(end);
    }
    ui.set_opacity(dimmed);
    if let Some(color) = grade::dot(spec) {
        let radius = tokens::COLOR_DOT / 2.0;
        ui.painter().circle_filled(label.left_center() + vec2(radius, 0.0), radius, color);
        label.min.x += tokens::COLOR_DOT + tokens::SPACE_2;
    }
    text_in(ui.painter(), label, Align2::LEFT_CENTER, name, Type::Label, ink);
    if desk.app.is_exposed(at) {
        exposed_mark(ui, pos2(row.left() + tokens::SPACE_3 / 2.0, row.center().y));
    }
    ui.set_opacity(was);
}

/// Beside a value that is set by who shows the comp.
pub fn exposed_mark(ui: &Ui, at: egui::Pos2) {
    ui.painter().circle_filled(at, tokens::EXPOSED, tokens::accent());
}

/// How high [`one`] needs its row now, `usual` for a field like most.
pub fn height_of_one(ui: &Ui, desk: &Desk, (at, spec): (&Address, &ParamSpec), wide: f32, usual: f32) -> f32 {
    tall(ui, desk, at, spec, wide).unwrap_or(usual) + code::height(ui, desk, at, wide)
}

/// One value in a row by itself, as on a node: its field takes what `names`, the widest name of its block, leaves.
/// `draw_name` = the room for the name, for who lets him change it there.
pub fn one(
    ui: &mut Ui,
    desk: &mut Desk,
    (at, spec, names): (&Address, &ParamSpec, f32),
    row: Rect,
    draw_name: impl FnOnce(&mut Ui, &mut Desk, Rect, &str),
) {
    let under = code::height(ui, desk, at, row.width());
    if under > 0.0 {
        code::line(ui, desk, at, row.with_min_y(row.bottom() - under));
    }
    let row = row.with_max_y(row.bottom() - under);
    let id = ui.scope_id().with(("value", at));
    let field = Field { at, spec, id, small: false };
    let response = named(ui, desk, &field, row);
    with_note(desk, at, response);
    let pairs = spec.control() == Control::NumberPair || turns(spec);
    let columns = Columns::of(row.width(), pairs);
    if tall(ui, desk, at, spec, row.width()).is_some() {
        control(ui, desk, &field, row, columns);
        return;
    }
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let name = name_of(spec);
    let own = names.min(inside.width() / 2.0);
    let left = match (spec.control(), columns.width()) {
        (Control::NumberPair | Control::NumberField, Some(wide)) => inside.right() - wide,
        _ => inside.left() + own + tokens::SPACE_2,
    };
    let place = inside.with_min_x(left);
    control(ui, desk, &field, place.shrink2(vec2(0.0, 1.5)), columns);
    draw_name(ui, desk, inside.with_max_x(left - tokens::SPACE_2), &name);
}

fn turns(spec: &ParamSpec) -> bool {
    spec.unit == Unit::Degrees && spec.control() == Control::NumberField
}

/// A row of its own that is not a value of the project: its name to the left, on a lighter ground. Gives the room for
/// what stands to the right.
pub fn plain(ui: &Ui, row: Rect, name: &str) -> Rect {
    ui.painter().rect_filled(row, tokens::SQUARE, tokens::surface_raised());
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let name = text_in(ui.painter(), inside, Align2::LEFT_CENTER, name, Type::Label, tokens::TEXT_MUTED);
    inside.with_min_x(name.right() + tokens::SPACE_2)
}

/// What a value is called.
pub fn name_of(spec: &ParamSpec) -> String {
    app_labels::value(spec)
}
