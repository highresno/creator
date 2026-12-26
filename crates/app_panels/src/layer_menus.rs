//! Menus about layers that are asked for from several places: the one on a layer, the parent, the mask, the painting and the label colour.

use crate::label_menu;
use app_commands::{App, DrawnKind};
use app_project::{EditError, Thing};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2, tokens};

fn parents() -> Id {
    Id::unique("parents")
}

fn labels() -> Id {
    Id::unique("labels")
}

fn all_drawn(kind: DrawnKind) -> Id {
    Id::unique(if kind == DrawnKind::Mask { "masks" } else { "paintings" })
}

pub(crate) fn by_the_pointer(ctx: &Context) -> Pos2 {
    ctx.pointer_latest_pos().unwrap_or(ctx.content_rect().center())
}

/// `None` = by the pointer.
pub fn parent(ctx: &Context, at: Option<Pos2>) {
    menu::open(ctx, parents(), at.unwrap_or_else(|| by_the_pointer(ctx)), tokens::PARENT_LIST);
}

pub fn label(ctx: &Context) {
    label_menu::open(ctx, labels());
}

/// The masks or the paintings of the comp, for the picked layers to share.
pub fn drawn(ctx: &Context, kind: DrawnKind) {
    menu::open(ctx, all_drawn(kind), by_the_pointer(ctx), tokens::PARENT_LIST);
}

fn show_drawn(ctx: &Context, desk: &mut Desk, kind: DrawnKind) {
    menu::searched(ctx, all_drawn(kind), |m, typed| {
        let project = desk.app.store.project();
        let all = desk.app.comp().into_iter().flat_map(|c| kind.all_in(project, c.id));
        let named = all.map(|k| (k.id, app_labels::thing(project, Thing::Mask(k.id))));
        let found = app_labels::find::fitting(named, typed);
        let users: Vec<_> = found.iter().map(|(k, _)| desk.app.mask_users(*k).to_string()).collect();
        let mut chosen = None;
        for ((mask, name), users) in found.iter().zip(&users) {
            if m.row(&Row { words: name, key: Some(users.as_str()), ..Row::default() }) == Pointed::Chosen {
                chosen = Some(*mask);
            }
        }
        if let Some(mask) = chosen {
            let done = desk.app.link_drawn(mask);
            desk.check(done);
        }
    });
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
        let found = app_labels::find::fitting(found.into_iter().map(|l| (l, name(&l))), typed);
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
    let project = desk.app.store.project();
    let now = desk.app.session.active.and_then(|l| project.layer(l)?.color.clone());
    label_menu::show(ctx, desk, labels(), now.as_deref(), |app, color| app.set_label(color));
    show_drawn(ctx, desk, DrawnKind::Mask);
    show_drawn(ctx, desk, DrawnKind::Painting);
    for of in [Colored::Markers, Colored::Tracks] {
        label_menu::follow(ctx, desk, of.id(), |app, color| of.set(app, color));
    }
}

/// What the colours in a menu of the timeline are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colored {
    Markers,
    Tracks,
}

impl Colored {
    fn id(self) -> Id {
        Id::unique(match self {
            Self::Markers => "marker_labels",
            Self::Tracks => "track_labels",
        })
    }

    fn set(self, app: &mut App, color: Option<&str>) -> Result<(), EditError> {
        match self {
            Self::Markers => {
                let picked: Vec<_> = app.picked_markers().iter().map(|m| m.id).collect();
                app.color_markers(&picked, color)
            }
            Self::Tracks => app.color_tracks(&app.picked_tracks(), color),
        }
    }
}

/// The rows of colours among others in a menu, for the picked markers or tracks.
pub fn colors(ctx: &Context, m: &mut Menu<'_>, desk: &mut Desk, of: Colored, now: Option<&str>) {
    label_menu::rows(ctx, m, desk, of.id(), now, |app, color| of.set(app, color));
}

/// Groups of commands with a line between them. One that is not built yet is left out by `rows`.
const FIRST: &[&str] = &["layer.open_comp"];
const CLIPS: &[&str] =
    &["layer.duplicate", "layer.precompose", "layer.group_new", "layer.split", "layer.trim_start", "layer.trim_end"];
const FADES: &[&str] = &["fade.in", "fade.out", "fade.cross", "fade.remove"];
const FILE: &[&str] = &["layer.expose_file", "layer.unexpose_file", "layer.push_exposed"];
const CAMERA_TRACK: &[&str] =
    &["survey.new", "survey.camera", "survey.solve", "survey.stop", "survey.to_keys", "survey.restore_points"];
const LIBRARY: &[&str] = &["asset.save", "asset.make_own", "asset.update", "asset.edit"];
const LOOKS: &[&str] = &["key.clear", "layer.rename", "name.number", "layer.label_colour"];

/// A row that would never work on what is picked is not there: only a comp can be opened, only a file exposed, only what is linked updated, and one name has no number.
fn belongs(desk: &Desk, id: &str) -> bool {
    match id {
        "layer.open_comp"
        | "layer.expose_file"
        | "layer.unexpose_file"
        | "layer.push_exposed"
        | "asset.make_own"
        | "asset.update"
        | "asset.edit"
        | "survey.new"
        | "survey.camera"
        | "survey.solve"
        | "survey.stop"
        | "survey.to_keys"
        | "survey.restore_points" => desk.why_not(id).is_none(),
        "speed.show" | "speed.type" | "speed.reverse" | "speed.freeze" | "speed.normal" => {
            !desk.app.timed().is_empty() && desk.why_not("speed.show").is_none()
        }
        "fade.remove" => desk.why_not(id).is_none(),
        "name.number" => desk.app.selected().len() > 1,
        _ => desk.commands.get(id).is_some(),
    }
}

/// What the rows of the timeline have buttons for, and the viewer does not.
pub const SWITCHES: &[&str] = &["km.mute", "layer.solo", "layer.three_d", "layer.parent"];
pub const PLACES: &[&str] =
    &["layer.center_anchor", "layer.reset_position", "layer.reset_scale", "layer.reset_rotation"];

/// The menu on a layer, the same in the viewer and in the timeline. `keys` = this panel shows keyframes now, or has none
/// to show. `here` = what this panel adds, first the command that shows the picked layers in it. `more` = groups only
/// this panel has.
pub fn rows(m: &mut Menu<'_>, desk: &mut Desk, keys: bool, here: &[&str], more: [&[&str]; 2]) {
    let looks: Vec<_> =
        LOOKS.iter().filter(|id| keys || **id != "key.clear").copied().chain(here.iter().copied()).collect();
    let mut any = false;
    for group in [FIRST, CLIPS, FADES, CAMERA_TRACK, FILE, LIBRARY, more[0], more[1], &looks, &["layer.delete"]] {
        let built: Vec<_> = group.iter().filter(|id| belongs(desk, id)).collect();
        if any && !built.is_empty() {
            m.line();
        }
        any |= !built.is_empty();
        for id in built {
            m.command_row(desk, id, &Row { danger: *id == "layer.delete", ..Row::default() });
        }
    }
}
