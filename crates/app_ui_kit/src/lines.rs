//! What he has named himself in the lists of a graph: inputs, outputs, lines and sections. The same on a node, in the
//! list beside the canvas and in Properties.

use crate::fields::{self, Columns, Field};
use crate::icons::icon;
use crate::paint::text_in;
use crate::tokens::{self, Type};
use crate::{Desk, rename, rows};
use app_commands::nodes::Line;
use app_project::graph::Section;
use app_project::schema::ParamSpec;
use app_project::{Address, GraphId, ItemId, Thing};
use egui::{Align2, Color32, Id, Rect, Sense, Ui, vec2};

/// A name that he can change where it stands. Without a line it only stands there.
pub fn name(
    ui: &mut Ui,
    desk: &mut Desk,
    line: Option<&(GraphId, Line)>,
    words: &str,
    place: Rect,
    (look, color): (Type, Color32),
) {
    let Some((graph, line)) = line else {
        text_in(ui.painter(), place, Align2::LEFT_CENTER, words, look, color);
        return;
    };
    if let Some(typed) = rename::word(ui, id(*graph, line), words, place, look, color) {
        let done = desk.app.rename_line(*graph, line, &typed);
        desk.check(done);
    }
}

/// For `rename::start_word`.
pub fn id(graph: GraphId, line: &Line) -> Id {
    Id::unique(("a_line_of", graph, line))
}

/// The arrow of something that opens, and the room for its name.
pub fn arrow(ui: &Ui, inside: Rect, open: bool) -> Rect {
    let arrow = inside.left_center() + vec2(tokens::ICON_SMALL / 2.0, 0.0);
    let sign = if open { "chevron_down" } else { "chevron_right" };
    icon(ui.painter(), sign, arrow, tokens::ICON_CLOSE, tokens::TEXT_MUTED);
    inside.with_min_x(inside.left() + tokens::ICON_SMALL + tokens::SPACE_1)
}

/// The line of a section of `user`, a group or an effect: arrow, name, and its switch if it has one. True when he
/// wants it the other way round.
pub fn section(
    ui: &mut Ui,
    desk: &mut Desk,
    user: ItemId,
    (section, open, switch): (&Section, bool, Option<&ParamSpec>),
    row: Rect,
) -> bool {
    let id = ui.scope_id().with(("section", user, &section.key));
    let response = ui.interact(row, id, Sense::click());
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let mut words = arrow(ui, inside, open);
    if let Some(spec) = switch {
        let at = Address::new(Thing::Item(user), &spec.key);
        let field = Field { at: &at, spec, id: id.with("switch"), small: true };
        let place = inside.with_min_x(inside.right() - tokens::SWITCH[0]);
        fields::control(ui, desk, &field, place, Columns::of(row.width(), false));
        words.max.x = place.left() - tokens::SPACE_1;
    }
    let line = rows::graph_used(desk, user).map(|g| (g, Line::Section(section.key.clone())));
    name(ui, desk, line.as_ref(), &app_labels::name(&section.name, None), words, (Type::Small, tokens::TEXT));
    response.clicked()
}
