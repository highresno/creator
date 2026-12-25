//! Files and comps carried over the timeline and the viewer. The timeline shows where they land, also while he holds
//! them over the picture.

use crate::timeline::Sight;
use app_commands::Landing;
use app_project::LayerId;
use app_time::Frame;
use app_ui_kit::paint::{ghost, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Pos2, Rect, Ui, carry, keys, vec2};

/// There is no comp yet: let go anywhere they become one, all from its first frame.
pub fn into_new_comp(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let things = carry::carried(ui.ctx()).map(|t| desk.app.for_new_comp(&t)).unwrap_or_default();
    if things.is_empty() || carry::over(ui, rect).is_none() {
        return;
    }
    ghost(ui.painter(), rect.shrink(tokens::SPACE_1));
    if carry::dropped_on(ui, rect).is_some() {
        let done = desk.app.new_comp_of(&things);
        desk.check(done);
    }
}

pub fn over_picture(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let Some(things) = carry::carried(ui.ctx()) else { return };
    let landings = desk.app.media_on_top(&things);
    if landings.is_empty() || carry::over(ui, rect).is_none() {
        return;
    }
    if carry::dropped_on(ui, rect).is_some() {
        let done = desk.app.land_media(&landings);
        desk.check(done);
    } else {
        desk.app.session.timeline.landings = landings;
    }
}

/// What it does where he holds it now.
enum Does {
    Land(Vec<Landing>),
    /// These show it from now on.
    Replace(Vec<LayerId>),
}

fn does(ui: &Ui, desk: &Desk, sight: &Sight, at: Pos2, things: &[app_project::Thing]) -> Does {
    if let Some(clip) = sight.clip_at(at).filter(|_| keys::replaces(ui.ctx())) {
        return Does::Replace(desk.app.takes_source(clip.layer.id, things));
    }
    let row = sight.number_at(at.y).unwrap_or(0);
    let from = Frame(sight.frame(at.x).round() as i64);
    Does::Land(if keys::in_steps(ui.ctx()) {
        desk.app.media_landings_snapped(things, row, from, sight.frames(tokens::SNAP))
    } else {
        desk.app.media_landings(things, row, from)
    })
}

/// Over the clips. Says whether the first clips of an empty comp were just put in.
pub fn over_clips(ui: &Ui, desk: &mut Desk, sight: &Sight) -> bool {
    let from_picture = std::mem::take(&mut desk.app.session.timeline.landings);
    draw(ui, desk, sight, &from_picture);
    let things = carry::carried(ui.ctx());
    let at = ui.ctx().pointer_latest_pos().filter(|at| sight.room.contains(*at));
    let Some((things, at)) = things.zip(at) else { return false };
    let does = does(ui, desk, sight, at, &things);
    let nothing = match &does {
        Does::Land(landings) => landings.is_empty(),
        Does::Replace(layers) => layers.is_empty(),
    };
    if nothing || carry::over(ui, sight.room).is_none() {
        return false;
    }
    let let_go = carry::dropped_on(ui, sight.room).is_some();
    match does {
        Does::Replace(layers) if let_go => {
            let done = desk.app.replace_source(&layers, &things);
            desk.check(done);
        }
        Does::Replace(layers) => {
            let clips = layers.iter().filter_map(|l| sight.clip(*l));
            clips.for_each(|c| ghost(ui.painter(), c.rect.expand(tokens::SPACE_1 / 2.0)));
        }
        Does::Land(landings) if let_go => {
            let first = sight.comp.layers().next().is_none();
            let done = desk.app.land_media(&landings);
            desk.check(done);
            return first;
        }
        Does::Land(landings) => draw(ui, desk, sight, &landings),
    }
    false
}

/// Their names on ghosts where they will be, and a line through all tracks where the first one starts.
fn draw(ui: &Ui, desk: &Desk, sight: &Sight, landings: &[Landing]) {
    let Some(first) = landings.iter().map(|l| l.span.start).min() else { return };
    for landing in landings {
        let Some(rect) = sight.place(landing.span, landing.row, None) else { continue };
        ghost(ui.painter(), rect);
        let name = app_labels::thing(desk.app.store.project(), landing.thing);
        let room = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        text_in(ui.painter(), room, Align2::LEFT_CENTER, &name, Type::Small, tokens::accent());
    }
    sight.landing_line(ui.painter(), first);
}
