//! The small picture of an asset: what it looks like, or for what makes files the formats it makes.

use crate::media::thumbs::{self, Along};
use app_commands::assets::{AssetKind, Kept};
use app_time::Frame;
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Desk, Painter, Rect, icons, paint, pos2, tokens};
use std::sync::Arc;

pub fn kind_icon(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Comp => "command.media.comp",
        AssetKind::Effect => "panel_nodes",
        AssetKind::Group => "command.nodes.group",
        AssetKind::Workflow | AssetKind::Setup => "panel_render",
    }
}

/// `H.264 · 1920 × 1080`, one for each kind of file it makes.
pub fn formats(kept: &Kept) -> Vec<String> {
    let one = |(kind, size): (Arc<str>, Option<[u32; 2]>)| {
        let key = format!("enum.film_kind.{kind}");
        let kind = app_labels::text(&key);
        size.map_or_else(|| kind.to_owned(), |[w, h]| format!("{kind} \u{b7} {w} \u{d7} {h}"))
    };
    kept.films().into_iter().map(one).collect()
}

pub fn picture(painter: &Painter, desk: &Desk, number: &Arc<str>, kept: &Kept, rect: Rect, along: Along) {
    let painter = &painter.with_clip_rect(painter.clip_rect().intersect(rect));
    painter.rect_filled(rect, tokens::SQUARE, tokens::bg());
    let sign = || {
        let size = (rect.height() * 0.4).min(tokens::ICON_EMPTY);
        icons::icon(painter, kind_icon(kept.kind()), rect.center(), size, tokens::TEXT_MUTED);
    };
    if matches!(kept.kind(), AssetKind::Workflow | AssetKind::Setup) {
        let formats = formats(kept);
        if formats.is_empty() {
            return sign();
        }
        let mut at = rect.min + app_ui_kit::vec2(tokens::SPACE_3, tokens::SPACE_3);
        for words in formats {
            if at.y + tokens::BADGE > rect.bottom() - tokens::BADGE {
                break;
            }
            let row = Rect::from_min_max(at, pos2(rect.right() - tokens::SPACE_2, at.y + tokens::BADGE));
            paint::text_in(painter, row, Align2::LEFT_CENTER, &words, Type::Label, tokens::TEXT);
            at.y += tokens::BADGE + tokens::SPACE_1;
        }
        return;
    }
    if kept.comp().is_some() {
        paint::checker(painter, rect);
    }
    let frame = kept.comp().map_or(Frame(0), |comp| thumbs::frame_along(comp, along));
    match desk.thumbs.asset(number, frame) {
        Some(thumb) => thumbs::filling(painter, rect, thumb),
        None if kept.comp().is_none() => sign(),
        None => {}
    }
    thumbs::line(painter, rect, along);
}
