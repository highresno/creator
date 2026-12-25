//! The search field in the head. What stands in it is exactly what a smart bin saves.

use super::Media;
use super::menus::Which;
use app_commands::media::Offered;
use app_labels::media as words;
use app_project::{EntryKind, Filter};
use app_ui_kit::filter_field::{Did, FieldButton, Offer, Shown};
use app_ui_kit::{Desk, Rect, Ui};

const SAVE: &str = "media.save_smart_bin";

impl Media {
    /// He wants to type in the field.
    pub fn search_asked(&mut self) {
        self.field.ask();
    }

    pub(super) fn search(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let project = desk.app.store.project().clone();
        let rule = desk.app.session.media.rule.clone();
        let chips: Vec<String> = rule.filters.iter().map(|f| words::filter(&project, f)).collect();
        // Only while he is in the field: looking for all he may mean takes a moment in a large project.
        let offered = if self.field.is_open() { self.seen.offers(&desk.app) } else { Vec::new() };
        let offers: Vec<Offer> = offered
            .iter()
            .map(|(offered, count)| match offered {
                Offered::Words(old) => Offer { icon: "clock".into(), words: old.clone(), count: *count },
                Offered::Filter(f) => {
                    Offer { icon: icon_of(f).into(), words: words::filter(&project, f), count: *count }
                }
            })
            .collect();
        let of_smart = desk.app.searched_smart_bin().is_some();
        let (new, can_save) = (desk.app.is_search_new(), desk.why_not(SAVE).is_none());
        let say = |code: &'static str| app_labels::of("media", code);
        let save = FieldButton { icon: "bookmark", tip: say(if of_smart { "update_search" } else { "save_search" }) };
        let clear = FieldButton { icon: "close", tip: say(if of_smart { "revert_search" } else { "clear_search" }) };
        let buttons: Vec<_> = [(can_save, save), (new, clear)].into_iter().filter(|b| b.0).map(|b| b.1).collect();
        let shown = Shown {
            chips: &chips,
            offers: &offers,
            count: (!rule.is_empty()).then_some(self.seen.found.len()),
            buttons: &buttons,
        };
        let mut typed = rule.words.clone();
        let did = self.field.show(ui, room, &mut typed, app_labels::text("media.search"), &shown);
        let is_save = |n: usize| can_save && n == 0;
        match did {
            Did::Nothing => {}
            Did::Typed => desk.app.session.media.rule.words = typed,
            Did::TookChip(n) => _ = desk.app.session.media.rule.filters.remove(n),
            Did::ChoseOffer(n) => {
                if let Some((offered, _)) = offered.into_iter().nth(n) {
                    desk.app.take_offer(offered);
                }
            }
            Did::Pressed(n) if is_save(n) => desk.run(SAVE),
            Did::Menu(n, at) if is_save(n) => self.menus.open(ui.ctx(), Which::Save, at),
            Did::Pressed(_) | Did::Dropped => desk.app.clear_media_search(),
            Did::Menu(..) => {}
            Did::Kept => desk.app.session.media.view.remember_search(&typed),
        }
    }
}

fn icon_of(filter: &Filter) -> &'static str {
    match filter {
        Filter::Kind(EntryKind::Video) => "command.media.video",
        Filter::Kind(EntryKind::Image) => "command.media.image",
        Filter::Kind(EntryKind::Audio) => "command.media.audio",
        Filter::Kind(EntryKind::Comp) | Filter::Used(true) | Filter::Alpha => "command.media.comp",
        Filter::Resolution(_) | Filter::Upright => "command.media.grid",
        Filter::Rate(_) | Filter::LongerThan(_) | Filter::ShorterThan(_) | Filter::AddedWithin(_) => "clock",
        Filter::Used(false) => "media_place.unused",
        Filter::Favorite => "favorite",
        Filter::Missing => "warning",
        Filter::Label(_) => "label",
        Filter::Bin(_) => "bin",
        Filter::NoBin => "media_place.no_bin",
    }
}
