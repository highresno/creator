//! Every icon by code name, from `icons.txt`. A command has the icon with its own id.

use crate::tokens;
use app_project::{Family, Item, LayerKind, Name, Project, Value};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};
use kurbo::{Affine, BezPath, PathEl};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The icons are drawn on a square this large.
pub(crate) const BOX: f64 = 24.0;
pub(crate) const LINE: f32 = 1.5;

struct Part {
    points: Vec<Pos2>,
    closed: bool,
    filled: bool,
}

/// Draws it in the middle of `rect`, `size` large. A name that is not there draws nothing; the tests look for those.
pub fn icon(painter: &Painter, name: &str, center: Pos2, size: f32, color: Color32) {
    let Some(parts) = table().get(name) else { return };
    let (scale, corner) = (size / BOX as f32, center - egui::vec2(size, size) / 2.0);
    let stroke = Stroke::new(LINE * scale, color);
    for part in parts {
        let points: Vec<_> = part.points.iter().map(|p| corner + p.to_vec2() * scale).collect();
        painter.add(match (part.filled, part.closed) {
            (true, _) => Shape::convex_polygon(points, color, Stroke::NONE),
            (false, true) => Shape::closed_line(points, stroke),
            (false, false) => Shape::line(with_ends(points, stroke.width / 2.0), stroke),
        });
    }
}

/// The ends of a line are round in the drawing and flat on the screen, so it goes as much further as the round part.
fn with_ends(mut points: Vec<Pos2>, more: f32) -> Vec<Pos2> {
    let count = points.len();
    if count > 1 {
        let further = |end: Pos2, inside: Pos2| end + (end - inside).normalized() * more;
        let ends = [further(points[0], points[1]), further(points[count - 1], points[count - 2])];
        (points[0], points[count - 1]) = (ends[0], ends[1]);
    }
    points
}

/// In a square or a button.
pub fn icon_in(painter: &Painter, name: &str, rect: Rect, color: Color32) {
    icon(painter, name, rect.center(), tokens::ICON, color);
}

pub fn exists(name: &str) -> bool {
    table().contains_key(name)
}

/// The icon of a command. New effects without one of their own get the general one.
pub fn of_command(id: &str) -> String {
    icon_of(id).unwrap_or("sparkles").to_owned()
}

/// A kind of layer, as in Media.
pub fn of_layer(kind: &LayerKind) -> String {
    of_command(&format!("media.{}", kind.code()))
}

/// A shape has that of the tool that draws it, the others that of what they are to him.
pub fn of_item(project: &Project, family: Family, item: &Item) -> String {
    let (family, kind) = project.shown_as(family, item);
    let form =
        item.params.get("form").and_then(|p| if let Value::Choice(form) = &p.base { Some(&**form) } else { None });
    match (kind, form) {
        ("outline", Some("rectangle")) => of_command("tool.rect"),
        ("outline", Some("path")) => of_command("tool.pen"),
        ("outline", Some(form)) => of_command(&format!("tool.{form}")),
        ("gradient", _) if family == Family::Shape => of_command("mask.gradient"),
        ("cutout", _) if family == Family::Shape => of_command("tool.cutout"),
        ("spot", _) if family == Family::Shape => of_command("trace.spot"),
        ("strokes", _) if family == Family::Shape => {
            let is_eraser = matches!(&item.name, Some(Name::Numbered { kind, .. }) if &**kind == "eraser");
            of_command(if is_eraser { "paint.eraser" } else { "paint.brush" })
        }
        (kind, _) => of_part(family, kind),
    }
}

/// An effect, a shape, an animator, a node.
pub fn of_part(family: Family, kind: &str) -> String {
    match family {
        Family::Shape => of_command("effect.vshape"),
        Family::Animator => of_command("effect.text_animator"),
        Family::Effect => of_command(&format!("effect.{kind}")),
        Family::Node => match kind {
            "in" => of_command("nodes.add_inputs"),
            "out" => of_command("nodes.output"),
            "group" => of_command("nodes.group"),
            "repeat_in" | "repeat_out" => of_command("nodes.add_repeat"),
            _ => of_command(&format!("nodes.add_{kind}")),
        },
    }
}

/// Its own, else that of its family: a name in the list that ends with a dot or a line.
fn icon_of(id: &str) -> Option<&'static str> {
    let id = format!("command.{id}");
    if let Some((own, _)) = table().get_key_value(id.as_str()) {
        return Some(own);
    }
    let family = table().keys().filter(|k| k.ends_with(['.', '_']) && id.starts_with(**k));
    family.max_by_key(|k| k.len()).copied()
}

/// The parts of an icon, and which are filled, for a sign that is not drawn on the screen: the pointer.
pub(crate) fn paths(name: &str) -> Vec<(BezPath, bool)> {
    let line = LIST.lines().filter_map(|l| l.split_once('\t')).find(|(n, _)| *n == name);
    let parts = line.into_iter().flat_map(|(_, parts)| parts.split(" | ")).filter_map(|p| p.split_once(' '));
    parts.filter_map(|(how, path)| whole_path(how, path)).collect()
}

/// All of them as one.
pub(crate) fn outline(name: &str) -> BezPath {
    paths(name).into_iter().flat_map(|(path, _)| path).collect()
}

const LIST: &str = include_str!("icons.txt");

fn table() -> &'static BTreeMap<&'static str, Vec<Part>> {
    static TABLE: OnceLock<BTreeMap<&'static str, Vec<Part>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let lines = LIST.lines().filter(|l| !l.starts_with('#'));
        lines.filter_map(|l| l.split_once('\t')).map(|(name, parts)| (name, read(parts))).collect()
    })
}

fn read(parts: &str) -> Vec<Part> {
    parts.split(" | ").filter_map(|p| p.split_once(' ')).flat_map(|(how, path)| read_path(how, path)).collect()
}

/// A part as it is written, turned as it says, and whether it is filled.
fn whole_path(how: &str, path: &str) -> Option<(BezPath, bool)> {
    let mut path = BezPath::from_svg(path).ok()?;
    if let Some(turn) = how.split_once('@').and_then(|(_, t)| t.parse::<f64>().ok()) {
        path.apply_affine(Affine::rotate_about(turn.to_radians(), (BOX / 2.0, BOX / 2.0)));
    }
    Some((path, how.starts_with('F')))
}

fn read_path(how: &str, path: &str) -> Vec<Part> {
    let Some((path, filled)) = whole_path(how, path) else { return Vec::new() };
    let mut out: Vec<Part> = Vec::new();
    kurbo::flatten(path, 0.02, |element| match element {
        PathEl::MoveTo(p) => out.push(Part { points: vec![point(p)], closed: false, filled }),
        PathEl::ClosePath => {
            if let Some(part) = out.last_mut() {
                part.closed = true;
                if part.points.len() > 2 && part.points.first() == part.points.last() {
                    part.points.pop();
                }
            }
        }
        PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => {
            if let Some(part) = out.last_mut() {
                part.points.push(point(p));
            }
        }
    });
    out
}

fn point(p: kurbo::Point) -> Pos2 {
    egui::pos2(p.x as f32, p.y as f32)
}

#[cfg(test)]
mod tests {
    use super::table;
    use app_commands::Registry;

    #[test]
    fn every_icon_can_be_drawn() {
        for (name, parts) in table() {
            assert!(!parts.is_empty(), "{name} is empty");
            assert!(parts.iter().all(|p| p.points.len() > 1), "{name} has a part that is only a dot");
        }
    }

    #[test]
    fn every_command_has_an_icon() {
        let missing: Vec<_> = Registry::default()
            .iter()
            .filter(|c| c.listed && super::icon_of(&c.id).is_none())
            .map(|c| c.id.clone())
            .collect();
        assert!(missing.is_empty(), "add to icons.txt: {missing:?}");
    }
}
