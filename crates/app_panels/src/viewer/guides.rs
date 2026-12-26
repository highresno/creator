//! Lines over the comp to compose by, and the menu that turns them on.

use super::lines::Line;
use super::stage::Stage;
use app_commands::{Guide, ViewSettings};
use app_geom::Point;
use app_project::schema::{ParamSpec, Unit};
use app_ui_kit::board;
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::paint::arc;
use app_ui_kit::{Desk, Id, Painter, Pos2, Rect, Ui, keys, menu_rows, pos2, tokens, vec2};

const SAFE_DASH: [f32; 2] = [6.0, 4.0];
/// A part of the shortest side.
const CROSS: f64 = 0.04;
/// After this many turns there is nothing left to see.
const TURNS: usize = 12;
/// At this zoom the dots are as in Nodes at 100 %: about where a whole comp in 4K is seen.
const DOTS_USUAL: f32 = 0.25;

fn menu_id() -> Id {
    Id::unique("composition_guides")
}

/// The button in the head. Lit when any guide is on.
pub fn button(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let on = !desk.app.session.view.guides.is_empty();
    let is_grey = desk.app.free_view().is_some();
    let color = if is_grey { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) } else { tokens::TEXT_MUTED };
    let response = Button::new("guides").on(on).color(color).show(ui, ui.scope_id().with("guides"), rect);
    let response = tip(response, app_labels::text("viewer.guides"), None);
    if response.clicked() && !is_grey {
        menu::open_under(ui.ctx(), menu_id(), rect);
    }
    menu::show(ui.ctx(), menu_id(), |m| {
        rows(m, desk, keys::in_steps(ui.ctx()));
        m.line();
        looks(m, desk);
    });
    if let Some(color) = menu_rows::color_change(ui.ctx(), color_id()) {
        desk.app.session.view.guide_color = Some(color);
    }
}

fn opacity() -> ParamSpec {
    ParamSpec::number("guide_opacity", 100.0).range(0.0, 100.0).unit(Unit::Percent).feel(0.5, 5.0, 0).not_keyable()
}

/// How much is seen of the guides, and in which colour.
fn looks(m: &mut Menu<'_>, desk: &mut Desk) {
    let now = (desk.app.session.view.guide_opacity * 100.0, 100.0);
    let words = app_labels::text("viewer.guide_opacity");
    let to = menu_rows::number(m, desk, menu_id().with("opacity"), words, &opacity(), now);
    desk.app.session.view.guide_opacity = to / 100.0;
    let usual = tokens::OVERLAY_LINE.to_srgba_unmultiplied().map(|n| f64::from(n) / 255.0);
    let color = desk.app.session.view.guide_color.unwrap_or([usual[0], usual[1], usual[2], 1.0]);
    if menu_rows::color(m, color_id(), app_labels::text("viewer.guide_color"), color) {
        desk.app.session.view.guide_color = None;
    }
}

fn color_id() -> Id {
    menu_id().with("color")
}

/// A click shows only that one, or none when it was the only one. With Ctrl it is added or taken away and the menu stays.
fn rows(m: &mut Menu<'_>, desk: &mut Desk, several: bool) {
    let on = desk.app.session.view.guides.clone();
    let row = Row { words: app_labels::text("guide.off"), current: on.is_empty(), ..Row::default() };
    if m.row(&row) == Pointed::Chosen {
        desk.app.session.view.guides.clear();
    }
    m.line();
    let mut frames = false;
    for guide in Guide::ALL {
        if matches!(guide, Guide::Frame(_)) && !std::mem::replace(&mut frames, true) {
            m.line();
        }
        let hint = app_labels::get(&format!("guide_hint.{}", guide.code())).map(|l| l.text.as_str());
        let name = format!("guide.{}", guide.code());
        let current = on.contains(&guide);
        let row = Row { words: app_labels::text(&name), key: hint, current, stays: several, ..Row::default() };
        if m.row(&row) == Pointed::Chosen {
            let guides = &mut desk.app.session.view.guides;
            if several {
                if !guides.remove(&guide) {
                    guides.insert(guide);
                }
            } else {
                guides.clear();
                guides.extend((on.len() != 1 || !current).then_some(guide));
            }
        }
    }
}

pub fn draw(painter: &Painter, stage: &Stage, view: &ViewSettings, size: [u32; 2]) {
    if view.guides.is_empty() {
        return;
    }
    let sheet = stage.sheet(size);
    let painter = painter.with_clip_rect(sheet.intersect(painter.clip_rect()));
    let seen = view.guide_opacity as f32;
    let color = view.guide_color.map_or(tokens::OVERLAY_LINE, tokens::picked);
    let look = Look { painter: &painter, stage, line: Line::new(1.0, tokens::faded(color, seen)), seen };
    let whole = size.map(f64::from);
    // The frames first: the lines lie on what they dim.
    let frames = |g: &&Guide| matches!(g, Guide::Frame(_));
    view.guides
        .iter()
        .filter(frames)
        .chain(view.guides.iter().filter(|g| !frames(g)))
        .for_each(|g| look.guide(*g, whole));
}

struct Look<'a> {
    painter: &'a Painter,
    stage: &'a Stage,
    line: Line,
    seen: f32,
}

impl Look<'_> {
    fn at(&self, point: Point) -> Pos2 {
        self.stage.sharp(self.stage.to_screen(point))
    }

    fn lines(&self, lines: &[[Point; 2]]) {
        lines.iter().for_each(|ends| self.line.open(self.painter, &ends.map(|p| self.at(p))));
    }

    fn guide(&self, guide: Guide, [w, h]: Point) {
        let boxes = guide.boxes([w, h]).into_iter().map(|size| self.frame(size, [w, h]));
        match guide {
            Guide::Thirds | Guide::Golden => {
                for k in guide.grid().into_iter().flatten() {
                    self.lines(&[[[w * k, 0.0], [w * k, h]], [[0.0, h * k], [w, h * k]]]);
                }
            }
            Guide::Diagonals => self.lines(&[[[0.0, 0.0], [w, h]], [[w, 0.0], [0.0, h]]]),
            Guide::Center => {
                let ([x, y], far) = ([w / 2.0, h / 2.0], w.min(h) * CROSS);
                self.lines(&[[[x - far, y], [x + far, y]], [[x, y - far], [x, y + far]]]);
            }
            Guide::Safe => {
                for rect in boxes {
                    self.line.dashed(self.painter, &super::lines::ring(&super::lines::box_points(rect)), SAFE_DASH);
                }
            }
            Guide::Spiral => {
                for [x, y, radius, from] in spiral([w, h]) {
                    let round =
                        arc(self.at([x, y]), (radius * self.stage.zoom) as f32, [from as f32, from as f32 + 90.0]);
                    self.line.open(self.painter, &round);
                }
            }
            Guide::Frame(_) => {
                for rect in boxes {
                    dim(self.painter, rect, self.seen);
                    self.line.closed(self.painter, &super::lines::box_points(rect));
                }
            }
        }
    }

    /// In the middle of the comp.
    fn frame(&self, [w, h]: Point, [whole_w, whole_h]: Point) -> Rect {
        let corner = [(whole_w - w) / 2.0, (whole_h - h) / 2.0];
        Rect::from_min_max(self.at(corner), self.at([corner[0] + w, corner[1] + h]))
    }
}

/// Everything but `rect`, as far as the painter may draw.
pub fn dim(painter: &Painter, rect: Rect, seen: f32) {
    let whole = painter.clip_rect();
    let beside = whole.with_min_y(rect.top()).with_max_y(rect.bottom());
    for part in [
        whole.with_max_y(rect.top()),
        whole.with_min_y(rect.bottom()),
        beside.with_max_x(rect.left()),
        beside.with_min_x(rect.right()),
    ] {
        if part.is_positive() {
            painter.rect_filled(part, tokens::SQUARE, tokens::faded(tokens::DIM, seen));
        }
    }
}

/// A quarter of a circle in each square cut from what is left: its centre, its radius and where it begins in degrees.
fn spiral([mut w, mut h]: Point) -> Vec<[f64; 4]> {
    let (mut x, mut y, mut out) = (0.0, 0.0, Vec::new());
    for turn in 0..TURNS {
        if w <= 1.0 || h <= 1.0 {
            break;
        }
        let side = if turn % 2 == 0 { h } else { w };
        out.push(match turn % 4 {
            0 => [x + side, y + side, side, 180.0],
            1 => [x, y + side, side, 270.0],
            2 => [x + w - side, y, side, 0.0],
            _ => [x + w, y + h - side, side, 90.0],
        });
        match turn % 4 {
            0 => (x, w) = (x + side, w - side),
            1 => (y, h) = (y + side, h - side),
            2 => w -= side,
            _ => h -= side,
        }
    }
    out
}

/// The edges of the pixels, clearer the larger they are.
pub fn pixels(painter: &Painter, stage: &Stage, sheet: Rect) {
    let large = stage.zoom as f32 * stage.pixels_per_point;
    let seen = ((large - 6.0) / 4.0).clamp(0.0, 1.0);
    let open = sheet.intersect(stage.body);
    if seen == 0.0 || !open.is_positive() {
        return;
    }
    let [from, to] = [open.min, open.max].map(|p| stage.to_comp(p));
    // A dark and a light one beside each other are seen on any picture.
    let thin = 1.0 / stage.pixels_per_point;
    let line = |a: Pos2, b: Pos2, aside: app_ui_kit::Vec2| {
        for (color, by) in tokens::PIXEL_EDGE.into_iter().zip([0.0, 1.0]) {
            let rect = Rect::from_min_max(a, b).translate(aside * by);
            painter.rect_filled(rect, tokens::SQUARE, tokens::faded(color, seen));
        }
    };
    let whole = |n: f32| (n * stage.pixels_per_point).round() / stage.pixels_per_point;
    for x in from[0].ceil() as i64..=to[0].floor() as i64 {
        let x = whole(stage.to_screen([x as f64, 0.0]).x);
        line(pos2(x, open.top()), pos2(x + thin, open.bottom()), vec2(thin, 0.0));
    }
    for y in from[1].ceil() as i64..=to[1].floor() as i64 {
        let y = whole(stage.to_screen([0.0, y as f64]).y);
        line(pos2(open.left(), y), pos2(open.right(), y + thin), vec2(0.0, thin));
    }
}

/// The board behind the comp, with the dots of Nodes. They lie still beside the comp when it is moved and zoomed.
pub fn dots(painter: &Painter, stage: &Stage) {
    board::dots(painter, stage.body, stage.corner, dots_apart(stage.zoom as f32));
}

/// As in Nodes, but he can go much nearer here, and then more dots come between them.
fn dots_apart(zoom: f32) -> f32 {
    let mut zoom = zoom / DOTS_USUAL;
    while zoom >= 2.0 {
        zoom /= 2.0;
    }
    board::dots_apart(app_commands::nodes::board::GRID as f32, zoom)
}

#[cfg(test)]
mod tests {
    use super::{dots_apart, spiral};
    use app_ui_kit::tokens;

    #[test]
    fn the_dots_are_never_dense_or_far_apart_and_those_that_stay_do_not_move() {
        let mut before: Option<f32> = None;
        for part in 0..=2000 {
            let zoom = 0.002 * 100_000_f32.powf(part as f32 / 2000.0);
            let step = dots_apart(zoom);
            assert!((tokens::DOTS_APART..=2.7 * tokens::DOTS_APART).contains(&step), "{step} at {zoom}");
            // On the comp the distance only doubles or halves.
            let on_comp = step / zoom;
            if let Some(was) = before {
                let times = (on_comp / was).log2();
                assert!((times - times.round()).abs() < 1e-3 && times.abs() < 1.5, "{times} at {zoom}");
            }
            before = Some(on_comp);
        }
    }

    #[test]
    fn the_spiral_goes_on_where_it_was() {
        let all = spiral([1618.0, 1000.0]);
        assert!(all.len() > 6);
        let end = |[x, y, r, from]: [f64; 4], more: f64| {
            let (sin, cos) = (from + more).to_radians().sin_cos();
            [x + r * cos, y + r * sin]
        };
        for pair in all.windows(2) {
            let ([x, y], [to_x, to_y]) = (end(pair[0], 90.0), end(pair[1], 0.0));
            assert!((x - to_x).hypot(y - to_y) < 1e-6, "{pair:?}");
        }
    }
}
