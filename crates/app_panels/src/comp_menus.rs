//! Menus about comps that are asked for from several places: the one on a comp's tab, and the list of all comps.

use app_labels::text as label;
use app_project::{CompId, Thing};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, rename, tokens};

/// On a tab, and on the same comp in the path. The panel opens it with `id`, and the comp in front first.
pub fn tab(ctx: &Context, desk: &mut Desk, id: Id, comp: CompId) {
    menu::show(ctx, id, |m| {
        if m.row(&Row { words: label("menu.rename"), ..Row::default() }) == Pointed::Chosen {
            rename::start(ctx, desk, Thing::Comp(comp));
        }
        m.line();
        for command in ["comp.close", "comp.close_others", "comp.close_all"] {
            m.command(desk, command);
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
        let mut found: Vec<_> =
            project.comps().map(|c| (c.id, app_labels::thing(project, Thing::Comp(c.id)))).collect();
        found.retain(|(_, name)| app_labels::find::fits(name, typed).is_some());
        found.sort_by_key(|(_, name)| std::cmp::Reverse(app_labels::find::fits(name, typed)));
        for (comp, name) in &found {
            let row = Row { words: name, current: Some(*comp) == desk.app.session.comp, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                desk.app.open_comp(*comp);
            }
        }
    });
}
