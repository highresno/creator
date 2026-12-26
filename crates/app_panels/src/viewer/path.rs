//! The comps he is inside, right under the ruler: the outermost to the left, the open one filled. Clicking one goes there
//! at the same moment. The line between two gives the other comps at that place, the arrow on the first the other ways in.

use crate::comp_menus;
use app_commands::{Route, Step};
use app_labels::text as label;
use app_project::Thing;
use app_ui_kit::buttons::tip;
use app_ui_kit::icons::icon;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{frame, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Desk, Id, Rect, Sense, Ui, UiBuilder, keys, pointer, pos2, rename, vec2};

#[derive(Default)]
pub struct Path {
    /// How far it is moved to the left, when it is longer than the viewer.
    moved: f32,
    longer: f32,
    row: Option<Rect>,
    /// The comp it was last moved into view for.
    seen: Option<app_project::CompId>,
}

/// What he chose: a way, and the place on it.
type Chosen = Option<(Route, usize)>;

impl Path {
    /// The wheel moves it sideways when it is longer than the viewer. `true` = the wheel is used up.
    pub fn wheel(&mut self, ui: &Ui) -> bool {
        let Some(row) = self.row.filter(|_| self.longer > 0.0 && keys::sideways(ui.ctx())) else { return false };
        let Some(pointer::Moved::Pan(by)) = pointer::moved(ui, row) else { return false };
        self.moved = (self.moved - by.x).clamp(0.0, self.longer);
        true
    }

    /// How much of the viewer it takes at the top.
    pub fn height(&self) -> f32 {
        self.row.map_or(0.0, |row| row.height())
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, open: Rect) {
        let route = desk.app.route();
        let deeper = route.last().map(|s| desk.app.comps_in(s.comp)).unwrap_or_default();
        self.row = None;
        if route.len() < 2 && deeper.is_empty() {
            return;
        }
        let row = open.with_max_y(open.top() + tokens::PATH_ROW);
        let ways = route.last().map(|s| desk.app.ways_to(s.comp)).unwrap_or_default();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(row).id_salt("path"));
        ui.shrink_clip_rect(row);
        let start = row.left() + tokens::PATH_INSET - self.moved;
        let (mut left, mut chosen, mut current) = (start, None, None);
        for (i, step) in route.iter().enumerate() {
            if i > 0 {
                chosen = chosen.or(line(&mut ui, desk, &route, i, left));
                left += tokens::PATH_LINE;
            }
            let arrow = i == 0 && ways.len() > 1;
            let wide = width(ui.painter(), &name(desk, *step), Type::LabelStrong) + 2.0 * tokens::PATH_TEXT;
            let wide = wide + if arrow { tokens::ICON_CLOSE } else { 0.0 };
            let rect = Rect::from_min_size(
                pos2(left, row.center().y - tokens::PILL / 2.0).round(),
                vec2(wide.round(), tokens::PILL),
            );
            chosen = chosen.or(pill(&mut ui, desk, &route, i, rect, arrow.then_some(&*ways)));
            if Some(step.comp) == desk.app.session.comp {
                current = Some(rect);
            }
            left = rect.right();
        }
        if !deeper.is_empty() {
            chosen = chosen.or(line(&mut ui, desk, &route, route.len(), left));
            left += tokens::PATH_LINE;
        }
        self.row = Some(row);
        self.longer = (left + tokens::PATH_INSET - start + tokens::PATH_INSET - row.width()).max(0.0);
        self.moved = self.moved.min(self.longer);
        self.bring_into_view(desk, row, current);
        if let Some((route, to)) = chosen {
            desk.app.go_along(route, to);
        }
    }

    fn bring_into_view(&mut self, desk: &Desk, row: Rect, current: Option<Rect>) {
        if self.seen == desk.app.session.comp {
            return;
        }
        self.seen = desk.app.session.comp;
        let Some(rect) = current else { return };
        if rect.left() < row.left() {
            self.moved -= row.left() - rect.left() + tokens::PATH_INSET;
        } else if rect.right() > row.right() {
            self.moved += rect.right() - row.right() + tokens::PATH_INSET;
        }
        self.moved = self.moved.clamp(0.0, self.longer);
    }
}

fn name(desk: &Desk, step: Step) -> String {
    app_labels::thing(desk.app.store.project(), Thing::Comp(step.comp))
}

fn pill(ui: &mut Ui, desk: &mut Desk, route: &Route, i: usize, rect: Rect, ways: Option<&[Route]>) -> Chosen {
    let step = *route.get(i)?;
    let id = ui.scope_id().with(("pill", i));
    let response = ui.interact(rect, id, Sense::click());
    let is_open = Some(step.comp) == desk.app.session.comp;
    let (fill, edge) =
        if is_open { (tokens::accent(), tokens::accent()) } else { (tokens::surface(), tokens::BORDER_CONTROL) };
    let color = match (is_open, ui.rect_contains_pointer(rect)) {
        (true, _) => tokens::on_accent(),
        (_, true) => tokens::TEXT,
        _ => tokens::TEXT_MUTED,
    };
    ui.painter().rect_filled(rect, tokens::RADIUS_PILL, fill);
    frame(ui.painter(), rect, tokens::RADIUS_PILL, edge);
    let words = rect.shrink2(vec2(tokens::PATH_TEXT, 0.0));
    let mut chosen = None;
    if let Some(ways) = ways {
        let arrow = rect.with_min_x(rect.right() - tokens::PATH_TEXT - tokens::ICON_CLOSE);
        let sign = arrow.left_center() + vec2(tokens::ICON_CLOSE / 2.0 + tokens::SPACE_1, 0.0);
        icon(ui.painter(), "chevron_down", sign, tokens::ICON_CLOSE, color);
        let id = id.with("ways");
        let button = tip(ui.interact(arrow, id, Sense::click()), label("path.other_ways"), None);
        if button.clicked() {
            menu::open_under(ui.ctx(), id, rect);
        }
        menu::show(ui.ctx(), id, |m| {
            for way in ways {
                let names: Vec<_> = way.iter().map(|s| name(desk, *s)).collect();
                let words = names.join(" / ");
                if m.row(&Row { words: &words, current: way == route, ..Row::default() }) == Pointed::Chosen {
                    let same = way.iter().position(|s| Some(s.comp) == desk.app.session.comp);
                    chosen = Some((way.clone(), same.unwrap_or(way.len() - 1)));
                }
            }
        });
    }
    let arrow = if ways.is_some() { tokens::ICON_CLOSE } else { 0.0 };
    let words = words.with_max_x(words.right() - arrow);
    rename::name(ui, desk, Thing::Comp(step.comp), words, Type::LabelStrong, color);
    if let Some(at) = keys::menu_wanted(&response) {
        desk.app.go_along(route.clone(), i);
        menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
    }
    comp_menus::tab(ui.ctx(), desk, id, step.comp);
    if response.clicked() && !is_open {
        chosen = Some((route.clone(), i));
    }
    chosen
}

/// Before place `i`: the comps that lie in the one before it.
fn line(ui: &mut Ui, desk: &mut Desk, route: &Route, i: usize, left: f32) -> Chosen {
    let middle = ui.max_rect().center().y;
    let rect = Rect::from_x_y_ranges(left..=left + tokens::PATH_LINE, middle - 11.0..=middle + 11.0);
    let id: Id = ui.scope_id().with(("line", i));
    let response = tip(ui.interact(rect, id, Sense::click()), label("path.same_place"), None);
    let hot = response.hovered() || menu::is_open(ui.ctx(), id);
    let (high, color) =
        if hot { (tokens::PATH_LINE_HOT, tokens::accent()) } else { (tokens::HAIRLINE, tokens::BORDER_CONTROL) };
    let thin = Rect::from_center_size(rect.center(), vec2(tokens::PATH_LINE, high));
    ui.painter().rect_filled(thin, tokens::SQUARE, color);
    if response.clicked() {
        menu::open_under(ui.ctx(), id, rect);
    }
    let mut chosen = None;
    menu::show(ui.ctx(), id, |m| {
        let Some(before) = i.checked_sub(1).and_then(|b| route.get(b)) else { return };
        let there = route.get(i).copied();
        for step in desk.app.comps_in(before.comp) {
            let current = there.is_some_and(|t| t.comp == step.comp);
            if m.row(&Row { words: &name(desk, step), current, ..Row::default() }) == Pointed::Chosen {
                // The one that is there already keeps what lies deeper.
                let mut way = route.clone();
                if !current {
                    way.truncate(i);
                    way.push(step);
                }
                chosen = Some((way, i));
            }
        }
    });
    chosen
}
