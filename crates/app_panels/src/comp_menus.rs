//! Menus about comps that are asked for from several places: the one on a comp's tab, and the list of all comps.

use app_commands::ViewRequest;
use app_labels::text as label;
use app_project::{CompId, Thing};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, rename, tokens};

/// On a tab, and on the same comp in the path. The panel opens it with `id`, and the comp in front first.
pub fn tab(ctx: &Context, desk: &mut Desk, id: Id, comp: CompId) {
    menu::show(ctx, id, |m| {
        if m.row(&Row { words: &desk.name_of("comp.rename"), ..Row::default() }) == Pointed::Chosen {
            rename::start(ctx, desk, Thing::Comp(comp));
        }
        let (words, grey) = (desk.name_of("asset.save"), desk.app.is_locked_comp(comp));
        if m.row(&Row { words: &words, grey, ..Row::default() }) == Pointed::Chosen {
            desk.app.requests.push(ViewRequest::SaveAsset(Some(Thing::Comp(comp))));
        }
        m.line();
        for (command, words) in [
            ("comp.close", "menu.close"),
            ("comp.close_others", "menu.close_others"),
            ("comp.close_all", "menu.close_all"),
        ] {
            m.command_row(desk, command, &Row { words: label(words), ..Row::default() });
        }
    });
}

fn all() -> Id {
    Id::unique("all_comps")
}

/// By the pointer.
pub fn choose(ctx: &Context) {
    let at = ctx.pointer_latest_pos().unwrap_or(ctx.content_rect().center());
    menu::open(ctx, all(), at, tokens::PARENT_LIST);
}

/// After all panels.
pub fn show(ctx: &Context, desk: &mut Desk) {
    menu::searched(ctx, all(), |m, typed| {
        let project = desk.app.store.project();
        let all = project.comps().map(|c| (c.id, app_labels::thing(project, Thing::Comp(c.id))));
        let found = app_labels::find::fitting(all, typed);
        for (comp, name) in &found {
            let row = Row { words: name, current: Some(*comp) == desk.app.session.comp, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                desk.app.open_comp(*comp);
            }
        }
    });
}
