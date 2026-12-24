//! Lists that are asked for from several places: the parent and the label colour of the picked layers.

use app_project::Thing;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2, tokens};

fn parents() -> Id {
    Id::unique("parents")
}

fn labels() -> Id {
    Id::unique("labels")
}

fn by_the_pointer(ctx: &Context) -> Pos2 {
    ctx.pointer_latest_pos().unwrap_or(ctx.content_rect().center())
}

/// `None` = by the pointer.
pub fn parent(ctx: &Context, at: Option<Pos2>) {
    menu::open(ctx, parents(), at.unwrap_or_else(|| by_the_pointer(ctx)), tokens::PARENT_LIST);
}

pub fn label(ctx: &Context) {
    menu::open(ctx, labels(), by_the_pointer(ctx), tokens::MENU_MIN_WIDTH);
}

/// After all panels.
pub fn show(ctx: &Context, desk: &mut Desk) {
    menu::searched(ctx, parents(), |m, typed| {
        let project = desk.app.store.project();
        let now = desk.app.session.active.and_then(|l| project.layer(l)?.parent);
        let mut found: Vec<_> = desk.app.possible_parents().into_iter().map(Some).collect();
        found.insert(0, None);
        let name = |layer: &Option<_>| match layer {
            Some(layer) => app_labels::thing(project, Thing::Layer(*layer)),
            None => app_labels::text("layer.no_parent").to_owned(),
        };
        let mut found: Vec<_> = found.into_iter().map(|l| (l, name(&l))).collect();
        found.retain(|(_, name)| app_labels::find::fits(name, typed).is_some());
        found.sort_by_key(|(_, name)| std::cmp::Reverse(app_labels::find::fits(name, typed)));
        let mut chosen = None;
        for (layer, name) in &found {
            let row = Row { words: name, current: *layer == now, to_the_right: true, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                chosen = Some(*layer);
            }
        }
        if let Some(layer) = chosen {
            let done = desk.app.set_parent(layer);
            desk.check(done);
        }
    });
    menu::show(ctx, labels(), |m| {
        let project = desk.app.store.project();
        let now = desk.app.session.active.and_then(|l| project.layer(l)?.color.clone());
        if let Some(color) = m.labels(now.as_deref()) {
            let done = desk.app.set_label(color);
            desk.check(done);
        }
    });
}
