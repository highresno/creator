//! What is inside the mask of a Mask effect or the painting of a Paint effect, under the effect's own values: its parts, how each works on those below
//! it, the values of the picked one, and what the mask moves with. All who use the mask share this.

use super::{Properties, cutout, parts};
use app_commands::DrawnKind;
use app_project::schema::{ParamSpec, Unit};
use app_project::{Address, Family, ItemId, LayerId, Mask, MaskId, Thing};
use app_ui_kit::buttons::{Button, command_button, dropdown};
use app_ui_kit::fields::{self, Columns, Field};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::paint::{bottom_line, text, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Rect, Ui, Vec2, pos2, rename, rows, vec2};
use std::sync::Arc;

/// On a shape in the list, in groups. What takes it away comes last.
pub(super) const MENU: &[&[&str]] =
    &[&["shape.duplicate", "shape.move_up", "shape.move_down"], ON_SHAPES, &["shape.delete"]];

/// What is done to the outline of a shape, on a layer or in a mask.
pub(super) const ON_SHAPES: &[&str] =
    &["shape.trim", "shape.repeat", "shape.offset", "shape.to_path", "shape.close", "shape.reverse"];

/// How a shape works on those below it. Gives where it begins: the rest of the row picks the shape and drags it.
pub(super) fn mode(ui: &mut Ui, desk: &mut Desk, shape: ItemId, room: Rect) -> f32 {
    let at = Address::new(Thing::Item(shape), "combine");
    let project = desk.app.store.project();
    let (Some(spec), Some(now)) = (project.spec(&at), project.prop(&at).map(|p| p.base.clone())) else {
        return room.right();
    };
    let words = fields::choice_name(&spec, &now);
    let wide = width(ui.painter(), &words, Type::LabelStrong) + tokens::ICON + 2.0 * tokens::SPACE_1;
    let own = room.with_min_x((room.right() - wide).max(room.left()).min(room.right()));
    let id = ui.scope_id().with(("mode", shape));
    fields::control(ui, desk, &Field { at: &at, spec: &spec, id, small: true }, own, Columns { pair: None });
    own.left()
}

/// Which values of an effect are shown: its own, or how it uses its mask. The Mask effect has only the last.
pub(super) fn side_of(desk: &Desk, part: ItemId) -> impl Fn(&ParamSpec) -> bool + use<> {
    let at = Address::new(Thing::Item(part), DrawnKind::Mask.param());
    let has_mask = desk.app.store.project().spec(&at).is_some();
    let at_mask = desk.app.is_at_mask(part);
    move |spec| !has_mask || spec.key.starts_with(DrawnKind::Mask.param()) == at_mask
}

impl Properties {
    /// Gives the height it took.
    pub(super) fn mask_of(&mut self, ui: &mut Ui, desk: &mut Desk, effect: ItemId, place: Rect) -> f32 {
        let project = desk.app.store.project();
        let mask = project.item(effect).and_then(|item| {
            let kind = if desk.app.is_at_mask(effect) { DrawnKind::Mask } else { DrawnKind::Painting };
            project.mask(kind.used_by(project, item)?)
        });
        let Some(mask) = mask.map(Arc::clone) else { return 0.0 };
        let mut top = place.top();
        // What is only a cutout to him has its values above, and no list of one thing.
        let is_cutout = project.item(effect).is_some_and(|e| project.cutout_of(e).is_some());
        let shapes = if is_cutout { &[] } else { mask.items.of(Family::Shape) };
        if !is_cutout && !mask.paints {
            top += tokens::SPACE_2;
            title(
                ui,
                desk,
                mask.id,
                Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tokens::CONTROL_SMALL)),
            );
            top += tokens::CONTROL_SMALL;
        }
        if !shapes.is_empty() {
            let list = place.expand2(vec2(tokens::SPACE_2, 0.0));
            let rows: Vec<_> =
                (0..shapes.len()).map(|i| parts::row(list, top + tokens::CONTROL_SMALL * i as f32)).collect();
            self.family(ui, desk, Thing::Mask(mask.id), (Family::Shape, shapes), &rows);
            top += tokens::CONTROL_SMALL * shapes.len() as f32;
            bottom_line(ui.painter(), list.with_max_y(top), tokens::border());
            if let Some(shape) = desk.app.picked_shapes(Thing::Mask(mask.id)).last() {
                // Its mode is in the list.
                let wanted = |s: &ParamSpec| s.key != "combine";
                let owner = (Thing::Item(*shape), tokens::PART_ROW);
                top += rows::some(ui, desk, owner, place.with_min_y(top), wanted);
                let row = place.with_min_y(top).with_max_y(top + tokens::PART_ROW);
                top += cutout::state(ui, desk, *shape, row);
            }
        }
        let row = |top: f32| Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tokens::PART_ROW));
        if desk.app.holder() == Some(Thing::Mask(mask.id))
            && let Some(now) = desk.app.point_feather()
        {
            point_feather(ui, desk, now, row(top));
            top += tokens::PART_ROW;
        }
        top += tokens::SPACE_2;
        parent(ui, desk, &mask, row(top));
        top + tokens::PART_ROW - place.top()
    }
}

/// The name of a row. Gives the room to the right of it.
pub(super) fn label(ui: &Ui, row: Rect, key: &str) -> Rect {
    let inside = row.shrink2(vec2(tokens::SPACE_3, 1.5)).with_max_x(row.right() - tokens::SPACE_2);
    let words = app_labels::text(key);
    let name = text(ui.painter(), inside.left_center(), Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
    inside.with_min_x(name.right() + tokens::SPACE_2)
}

/// The name of the mask, and the button for one more brush in it.
fn title(ui: &mut Ui, desk: &mut Desk, mask: MaskId, row: Rect) {
    let plus = Rect::from_center_size(
        row.right_center() - vec2(tokens::SPACE_1 + tokens::CONTROL_TINY / 2.0, 0.0),
        Vec2::splat(tokens::CONTROL_TINY),
    );
    command_button(ui, desk, Button::new("plus_thin").color(tokens::TEXT_MUTED), "mask.brush", plus);
    let name = row.with_min_x(row.left() + tokens::SPACE_3).with_max_x(plus.left() - tokens::SPACE_1);
    rename::name(ui, desk, Thing::Mask(mask), name, Type::LabelStrong, tokens::TEXT);
}

fn point_feather(ui: &mut Ui, desk: &mut Desk, now: f64, row: Rect) {
    let room = label(ui, row, "param.point_feather");
    let spec = ParamSpec::number("point_feather", 0.0).at_least(0.0).unit(Unit::Pixels).feel(1.0, 5.0, 1);
    let spec = spec.not_keyable();
    let rect = room.with_min_x((room.right() - tokens::FIELD_WIDTH).max(room.left()));
    let id = ui.scope_id().with("point_feather");
    let ground = |hover: bool, plain: Color32| if hover { tokens::surface_overlay() } else { plain };
    let (_, change) = NumberBox { shown: now, spec: &spec, unit: "px", slider: false, ink: None, read: None }
        .show(ui, id, rect, ground);
    let dragging = desk.app.store.is_dragging();
    let start = id.with("start");
    let done = match change {
        Change::Nothing | Change::Code(_) => return,
        Change::Nonsense => {
            desk.say("message.not_a_number");
            return;
        }
        Change::Typed(to) => desk.app.set_point_feather(to),
        Change::Dragged(by) => {
            let start = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(start, || now));
            let done = desk.app.drag_point_feather(start + by);
            return desk.check(done);
        }
        Change::LetGo if dragging => desk.app.store.end_drag(),
        Change::Cancelled if dragging => desk.app.store.cancel_drag(),
        Change::LetGo | Change::Cancelled => Ok(()),
    };
    ui.ctx().data_mut(|d| d.remove::<f64>(start));
    desk.check(done);
}

/// What the mask or painting moves with. It stays where it is when he chooses another.
fn parent(ui: &mut Ui, desk: &mut Desk, mask: &Mask, row: Rect) {
    let room = label(ui, row, if mask.paints { "param.painting_parent" } else { "param.mask_parent" });
    let (mask, now) = (mask.id, mask.follows);
    let name = |desk: &Desk, layer: &Option<LayerId>| match layer {
        Some(layer) => app_labels::thing(desk.app.store.project(), Thing::Layer(*layer)),
        None => app_labels::text("value.points_at_nothing").to_owned(),
    };
    let words = name(desk, &now);
    let id = ui.scope_id().with(("mask_parent", mask));
    if dropdown(ui, id, room, &words).clicked() {
        menu::open_below(ui, id.with("list"), room);
    }
    menu::searched(ui.ctx(), id.with("list"), |m, typed| {
        let layers = desk.app.comp().map(|c| c.draw_order()).unwrap_or_default();
        let all = std::iter::once(None).chain(layers.iter().rev().map(|l| Some(l.id)));
        let found = app_labels::find::fitting(all.map(|l| (l, name(desk, &l))).collect::<Vec<_>>(), typed);
        for (layer, words) in &found {
            if m.row(&Row { words, current: *layer == now, to_the_right: true, ..Row::default() }) == Pointed::Chosen {
                let done = desk.app.set_mask_parent(mask, *layer);
                desk.check(done);
            }
        }
    });
}
