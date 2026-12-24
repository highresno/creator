use super::Timeline;
use super::view::View;
use crate::thumb::thumb;
use app_project::{Comp, Layer, LayerKind, Track};
use app_time::Frame;
use app_ui_kit::buttons::Button;
use app_ui_kit::icons::icon;
use app_ui_kit::paint::{bottom_line, diamond, hairline, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Painter, PointerButton, Rect, Sense, Stroke, Ui, keys, pos2, vec2};
use std::collections::BTreeSet;

/// The heights of the rows in sight, from the lowest track up. There is no end upwards.
fn rows(view: &View, room: Rect) -> impl Iterator<Item = (usize, Rect)> + use<> {
    let (view, first) = (*view, view.track(room.height()).unwrap_or(0));
    (first..)
        .map(move |i| {
            let top = room.top() + view.top(i);
            (i, Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), top + view.row)))
        })
        .take_while(move |(_, r)| r.bottom() > room.top())
}

fn is_used(comp: &Comp, track: usize) -> Option<&Track> {
    comp.tracks.get(track).filter(|t| comp.layers().any(|l| l.track == t.id))
}

pub fn names(ui: &Ui, desk: &mut Desk, comp: &Comp, view: &View, room: Rect) {
    let picked: BTreeSet<_> = desk.app.selected().iter().map(|l| l.track).collect();
    for (i, rect) in rows(view, room) {
        let used = is_used(comp, i);
        let on = used.is_some_and(|t| picked.contains(&t.id));
        let line = if used.is_some() { tokens::border() } else { tokens::faded(tokens::border(), tokens::EMPTY_LINE) };
        let response = ui.interact(rect, ui.scope_id().with(("track", i)), Sense::click());
        if used.is_some() {
            let under = if on { tokens::surface_raised() } else { tokens::surface() };
            let ground = if on { tokens::mix(tokens::ACCENT, tokens::TRACK_SELECTED_FILL, under) } else { under };
            ui.painter().rect_filled(rect, tokens::SQUARE, ground);
        }
        bottom_line(ui.painter(), rect, line);
        if on {
            ui.painter().rect_filled(rect.with_max_x(rect.left() + 2.0), tokens::SQUARE, tokens::ACCENT);
        }
        let own = used.or(comp.tracks.get(i)).and_then(|t| t.name.as_ref()).map(|n| app_labels::name(n, None));
        let name = own.unwrap_or_else(|| format!("{}{}", app_labels::text("name.track"), i + 1));
        let words = rect.with_min_x(rect.left() + tokens::SPACE_2).with_max_x(rect.right() - 60.0);
        text_in(ui.painter(), words, Align2::LEFT_CENTER, &name, Type::Label, tokens::TEXT);
        let Some(track) = used else { continue };
        switches(ui, desk, track, rect);
        if response.clicked() {
            let layers = comp.layers().filter(|l| l.track == track.id && !comp.is_locked(l)).map(|l| l.id);
            let more = if keys::adds_to_pick(ui.ctx()) { desk.app.session.picked.clone() } else { BTreeSet::new() };
            desk.app.pick(layers.chain(more).collect::<Vec<_>>());
        }
    }
}

/// Hide and lock.
fn switches(ui: &Ui, desk: &mut Desk, track: &Track, rect: Rect) {
    let button =
        |right: f32| Rect::from_center_size(pos2(rect.right() - right, rect.center().y - 0.5), vec2(20.0, 20.0));
    let both = [
        ("hide", if track.muted { "eye_off" } else { "eye" }, track.muted, 43.0),
        ("lock", if track.locked { "locked" } else { "unlocked" }, track.locked, 19.0),
    ];
    for (what, sign, on, right) in both {
        let sign = Button::new(sign).on(on).icon_size(tokens::ICON_SMALL);
        if sign.show(ui, ui.scope_id().with((what, track.id)), button(right)).clicked() {
            let done = if what == "lock" { desk.app.lock_track(track.id) } else { desk.app.hide_track(track.id) };
            desk.check(done);
        }
    }
}

/// Time outside the comp is dark, without end.
pub fn outside_time(painter: &Painter, comp: &Comp, view: &View, room: Rect) {
    let x = |frame: Frame| (room.left() + view.x(frame.0 as f64)).clamp(room.left(), room.right());
    painter.rect_filled(room.with_max_x(x(comp.range.start)), tokens::SQUARE, tokens::DIM);
    painter.rect_filled(room.with_min_x(x(comp.range.end)), tokens::SQUARE, tokens::DIM);
}

impl Timeline {
    pub(super) fn clips(&mut self, ui: &mut Ui, desk: &mut Desk, comp: &Comp, room: Rect) {
        let ground = ui.interact(room, ui.scope_id().with("ground"), Sense::click());
        if ground.clicked() && !keys::adds_to_pick(ui.ctx()) {
            desk.app.pick([]);
        }
        for (i, rect) in rows(&self.view, room) {
            let used = is_used(comp, i).is_some();
            if used {
                ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface());
            }
            let line = if used { tokens::border() } else { tokens::faded(tokens::border(), tokens::EMPTY_LINE) };
            bottom_line(ui.painter(), rect, line);
        }
        let place = |layer: &Layer| comp.tracks.iter().position(|t| t.id == layer.track);
        for layer in comp.draw_order() {
            let Some(track) = place(layer) else { continue };
            let rect = self.view.clip(room, layer.span, track);
            if rect.intersects(room) {
                self.clip(ui, desk, comp, layer, rect);
            }
        }
        self.carry(ui, desk);
        outside_time(ui.painter(), comp, &self.view, room);
    }

    fn clip(&mut self, ui: &Ui, desk: &mut Desk, comp: &Comp, layer: &Layer, rect: Rect) {
        let locked = comp.is_locked(layer);
        let response = ui.interact(rect, ui.scope_id().with(layer.id), Sense::click_and_drag());
        let on = desk.app.session.picked.contains(&layer.id);
        let more = keys::adds_to_pick(ui.ctx());
        if response.clicked() || (response.drag_started_by(PointerButton::Primary) && !on) {
            desk.app.pick_one(Some(layer.id), more);
        }
        if response.drag_started_by(PointerButton::Primary) && !locked {
            self.carried = Some((desk.app.targets(), 0.0));
        }
        let painter = ui.painter().with_clip_rect(rect.expand(1.0).intersect(ui.clip_rect()));
        let muted = comp.is_muted(layer);
        let shade = |c| if muted { tokens::faded(c, tokens::DISABLED) } else { c };
        let ground = match (on, response.hovered()) {
            (true, _) => tokens::mix(tokens::ACCENT, tokens::CLIP_SELECTED_FILL, tokens::surface_raised()),
            (_, true) => tokens::surface_overlay(),
            _ => tokens::surface_raised(),
        };
        painter.rect_filled(rect, tokens::SQUARE, shade(ground));
        let active = desk.app.session.active == Some(layer.id);
        let edge = match (on, active) {
            (true, true) => Stroke::new(2.0, tokens::TEXT),
            (true, false) => Stroke::new(2.0, tokens::ACCENT),
            _ => hairline(tokens::BORDER_CONTROL),
        };
        painter.rect_stroke(
            rect,
            tokens::SQUARE,
            Stroke::new(edge.width, shade(edge.color)),
            app_ui_kit::StrokeKind::Inside,
        );
        contents(&painter, desk, layer, rect, self.view.row / tokens::TRACK, shade);
        self.keys(ui.painter(), desk, layer, rect);
    }

    /// Where a layer has keys, whatever they are for. Only to look at: open its rows to move them.
    fn keys(&self, painter: &Painter, desk: &Desk, layer: &Layer, rect: Rect) {
        let props = layer.param_sets().flat_map(|set| set.iter()).flat_map(|(_, prop)| &prop.keys);
        let frames: BTreeSet<Frame> = props.map(|k| k.frame).collect();
        let inside = |f: &&Frame| **f >= layer.span.start && **f <= layer.span.end;
        for frame in frames.iter().filter(inside) {
            let x = rect.left() + self.view.x(frame.0 as f64) - self.view.x(layer.span.start.0 as f64);
            let here = *frame == desk.app.session.frame;
            let fill = if here { tokens::faded(tokens::TEXT, 0.22) } else { tokens::faded(tokens::TEXT_MUTED, 0.45) };
            let edge = if here { hairline(tokens::TEXT) } else { Stroke::NONE };
            let size = if here { tokens::KEY_SIZE_SUM + 3.0 } else { tokens::KEY_SIZE_SUM };
            diamond(painter, pos2(x, rect.center().y), size, fill, edge);
        }
    }

    /// The picked clips follow the pointer, each on its own track, as far as there is room.
    fn carry(&mut self, ui: &Ui, desk: &mut Desk) {
        let Some((layers, far)) = &mut self.carried else { return };
        let (down, delta) = ui.input(|i| (i.pointer.primary_down(), i.pointer.delta().x));
        if keys::cancelled(ui.ctx()) || !down {
            self.carried = None;
            if desk.app.store.is_dragging() {
                let done = if down { desk.app.store.cancel_drag() } else { desk.app.store.end_drag() };
                desk.check(done);
            }
            return;
        }
        *far += delta;
        let by = Frame((f64::from(*far) / self.view.scale).round() as i64);
        let done = desk.app.drag_layers(layers, by);
        desk.check(done);
    }
}

fn contents(
    painter: &Painter,
    desk: &Desk,
    layer: &Layer,
    rect: Rect,
    size: f32,
    shade: impl Fn(app_ui_kit::Color32) -> app_ui_kit::Color32,
) {
    let middle = rect.center().y;
    let sign = format!("command.media.{}", layer.kind.code());
    icon(painter, &sign, pos2(rect.left() + 12.0, middle), tokens::ICON_SMALL, shade(tokens::TEXT_MUTED));
    let side = tokens::CONTROL * size;
    let small = Rect::from_min_size(pos2(rect.left() + 27.0, middle - side / 2.0), vec2(side, side));
    // Letters can not be read this small.
    let has_thumb = layer.kind != LayerKind::Text;
    if has_thumb {
        thumb(painter, desk, layer, small, false);
    }
    let left = if has_thumb { small.right() + tokens::SPACE_2 } else { small.left() };
    let words = rect.with_min_x(left).with_max_x(rect.right() - tokens::SPACE_1);
    let name = app_labels::name(&layer.name, None);
    text_in(painter, words, Align2::LEFT_CENTER, &name, Type::Small, shade(tokens::TEXT));
}
