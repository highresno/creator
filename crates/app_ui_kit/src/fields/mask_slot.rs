//! The mask of an effect beside its name, as a small picture. A press on it shows the mask and not the effect, so a long
//! list of values never has a mask at its end (Magnus 2026-12-29). Empty, it is where he chooses one.

use super::thing::{of_mask, takes_carried, things};
use super::{Field, open_list, touched_with};
use crate::buttons::tip;
use crate::icons::{icon, of_command};
use crate::paint::{frame, width};
use crate::tokens::{self, Type};
use crate::{Desk, keys};
use app_commands::DrawnKind;
use app_project::{Address, ItemId, MaskId, Thing};
use egui::{Painter, Rect, Sense, Ui, Vec2, pos2};
use std::sync::Arc;

/// What a mask covers now: white where the effect is seen, black where not.
pub fn mask_picture(painter: &Painter, desk: &Desk, mask: MaskId, place: Rect) {
    painter.rect_filled(place, tokens::SQUARE, tokens::MASKED_OUT);
    if let Some(thumb) = desk.thumbs.mask(mask) {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(thumb.picture.id(), place, whole, tokens::AS_IT_IS);
    }
}

/// `false` = an effect of this kind has no mask, or is one.
pub fn mask_slot(ui: &mut Ui, desk: &mut Desk, effect: ItemId, rect: Rect) -> bool {
    let at = Address::new(Thing::Item(effect), DrawnKind::Mask.param());
    let project = Arc::clone(desk.app.store.project());
    let is_mask = project.item(effect).is_none_or(|item| item.kind.as_str() == DrawnKind::Mask.effect());
    let Some(spec) = project.spec(&at).filter(|_| !is_mask) else { return false };
    let id = ui.scope_id().with(("mask_slot", effect));
    let field = Field { at: &at, spec: &spec, id, small: true };
    let used = desk.app.mask_of(effect);
    let response = ui.interact(rect, id, Sense::click());
    let list = id.with("things");
    let words = if let Some(mask) = used {
        let place = Rect::from_center_size(rect.center(), Vec2::splat(tokens::MASK_PICTURE));
        mask_picture(ui.painter(), desk, mask, place);
        let edge = match (desk.app.is_at_mask(effect), response.hovered()) {
            (true, _) => tokens::accent(),
            (_, true) => tokens::TEXT_MUTED,
            _ => tokens::BORDER_CONTROL,
        };
        if desk.app.is_at_mask(effect) {
            frame(ui.painter(), place.expand(1.0), tokens::SQUARE, edge);
        }
        frame(ui.painter(), place, tokens::SQUARE, edge);
        app_labels::thing(desk.app.store.project(), Thing::Mask(mask))
    } else {
        let color = if response.hovered() { tokens::TEXT } else { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) };
        icon(ui.painter(), &of_command("mask.new"), rect.center(), tokens::ICON_SMALL, color);
        app_labels::text("param.mask").to_owned()
    };
    touched_with(ui, desk, &field, &response, None, |m, desk| {
        if let Some(mask) = used {
            of_mask(m, desk, &field, mask);
        }
    });
    takes_carried(ui, desk, &field, rect);
    let is_clicked = response.clicked();
    tip(response, &words, None);
    if is_clicked && used.is_some() {
        open(ui, desk, effect);
    } else if is_clicked {
        open_list(ui, desk, &at, list, Rect::from_min_size(rect.min, Vec2::new(tokens::MENU_MIN_WIDTH, rect.height())));
    }
    if things(ui, desk, &field, list, used.map(Thing::Mask)) && desk.app.mask_of(effect).is_some() {
        open(ui, desk, effect);
    }
    true
}

/// The same effect on every picked layer goes along, as when he picks the effect.
fn open(ui: &Ui, desk: &mut Desk, effect: ItemId) {
    let same = desk.app.same_part(effect);
    if keys::adds_to_pick(ui.ctx()) {
        desk.app.session.parts.extend(same.iter().copied());
        desk.app.session.at_mask.extend(same);
    } else {
        desk.app.pick_masks_of(same);
    }
}

/// Before the name of a mask that ends at `right`.
pub(super) fn before_name(ui: &Ui, desk: &Desk, mask: MaskId, words: &str, name: Rect) {
    let side = tokens::MASK_PICTURE;
    let right = name.right() - width(ui.painter(), words, Type::LabelStrong) - tokens::SPACE_2;
    let place = Rect::from_center_size(pos2(right - side / 2.0, name.center().y), Vec2::splat(side));
    if place.left() >= name.left() {
        mask_picture(ui.painter(), desk, mask, place);
        frame(ui.painter(), place, tokens::SQUARE, tokens::BORDER_CONTROL);
    }
}
