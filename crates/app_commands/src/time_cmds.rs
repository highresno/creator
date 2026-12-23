//! The playhead and playing.

use crate::needs::Reason;
use crate::{ActsOn, App, Command, Need};
use app_time::Frame;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("time.play", Need::Comp, ActsOn::NotLayers, |app| {
            app.session.playing = !app.session.playing;
            Ok(())
        }),
        Command::new("time.auto_key", Need::Always, ActsOn::NotLayers, |app| {
            app.session.auto_key = !app.session.auto_key;
            Ok(())
        }),
        go("time.prev_frame", |a| can_go(a, by::<-1>), by::<-1>),
        go("time.next_frame", |a| can_go(a, by::<1>), by::<1>),
        go("time.back_10", |a| can_go(a, by::<-10>), by::<-10>),
        go("time.forward_10", |a| can_go(a, by::<10>), by::<10>),
        go("time.start", |a| can_go(a, start), start),
        go("time.end", |a| can_go(a, end), end),
    ]
}

type Goal = fn(&App) -> Frame;

fn go(id: &'static str, need: fn(&App) -> Result<(), Reason>, goal: Goal) -> Command {
    Command::new(id, Need::Check(need), ActsOn::NotLayers, move |app| {
        app.go_to(goal(app));
        Ok(())
    })
}

fn can_go(app: &App, goal: Goal) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    if goal(app).max(Frame(0)) == app.session.frame { Err(Reason("already_there")) } else { Ok(()) }
}

fn by<const FRAMES: i64>(app: &App) -> Frame {
    app.session.frame + Frame(FRAMES)
}

fn start(app: &App) -> Frame {
    app.comp().map_or(Frame(0), |c| c.range.start)
}

/// The last frame that is there, not the first one after it.
fn end(app: &App) -> Frame {
    app.comp().map_or(Frame(0), |c| c.range.end - Frame(1))
}
