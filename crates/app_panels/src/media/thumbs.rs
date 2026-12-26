//! The small picture of a file or a comp, with its signs.

use app_commands::Entry;
use app_project::{Comp, EntryKind, Thing};
use app_time::Frame;
use app_ui_kit::small_pictures::{self, Seen};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Color32, Desk, Painter, Rect, Thumb, icons, paint, pos2, tokens, vec2, waveform};

/// How far through a film the pointer is, 0 to 1. `None` = its poster.
pub type Along = Option<f32>;

/// The picture alone, or what stands for one.
pub fn picture(painter: &Painter, desk: &Desk, entry: &Entry, rect: Rect, along: Along) {
    let painter = &painter.with_clip_rect(painter.clip_rect().intersect(rect));
    let see_through = entry.item.as_ref().map_or(entry.kind == EntryKind::Comp, |i| i.about.alpha);
    let sound = entry.kind == EntryKind::Audio;
    painter.rect_filled(rect, tokens::SQUARE, if sound { tokens::surface_raised() } else { tokens::bg() });
    if see_through {
        paint::checker(painter, rect);
    }
    let Some(item) = &entry.item else { return comp_picture(painter, desk, entry, rect, along) };
    let frame = along
        .map_or_else(|| small_pictures::poster(item), |t| small_pictures::at(item, f64::from(t) * item.facts.seconds));
    let tint = if entry.missing { small_pictures::faint() } else { tokens::AS_IT_IS };
    let seen = small_pictures::draw(painter, desk, item, frame, rect, tint);
    let wave = if sound && !entry.missing { desk.waves.file(painter.ctx(), &desk.app, item) } else { None };
    if let Some(wave) = wave {
        waveform::whole(painter, rect, &wave, item.facts.seconds, tokens::TEXT_MUTED);
    } else if matches!(seen, Seen::Nothing | Seen::Broken) && !entry.missing {
        let size = (rect.height() * 0.4).min(tokens::ICON_EMPTY);
        let (icon, color) = match seen {
            Seen::Broken => ("warning", tokens::DANGER),
            _ => (kind_icon(entry.kind), tokens::TEXT_MUTED),
        };
        icons::icon(painter, icon, rect.center(), size, color);
    }
    line(painter, rect, along);
}

/// Where in it the pointer is.
pub fn line(painter: &Painter, rect: Rect, along: Along) {
    if let Some(along) = along {
        let x = (rect.left() + along * rect.width()).floor();
        paint::standing_line(painter, x, rect.top(), rect.bottom(), tokens::accent());
    }
}

/// The frame of a comp there. Its middle when the pointer is nowhere, as for a clip that shows it.
pub fn frame_along(comp: &Comp, along: Along) -> Frame {
    let length = (comp.range.end - comp.range.start).0;
    let frame = (length as f64 * f64::from(along.unwrap_or(0.5))).floor() as i64;
    comp.range.start + Frame(frame.clamp(0, (length - 1).max(0)))
}

fn comp_picture(painter: &Painter, desk: &Desk, entry: &Entry, rect: Rect, along: Along) {
    let Thing::Comp(id) = entry.thing else { return };
    let Some(comp) = desk.app.store.project().comp(id) else { return };
    let frame = frame_along(comp, along);
    if let Some(thumb) = desk.thumbs.comp(id, frame) {
        filling(painter, rect, thumb);
    }
    line(painter, rect, along);
}

/// He can go through it with the pointer.
pub fn has_time(entry: &Entry) -> bool {
    entry.seconds > 0.0 && !entry.missing
}

pub fn kind_icon(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Video => "command.media.video",
        EntryKind::Image => "command.media.image",
        EntryKind::Audio => "command.media.audio",
        EntryKind::Comp => "command.media.comp",
    }
}

pub fn missing_sign(painter: &Painter, rect: Rect) {
    let words = app_labels::text("media_place.missing");
    let wide = tokens::ICON + tokens::SPACE_1 + paint::width(painter, words, Type::LabelStrong);
    let left = rect.center().x - wide / 2.0;
    let sign = pos2(left + tokens::ICON / 2.0, rect.center().y);
    icons::icon(painter, "warning", sign, tokens::ICON, tokens::DANGER);
    let at = pos2(left + tokens::ICON + tokens::SPACE_1, rect.center().y);
    paint::text(painter, at, Align2::LEFT_CENTER, words, Type::LabelStrong, tokens::DANGER);
}

/// The signs in the corners: what it is, how long, whether it is a favourite.
pub fn badges(painter: &Painter, entry: &Entry, rect: Rect, time: &str) {
    sign(painter, rect, Align2::LEFT_BOTTOM, kind_icon(entry.kind));
    if entry.filing.favorite {
        sign(painter, rect, Align2::RIGHT_TOP, "favorite");
    }
    words(painter, rect, Align2::RIGHT_BOTTOM, time);
}

/// A sign in a corner of a small picture.
pub fn sign(painter: &Painter, rect: Rect, corner: Align2, icon: &str) {
    let at = corner.align_size_within_rect(vec2(tokens::BADGE, tokens::BADGE), rect.shrink(tokens::SPACE_1));
    painter.rect_filled(at, tokens::RADIUS_SMALL, tokens::HALO);
    icons::icon(painter, icon, at.center(), tokens::ICON_CLOSE, tokens::TEXT);
}

/// A few small words there. Nothing to say = nothing drawn.
pub fn words(painter: &Painter, rect: Rect, corner: Align2, words: &str) {
    if !words.is_empty() {
        let wide = paint::width(painter, words, Type::NumberSmall) + 2.0 * tokens::SPACE_1;
        let at = corner.align_size_within_rect(vec2(wide, tokens::BADGE), rect.shrink(tokens::SPACE_1));
        painter.rect_filled(at, tokens::RADIUS_SMALL, tokens::HALO);
        paint::text(painter, at.center(), Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::TEXT);
    }
}

/// A finished small picture, filling its room.
pub fn filling(painter: &Painter, rect: Rect, thumb: &Thumb) {
    let part = small_pictures::covering(thumb.picture.resolution_vec2(), rect.size());
    painter.image(thumb.picture.id(), rect, part, tokens::AS_IT_IS);
}

/// The square of a label colour, and the room it takes.
pub fn label(painter: &Painter, entry: &Entry, center: app_ui_kit::Pos2) -> f32 {
    let color: Option<Color32> = entry.filing.label.as_deref().and_then(tokens::label);
    color.map_or(0.0, |color| {
        let size = vec2(tokens::LABEL_SWATCH, tokens::LABEL_SWATCH);
        painter.rect_filled(Rect::from_center_size(center, size), tokens::RADIUS_SMALL, color);
        tokens::LABEL_SWATCH + tokens::SPACE_1
    })
}
