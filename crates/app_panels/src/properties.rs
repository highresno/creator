//! The values of the active layer: its head, the list of what it has, and the values of what is chosen there. With no
//! layer picked: the comp.

mod comp;
mod cutout;
mod head;
mod mask;
mod parts;

pub use parts::part_rows;

use crate::corner;
use app_project::schema::{GRAPH_EFFECT, ParamSpec, TRANSFORM};
use app_project::{CompId, Family, ItemId, Layer, LayerId, LayerKind, Thing};
use app_ui_kit::buttons::tip;
use app_ui_kit::paint::text_in;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Align2, Desk, Rect, Ui, UiBuilder, panel, pos2, rows, scroll, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The list of what the layer has: is it open, and how wide.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartList {
    pub open: bool,
    pub width: f32,
}

impl Default for PartList {
    fn default() -> Self {
        Self { open: true, width: LIST }
    }
}

impl PartList {
    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(self) -> Self {
        let width = if self.width.is_finite() { self.width.max(LIST_LEAST) } else { LIST };
        Self { width, ..self }
    }
}

#[derive(Default)]
pub struct Properties {
    pub list: PartList,
    /// Of the layer's own values, which are shown beside or instead of picked parts.
    shown: Vec<Section>,
    /// The text he was typing in when this was last drawn.
    typed: Option<LayerId>,
    /// The picked parts when this was last drawn. Others = something else has picked: the timeline, a new effect.
    known: BTreeSet<ItemId>,
    /// F was pressed: the lists move, until this is drawn.
    look: Option<Look>,
}

/// Where the lists are to be scrolled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Picked,
    Top,
}

/// The values of the layer itself come in one or two sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// What it is made of: the letters of a text.
    Own,
    /// What it says about the comp it shows.
    Exposed,
    Transform,
}

/// What a block of values is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Layer(Section),
    Part(ItemId),
}

const HEAD: f32 = 80.0;
const LIST: f32 = 168.0;
const LIST_LEAST: f32 = 96.0;
const VALUES_LEAST: f32 = 204.0;

impl Section {
    fn of(desk: &Desk, layer: &Layer) -> &'static [Self] {
        match &layer.kind {
            LayerKind::Comp { comp } if has_exposed(desk, *comp) => &[Self::Transform, Self::Exposed],
            LayerKind::Text => &[Self::Transform, Self::Own],
            LayerKind::Audio { .. } => &[Self::Own],
            _ => &[Self::Transform],
        }
    }

    fn name(self, kind: &LayerKind) -> &'static str {
        match (self, kind) {
            (Self::Transform, _) => app_labels::text("section.transform"),
            (Self::Exposed, _) => app_labels::text("section.exposed"),
            (Self::Own, LayerKind::Audio { .. }) => app_labels::text("name.audio"),
            (Self::Own, _) => app_labels::text("name.text"),
        }
    }

    fn holds(self, kind: &LayerKind, spec: &ParamSpec) -> bool {
        // The others have only one section.
        let is_own = !TRANSFORM.iter().any(|s| s.key == spec.key);
        match kind {
            LayerKind::Text => is_own == (self == Self::Own),
            LayerKind::Comp { .. } => spec.key.starts_with("input.") == (self == Self::Exposed),
            _ => true,
        }
    }
}

fn has_exposed(desk: &Desk, comp: CompId) -> bool {
    desk.app.store.project().comp(comp).is_some_and(|c| !c.inputs.is_empty())
}

impl Properties {
    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect) {
        let project = Arc::clone(desk.app.store.project());
        let Some(layer) = desk.app.session.active.and_then(|id| project.layer(id)) else {
            comp::settings(ui, desk, body);
            return;
        };
        let (top, rest) = body.split_top_bottom_at_y(body.top() + HEAD);
        head::show(ui, desk, layer, top);
        let shown = self.shown(desk, layer);
        let mut left = rest.left();
        // Where names and numbers would have no room beside it, it gives way.
        let has_list = self.list.open && rest.width() >= LIST_LEAST + VALUES_LEAST;
        if has_list {
            // In a narrow panel the list gives way, not the numbers. It is as wide as he left it when there is room again.
            let widest = (rest.width() - VALUES_LEAST).max(LIST_LEAST);
            let width = self.list.width.min(widest);
            let list = rest.with_max_x(rest.left() + width);
            panel::inside(ui, list, "list", |ui| self.parts(ui, desk, layer, list, &shown));
            let edge =
                Rect::from_min_max(pos2(list.right() - 2.0, rest.top()), pos2(list.right() + 3.0, rest.bottom()));
            app_ui_kit::paint::standing_line(ui.painter(), list.right(), rest.top(), rest.bottom(), tokens::border());
            let response = panel::divider(ui, ui.scope_id().with("list_edge"), edge, false);
            let pulled = panel::pulled(&response, width, 1.0);
            if pulled != width {
                self.list.width = pulled.clamp(LIST_LEAST, widest);
            }
            left = list.right() + tokens::HAIRLINE;
        }
        self.known.clone_from(&desk.app.session.parts);
        self.values(ui, desk, layer, rest.with_min_x(left), (&shown, has_list));
        self.look = None;
        solo(ui, desk, body);
    }

    /// F: to what is picked in the lists, or to the top of them when nothing is.
    pub fn look(&mut self, picked: bool) {
        self.look = Some(if picked { Look::Picked } else { Look::Top });
    }

    /// Moves the list that is being drawn to the first of these places, when he asked for it.
    fn bring_into_view(&self, ui: &Ui, start: f32, picked: Option<Rect>) {
        match (self.look, picked) {
            // Of one that is higher than the panel he sees the beginning.
            (Some(Look::Picked), Some(rect)) => {
                let is_high = rect.height() > ui.clip_rect().height();
                ui.scroll_to_rect(rect, is_high.then_some(Align::Min));
            }
            (Some(_), _) => {
                let top = Rect::from_min_size(pos2(ui.max_rect().left(), start), vec2(1.0, 1.0));
                ui.scroll_to_rect(top, Some(Align::Min));
            }
            (None, _) => {}
        }
    }

    /// N over this panel.
    pub fn toggle_list(&mut self) {
        self.list.open = !self.list.open;
    }

    /// Everything that has a block of values now, in the order of the list. Never nothing.
    fn shown(&mut self, desk: &Desk, layer: &Layer) -> Vec<Shown> {
        let sections = Section::of(desk, layer);
        if self.known != desk.app.session.parts && !desk.app.session.parts.is_empty() {
            self.shown.clear();
        }
        let typed = desk.app.typing().map(|t| t.layer);
        if typed.is_some() && typed != self.typed {
            // How the letters look is what he wants while he writes.
            self.shown = vec![Section::Own];
        }
        self.typed = typed;
        self.shown.retain(|s| sections.contains(s));
        let picked = |f: Family| {
            let all = layer.items.of(f).iter().map(|i| i.id).filter(|id| desk.app.session.parts.contains(id));
            all.collect::<Vec<_>>()
        };
        // Picked shapes are changed as one, so one block stands for all of them.
        let shape = picked(Family::Shape).last().copied();
        let mut parts: Vec<_> = shape.into_iter().collect();
        parts.extend(picked(Family::Animator));
        parts.extend(picked(Family::Effect));
        if parts.is_empty() && self.shown.is_empty() {
            self.shown = sections.last().copied().into_iter().collect();
        }
        let own = sections.iter().filter(|s| self.shown.contains(s)).map(|s| Shown::Layer(*s));
        own.chain(parts.into_iter().map(Shown::Part)).collect()
    }

    fn values(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        layer: &Layer,
        place: Rect,
        (shown, has_list): (&[Shown], bool),
    ) {
        let mut inner = ui.new_child(UiBuilder::new().max_rect(place).id_salt("values"));
        // What is alone needs no heading: the list says what it is.
        let headings = shown.len() > 1 || !has_list;
        scroll::down(&mut inner, "values", |ui| {
            let place = ui.max_rect().shrink2(vec2(tokens::SPACE_2, 0.0));
            let mut top = ui.cursor().top() + tokens::SPACE_2;
            let start = top;
            let mut picked = None;
            for (i, one) in shown.iter().enumerate() {
                if i > 0 {
                    top += tokens::SPACE_3;
                }
                let begins = top;
                if headings {
                    let row = place.with_min_y(top).with_max_y(top + tokens::CONTROL_SMALL);
                    heading(ui, desk, layer, *one, row);
                    top = row.bottom();
                }
                // What is off can still be changed, but it is seen that it does nothing.
                let is_off = matches!(one, Shown::Part(id) if layer.items.get(*id).is_some_and(|(_, i)| !i.enabled));
                let was = ui.opacity();
                if is_off {
                    ui.multiply_opacity(tokens::DISABLED);
                }
                let room = place.with_min_y(top);
                if let Shown::Part(id) = one
                    && let Some(item) = layer.items.of(Family::Effect).iter().find(|i| i.id == *id)
                    && item.kind.as_str() == GRAPH_EFFECT
                {
                    top += 2.0;
                    let row = room.with_min_y(top).with_max_y(top + tokens::CONTROL);
                    let graph = desk.app.store.project().graph_of(item);
                    crate::nodes::picker::show(ui, desk, row, graph, Some(*id));
                    top += tokens::CONTROL + tokens::SPACE_2;
                }
                let room = place.with_min_y(top);
                top += match one {
                    Shown::Part(id) => {
                        let first = cutout::values(ui, desk, *id, room);
                        let own = (Thing::Item(*id), tokens::PART_ROW);
                        let wanted = mask::side_of(desk, *id);
                        let high = first + rows::some(ui, desk, own, room.with_min_y(top + first), wanted);
                        high + self.mask_of(ui, desk, *id, room.with_min_y(top + high))
                    }
                    Shown::Layer(section) => {
                        let wanted = |s: &ParamSpec| section.holds(&layer.kind, s);
                        let high = if *section != Section::Transform { tokens::PART_ROW } else { tokens::TILE };
                        rows::some(ui, desk, (Thing::Layer(layer.id), high), room, wanted)
                    }
                };
                ui.set_opacity(was);
                if matches!(one, Shown::Part(_)) {
                    picked.get_or_insert(place.with_min_y(begins).with_max_y(top));
                }
            }
            self.bring_into_view(ui, start - tokens::SPACE_2, picked);
            let _ = ui.allocate_space(vec2(1.0, top - start + 3.0 * tokens::SPACE_2));
        });
    }
}

/// Some effects are looked at alone.
fn solo(ui: &Ui, desk: &mut Desk, body: Rect) {
    let count = desk.app.solo_parts().len();
    if count == 0 {
        return;
    }
    let (_, end) = corner::show(ui, body, &corner::solo_words(count), None, 0, 0);
    if tip(end, app_labels::text("effect_list.solo_end"), None).clicked() {
        desk.app.session.solo_parts.clear();
    }
}

fn heading(ui: &Ui, desk: &Desk, layer: &Layer, shown: Shown, row: Rect) {
    let words = match shown {
        Shown::Layer(section) => section.name(&layer.kind).to_owned(),
        Shown::Part(id) => app_labels::thing(desk.app.store.project(), Thing::Item(id)),
    };
    let place = row.with_max_y(row.bottom() - tokens::SPACE_1);
    text_in(ui.painter(), place, Align2::LEFT_CENTER, &words, Type::LabelStrong, tokens::TEXT);
}
