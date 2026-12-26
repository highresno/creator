//! The tools of the timeline, its rows of values, and moving what is picked in it.

use crate::keys::Panel;
use crate::mode::in_composite;
use crate::needs::{Reason, when};
use crate::timeline::TimelineTool;
use crate::view_cmds::ask;
use crate::{ActsOn, App, Command, Need, ViewRequest, room};
use app_project::EditError;
use app_time::Frame;

/// `tool.select` is not here: the viewer has a tool with that name too.
pub fn commands() -> Vec<Command> {
    let tools = TimelineTool::ALL.into_iter().filter(|t| *t != TimelineTool::Select);
    let mut out: Vec<_> = tools
        .map(|tool| {
            Command::new(tool.command(), Need::Comp, ActsOn::NotLayers, move |app| {
                app.session.timeline.tool = tool;
                Ok(())
            })
        })
        .collect();
    out.extend([
        ask("timeline.frame_all", Need::Comp, ViewRequest::FrameAll(Panel::Timeline)).in_panel(Panel::Timeline),
        ask("timeline.frame_selected", Need::Comp, ViewRequest::FrameSelected(Panel::Timeline))
            .in_panel(Panel::Timeline),
        ask("timeline.search_values", Need::Check(can_search), ViewRequest::SearchValues).in_panel(Panel::Timeline),
        ask("timeline.move", Need::Check(can_move), ViewRequest::MoveWithPointer).in_panel(Panel::Timeline),
        ask("km.duplicate_move", Need::Targets, ViewRequest::CopyWithPointer).in_panel(Panel::Timeline),
        Command::new("timeline.save_search", Need::Check(can_save), ActsOn::NotLayers, |app| {
            let search = app.search_of_open("");
            app.keep_search(search);
            Ok(())
        }),
        Command::new("km.show_keyed", Need::Check(can_show_keyed), ActsOn::NotLayers, |app| {
            app.show_keyed();
            Ok(())
        }),
        nudge("layer.nudge_left", -1, |a| can_nudge(a, -1)),
        nudge("layer.nudge_right", 1, |a| can_nudge(a, 1)),
        nudge("layer.nudge_left_10", -10, |a| can_nudge(a, -10)),
        nudge("layer.nudge_right_10", 10, |a| can_nudge(a, 10)),
    ]);
    out.extend(rows_of_one_value());
    out
}

/// The values with a key of their own in Composite, as in After Effects: alone, or beside what is open.
fn rows_of_one_value() -> impl Iterator<Item = Command> {
    let both = |param: &'static str, need: fn(&App) -> Result<(), Reason>| {
        [
            Command::looks(format!("timeline.show_{param}"), Need::Check(need), move |app| app.show_only(param)),
            Command::looks(format!("timeline.add_{param}"), Need::Check(need), move |app| app.show_also(param)),
        ]
        .map(|c| c.in_panel(Panel::Timeline))
    };
    let all = [
        both("position", |a| can_show(a, "position")),
        both("scale", |a| can_show(a, "scale")),
        both("rotation", |a| can_show(a, "rotation")),
        both("opacity", |a| can_show(a, "opacity")),
    ];
    all.into_iter().flatten()
}

fn can_show(app: &App, param: &str) -> Result<(), Reason> {
    in_composite(app)?;
    Need::Layers.check(app)?;
    when(!app.selected().is_empty(), "no_layer_selected")?;
    when(app.can_show_value(param), "not_for_this_layer")
}

fn can_move(app: &App) -> Result<(), Reason> {
    let other = !app.picked_markers().is_empty() || !app.picked_keys().is_empty();
    if other { Ok(()) } else { Need::Targets.check(app) }
}

fn can_search(app: &App) -> Result<(), Reason> {
    in_composite(app)?;
    Need::Layers.check(app)
}

fn can_save(app: &App) -> Result<(), Reason> {
    in_composite(app)?;
    Need::Layers.check(app)?;
    let search = app.search_of_open("");
    when(!search.wanted.is_empty(), "no_open_values")?;
    when(app.is_new_search(&search), "already_saved")
}

fn can_show_keyed(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(!app.selected().is_empty(), "no_layer_selected")?;
    // In Edit it opens the volume, and only that.
    when(app.can_show_keyed(), if app.has_keyed() { "only_in_composite" } else { "no_keyframes" })
}

/// Picked keyframes step in time; without any the picked clips do, as far as there is room.
fn nudge(id: &'static str, by: i64, need: fn(&App) -> Result<(), Reason>) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (place, join) = (app.place(), app.held_key);
        let keys = app.picked_keys();
        if !keys.is_empty() {
            return app.store.edit_joined("step.move_keys", place, join, |e| {
                crate::key_cmds::shift(e, &keys, |frame| frame + Frame(by))
            });
        }
        let (Some(shift), Some(comp)) = (room::step(app, by, 0), app.comp().cloned()) else { return Ok(()) };
        let clips = room::clips_of(&comp, &app.targets());
        let (open, frame) = (app.opened(), app.session.frame);
        app.store.edit_joined(id, place, join, |e| {
            room::put(e, comp.id, &clips, shift, &|t| room::stepped_on(&open, t), frame)
        })
    })
}

fn can_nudge(app: &App, by: i64) -> Result<(), Reason> {
    if !app.picked_keys().is_empty() {
        return Ok(());
    }
    Need::Targets.check(app)?;
    when(room::step(app, by, 0).is_some(), "no_room")
}

impl App {
    /// What a tool did, when he lets go: one step.
    pub fn cut_clips(&mut self, cut: crate::cuts::Cut, changes: &[crate::cuts::Becomes]) -> Result<(), EditError> {
        let open = self.opened();
        self.store.edit(cut.step(), self.place(), |e| crate::cuts::apply(e, changes, &open))
    }

    /// Cuts these clips at a frame, those that have it inside.
    pub fn razor(&mut self, layers: &[app_project::LayerId], frame: Frame) -> Result<(), EditError> {
        let Some(comp) = self.comp().cloned() else { return Ok(()) };
        let inside = |l: &&app_project::LayerId| {
            comp.layer(**l).is_some_and(|l| l.span.has_inside(frame) && self.can_pick(&comp, l))
        };
        let cut: Vec<_> = layers.iter().filter(inside).copied().collect();
        let made = self.split_clips(&cut, frame)?;
        self.solo_with(made);
        Ok(())
    }
}
