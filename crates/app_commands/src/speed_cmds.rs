//! The time of clips from search and menus: how fast, which way, and where it stands still. They work on the stretch
//! under the pointer in the row with the time, else on the one at the playhead.

use crate::needs::when;
use crate::speeds::OnTime;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use app_project::LayerId;

pub fn commands() -> Vec<Command> {
    let all = ActsOn::AllSelected;
    vec![
        Command::new("speed.show", Need::Check(has_timed), ActsOn::NotLayers, |app| {
            app.show_time();
            Ok(())
        }),
        Command::new("speed.type", Need::Check(has_stretch), ActsOn::NotLayers, |app| {
            if let Some((layer, stretch)) = app.held_stretch() {
                app.type_time(layer, OnTime::Speed(stretch));
            }
            Ok(())
        }),
        Command::new("speed.reverse", Need::Check(has_stretch), all, App::turn_time),
        Command::new("speed.freeze", Need::Check(may_freeze), all, App::freeze_time),
        Command::new("speed.normal", Need::Check(may_reset), all, App::reset_time),
        Command::new("speed.play", Need::Check(may_play), all, |app| app.turn_jump(false)),
        Command::new("speed.jump", Need::Check(may_jump), all, |app| app.turn_jump(true)),
        Command::new("speed.place", Need::Check(has_point), ActsOn::NotLayers, |app| {
            if let Some((layer, id)) = held_point(app) {
                app.type_time(layer, OnTime::Point(id));
            }
            Ok(())
        }),
        Command::new("speed.delete", Need::Check(may_delete), ActsOn::Picked("points"), App::delete_times),
    ]
}

impl App {
    /// Opens the row and has him type there. Only the panel knows where.
    fn type_time(&mut self, layer: LayerId, on: OnTime) {
        self.open_time(layer);
        self.requests.push(ViewRequest::TypeTime(layer, on));
    }
}

fn has_timed(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(!app.selected().is_empty(), "no_layer_selected")?;
    when(app.can_show_time(), "not_for_this_layer")
}

fn has_time(app: &App) -> Result<(), Reason> {
    if app.session.pointed.time.is_none() {
        Need::Targets.check(app)?;
    }
    when(app.held_time().is_some(), "not_for_this_layer")
}

fn has_stretch(app: &App) -> Result<(), Reason> {
    has_time(app)?;
    when(app.held_jump().is_some_and(|[is_jump, _]| !is_jump), "is_a_jump")
}

fn may_freeze(app: &App) -> Result<(), Reason> {
    has_time(app)?;
    when(app.can_freeze(), "playhead_outside")
}

fn may_reset(app: &App) -> Result<(), Reason> {
    has_time(app)?;
    when(app.has_other_time(), "already_so")
}

fn may_play(app: &App) -> Result<(), Reason> {
    has_time(app)?;
    when(app.held_jump().is_some_and(|[is_jump, _]| is_jump), "already_so")
}

fn may_jump(app: &App) -> Result<(), Reason> {
    has_time(app)?;
    let held = app.held_jump();
    when(held.is_some_and(|[is_jump, _]| !is_jump), "already_so")?;
    when(held.is_some_and(|[_, can]| can), "no_points_around")
}

/// The point under the pointer, else the only one that is picked.
fn held_point(app: &App) -> Option<(LayerId, u32)> {
    if let Some((layer, OnTime::Point(id))) = app.session.pointed.time {
        return Some((layer, id));
    }
    let picked = app.picked_times();
    let mut all = picked.iter().flat_map(|(layer, ids)| ids.iter().map(|id| (*layer, *id)));
    all.next().filter(|_| all.next().is_none())
}

fn has_point(app: &App) -> Result<(), Reason> {
    when(held_point(app).is_some(), "no_points_picked")
}

fn may_delete(app: &App) -> Result<(), Reason> {
    when(!app.times_to_delete().is_empty(), "no_points_picked")
}
