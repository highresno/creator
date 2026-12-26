//! What is picked: a preview he can go through, and all that is known about it.

use super::{Assets, folder_path, kind_icon, named, picture};
use crate::beside::{line, path_line, quiet_icon, room};
use crate::play_through::PlayThrough;
use app_commands::assets::{AssetKind, Kept};
use app_commands::media::{bytes, when};
use app_labels::{of, text};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Desk, Rect, Ui, icons, paint, pos2, rename, scroll, tokens, vec2};
use std::sync::Arc;

const NAME: f32 = 30.0;

impl Assets {
    pub(super) fn details(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        match desk.app.picked_assets().as_slice() {
            [] => quiet_icon(ui, rect, "panel_assets", tokens::ICON),
            [one] => {
                let Some(kept) = desk.app.library.get(one).cloned() else { return };
                scroll::down(ui, "one", |ui| self.one(ui, desk, one, &kept));
            }
            several => {
                let kinds: Vec<AssetKind> =
                    several.iter().filter_map(|n| desk.app.library.get(n)).map(Kept::kind).collect();
                scroll::down(ui, "several", |ui| sum(ui, &kinds));
            }
        }
    }

    fn one(&mut self, ui: &mut Ui, desk: &mut Desk, number: &Arc<str>, kept: &Kept) {
        if self.previewed.as_ref() != Some(number) {
            (self.previewed, self.preview) = (Some(Arc::clone(number)), PlayThrough::default());
        }
        let comp = kept.comp();
        let time = comp.map(|c| (c.fps.seconds(c.range.end - c.range.start), c.fps));
        self.preview.show(ui, time, |ui, at, along| {
            picture::picture(ui.painter(), desk, number, kept, at, along);
        });
        let name = room(ui, NAME);
        let inside = name.shrink2(vec2(tokens::SPACE_3, 0.0)).with_max_y(name.bottom() - tokens::SPACE_1);
        let sign = pos2(inside.left() + tokens::ICON / 2.0, inside.center().y);
        icons::icon(ui.painter(), kind_icon(kept.kind()), sign, tokens::ICON, tokens::TEXT);
        let words = inside.with_min_x(inside.left() + tokens::ICON + tokens::SPACE_2);
        let typed =
            rename::word(ui, named(number).with("details"), &kept.name(), words, Type::MenuStrong, tokens::TEXT);
        if let Some(typed) = typed {
            let done = desk.app.rename_asset(number, &typed);
            desk.check(done);
        }

        let label = |code: &'static str| of("media_column", code);
        line(ui, label("kind"), of("asset_kind", kept.kind().code()), Type::Label);
        if let Some(comp) = comp {
            line(ui, label("size"), &comp.size.map(|n| n.to_string()).join(" \u{d7} "), Type::Number);
        }
        let version = kept.count_of(&kept.version()).map(|n| n.to_string()).unwrap_or_default();
        line(ui, text("assets.version"), &version, Type::Number);
        for (n, words) in picture::formats(kept).iter().enumerate() {
            line(ui, if n == 0 { text("assets.formats") } else { "" }, words, Type::Label);
        }
        line(ui, text("assets.fonts"), &kept.fonts().into_iter().collect::<Vec<_>>().join(", "), Type::Label);
        line(ui, text("assets.added"), &when(kept.about.added, app_commands::media::now()), Type::Label);
        let folder = kept.about.folder.as_ref().map(|f| folder_path(desk, f)).unwrap_or_default();
        line(ui, text("assets.folder"), &folder, Type::Label);
        let media: Vec<_> = kept.project.media().cloned().collect();
        if !media.is_empty() {
            let size = bytes(media.iter().map(|m| m.about.bytes).sum());
            let words = [media.len().to_string(), size].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>();
            line(ui, text("assets.files"), &words.join(" \u{b7} "), Type::Number);
        }
        for item in media {
            path_line(ui, "", &item.path);
        }
    }
}

/// Several at once: how many of each.
fn sum(ui: &mut Ui, all: &[AssetKind]) {
    let top = room(ui, 2.0 * tokens::SPACE_3 + tokens::ICON);
    let at = pos2(top.left() + tokens::SPACE_3, top.center().y);
    let number = paint::text(ui.painter(), at, Align2::LEFT_CENTER, all.len(), Type::Number, tokens::TEXT);
    let at = pos2(number.right() + tokens::SPACE_1, top.center().y);
    paint::text(ui.painter(), at, Align2::LEFT_CENTER, text("assets.items"), Type::Menu, tokens::TEXT);
    for kind in AssetKind::ALL {
        let count = all.iter().filter(|k| **k == kind).count();
        if count > 0 {
            line(ui, of("asset_kind", kind.code()), &count.to_string(), Type::Number);
        }
    }
}
