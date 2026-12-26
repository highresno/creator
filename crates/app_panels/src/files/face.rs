//! How a file looks: a picture of it when it has one, else the sign of what it is.

use crate::media::thumbs;
use app_browse::Item;
use app_commands::browse::Face;
use app_media::kind_of_ending;
use app_project::{EntryKind, MediaKind};
use app_ui_kit::{Desk, Painter, Rect, icons, tokens};

pub fn icon_of(item: &Item) -> &'static str {
    match kind_of(item) {
        _ if item.is_folder => "bin",
        Some(kind) => thumbs::kind_icon(kind),
        None => "file",
    }
}

fn kind_of(item: &Item) -> Option<EntryKind> {
    kind_of_ending(item.ending()).filter(|_| !item.is_folder).map(|kind| match kind {
        MediaKind::Video => EntryKind::Video,
        MediaKind::Image => EntryKind::Image,
        MediaKind::Audio => EntryKind::Audio,
    })
}

/// Of what is not in the media the colour is quiet.
pub fn kind_code(item: &Item) -> &'static str {
    kind_of(item).map_or("", EntryKind::code)
}

/// Fills `rect`. `is_large` = it is all he looks at, so a sound shows its waveform.
pub fn draw(
    painter: &Painter,
    desk: &Desk,
    item: &Item,
    face: &Face,
    rect: Rect,
    along: thumbs::Along,
    is_large: bool,
) {
    match face {
        Face::Known(entry) if is_large || entry.kind != EntryKind::Audio => {
            thumbs::picture(painter, desk, entry, rect, along);
        }
        _ => {
            painter.rect_filled(rect, tokens::SQUARE, tokens::surface_raised());
            let size = (rect.height() * 0.4).min(tokens::ICON_EMPTY);
            if !matches!(face, Face::Coming) {
                icons::icon(painter, icon_of(item), rect.center(), size, tokens::TEXT_MUTED);
            }
        }
    }
}
