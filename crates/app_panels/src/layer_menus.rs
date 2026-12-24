//! Menus about layers that are asked for from several places: the one on a layer, the parent and the label colour.

use app_project::Thing;
use app_ui_kit::menu::{self, Label, Menu, Pointed, Row};
use app_ui_kit::picker::{self, Answer, Asked};
use app_ui_kit::{Context, Desk, Id, Pos2, Rect, Vec2, tokens};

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
        let done = match m.labels(now.as_deref()) {
            None => return,
            Some(Label::None) => desk.app.set_label(None),
            Some(Label::Of(code)) => desk.app.set_label(Some(code)),
            Some(Label::Own) => {
                own_label(ctx, now.as_deref());
                return;
            }
        };
        desk.check(done);
    });
    follow_own_label(ctx, desk);
}

fn own() -> Id {
    Id::unique("own_label")
}

/// Any colour as a label: from the ONE colour picker.
fn own_label(ctx: &Context, now: Option<&str>) {
    let start = now.and_then(tokens::label).unwrap_or(tokens::ACCENT);
    let [r, g, b, _] = start.to_array().map(|n| f64::from(n) / 255.0);
    let anchor = Rect::from_min_size(by_the_pointer(ctx), Vec2::ZERO);
    let title = app_labels::text("step.label");
    picker::open(ctx, &Asked { id: own(), title, anchor, color: [r, g, b, 1.0], alpha: false, bright: false });
}

fn follow_own_label(ctx: &Context, desk: &mut Desk) {
    while let Some(answer) = picker::answer(ctx, own()) {
        match answer {
            Answer::Going(color) => ctx.data_mut(|d| {
                d.insert_temp(own(), color);
            }),
            Answer::Dropped => ctx.data_mut(|d| d.remove::<[f64; 4]>(own())),
            Answer::Kept => {
                let Some(color) = ctx.data_mut(|d| d.remove_temp::<[f64; 4]>(own())) else { continue };
                let done = desk.app.set_label(Some(&picker::written(color)));
                desk.check(done);
            }
        }
    }
}

/// Groups of commands with a line between them. One that is not built yet is left out by `rows`.
const FIRST: &[&str] = &["layer.open_comp"];
const CLIPS: &[&str] =
    &["layer.duplicate", "layer.precompose", "layer.group_new", "layer.split", "layer.trim_start", "layer.trim_end"];
const LOOKS: &[&str] = &["key.clear", "layer.rename", "name.number", "layer.label_colour"];

/// The menu on a layer, the same in the viewer and in the timeline. `here` = what this
/// panel adds, first the command that shows the picked layers in it.
pub fn rows(m: &mut Menu<'_>, desk: &mut Desk, here: &[&str]) {
    let looks: Vec<_> = LOOKS.iter().copied().chain(here.iter().copied()).collect();
    let mut any = false;
    for group in [FIRST, CLIPS, &looks, &["layer.delete"]] {
        let built: Vec<_> = group.iter().filter(|id| desk.commands.get(id).is_some()).collect();
        if any && !built.is_empty() {
            m.line();
        }
        any |= !built.is_empty();
        for id in built {
            m.command_row(desk, id, &Row { danger: *id == "layer.delete", ..Row::default() });
        }
    }
}
