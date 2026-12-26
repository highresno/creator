//! That something is as the library has it, which version it is, and the button that takes a newer one in. The same in
//! Properties, in the timeline and in the head of Nodes.

use app_labels::{filled, text};
use app_project::Thing;
use app_ui_kit::buttons::{small_dropdown, tip, word_button};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::width;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Desk, Rect, Ui, pos2, vec2};

/// To the right in `room`. Gives where it begins; the right edge when there is nothing to say.
pub fn show(ui: &Ui, desk: &mut Desk, room: Rect, thing: Thing) -> f32 {
    let link = desk.app.store.project().asset_of(thing).filter(|l| l.linked).cloned();
    if !desk.app.is_locked_thing(thing) {
        return room.right();
    }
    let kept = link.as_ref().and_then(|l| desk.app.library.get(&l.number));
    let versions = link.as_ref().zip(kept).map(|(l, k)| (k.count_of(&l.version), k.count_of(&k.version())));
    let id = ui.scope_id().with(("linked", thing));
    let mut right = room.right();
    if desk.app.has_newer(thing) {
        let newest = versions.and_then(|(_, newest)| newest).unwrap_or(1);
        let words = filled("assets.update_to", &newest.to_string());
        let size = vec2(width(ui.painter(), &words, Type::LabelStrong) + 2.0 * tokens::SPACE_2, tokens::CONTROL_SMALL);
        let place = Rect::from_min_size(pos2(right - size.x, room.center().y - size.y / 2.0), size);
        if word_button(ui, id.with("update"), place, &words, true).clicked() {
            let done = desk.app.update_linked("asset.update", &[thing]);
            desk.check(done);
        }
        right = place.left() - tokens::SPACE_1;
    }
    let now = versions.and_then(|(now, _)| now).map(|n| format!(" \u{b7} {n}")).unwrap_or_default();
    let words = format!("{}{now}", text("assets.linked"));
    let shown = small_dropdown(ui, id, room.with_max_x(right), &words);
    let left = shown.rect.left();
    if tip(shown.clone(), text("nodes.is_linked"), None).clicked() {
        menu::open_under(ui.ctx(), id.with("menu"), shown.rect);
    }
    menu::show(ui.ctx(), id.with("menu"), |m| {
        let mut row = |id: &str, grey| {
            let (icon, words) = (format!("command.{id}"), desk.name_of(id));
            m.row(&Row { words: &words, icon: Some(&icon), grey, ..Row::default() }) == Pointed::Chosen
        };
        let own = row("asset.make_own", false);
        let edit = row("asset.edit", kept_number(desk, link.as_ref()).is_none());
        let all = row("asset.update_all", desk.app.outdated().is_empty());
        if own {
            let done = desk.app.make_own(thing);
            desk.check(done);
        } else if let Some(number) = kept_number(desk, link.as_ref()).filter(|_| edit) {
            let done = desk.app.edit_asset(&number);
            desk.check(done);
        } else if all {
            desk.run("asset.update_all");
        }
    });
    left - tokens::SPACE_2
}

fn kept_number(desk: &Desk, link: Option<&app_project::graph::AssetLink>) -> Option<std::sync::Arc<str>> {
    link.map(|l| std::sync::Arc::clone(&l.number)).filter(|n| desk.app.library.get(n).is_some())
}
