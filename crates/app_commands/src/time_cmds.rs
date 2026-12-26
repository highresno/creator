//! The playhead and playing.

use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need};
use app_project::{CompId, EditError, Span};
use app_time::Frame;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("time.play", Need::Comp, ActsOn::NotLayers, |app| {
            app.session.playing = !app.session.playing;
            if app.session.playing {
                app.session.played_from = app.session.comp.map(|c| (c, app.session.frame));
            }
            Ok(())
        }),
        Command::new("time.replay", Need::Check(can_replay), ActsOn::NotLayers, |app| {
            if let Some(from) = played_from(app) {
                app.go_to(from);
                app.session.playing = true;
            }
            Ok(())
        }),
        Command::new("time.auto_key", Need::Comp, ActsOn::NotLayers, |app| {
            app.session.auto_key = !app.session.auto_key;
            Ok(())
        }),
        go("time.prev_frame", |a| can_go(a, by::<-1>), by::<-1>),
        go("time.next_frame", |a| can_go(a, by::<1>), by::<1>),
        go("time.back_10", |a| can_go(a, by::<-10>), by::<-10>),
        go("time.forward_10", |a| can_go(a, by::<10>), by::<10>),
        go("time.start", |a| can_go(a, start), start),
        go("time.end", |a| can_go(a, end), end),
        go("time.prev_edge", |a| can_go(a, edge::<-1>), edge::<-1>),
        go("time.next_edge", |a| can_go(a, edge::<1>), edge::<1>),
        Command::new("time.set_start", Need::Check(|a| can_set(a, start_here)), ActsOn::NotLayers, |app| {
            set_range(app, "time.set_start", start_here)
        }),
        Command::new("time.set_end", Need::Check(|a| can_set(a, end_here)), ActsOn::NotLayers, |app| {
            set_range(app, "time.set_end", end_here)
        }),
    ]
}

/// Where he last began to play this comp.
fn played_from(app: &App) -> Option<Frame> {
    app.session.played_from.filter(|(comp, _)| Some(*comp) == app.session.comp).map(|(_, frame)| frame)
}

pub(crate) fn can_replay(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(played_from(app).is_some(), "not_played")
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

/// The nearest place on that side where a clip begins or ends, or where the comp starts. None = where he is.
fn edge<const WAY: i64>(app: &App) -> Frame {
    let now = app.session.frame;
    let Some(comp) = app.comp() else { return now };
    let clips = comp.layers().filter(|l| app.is_listed(l.id)).flat_map(|l| [l.span.start, l.span.end]);
    let there = clips.chain([comp.range.start]).filter(|f| *f >= Frame(0) && (*f - now).0 * WAY > 0);
    there.min_by_key(|f| (*f - now).0.abs()).unwrap_or(now)
}

/// The playhead stands on the first frame that is played.
fn start_here(app: &App) -> Option<Span> {
    Some(RangePart::Start.put(app.comp()?.range, app.session.frame))
}

/// The playhead stands on the last frame that is played.
fn end_here(app: &App) -> Option<Span> {
    Some(RangePart::End.put(app.comp()?.range, app.session.frame))
}

type Range = fn(&App) -> Option<Span>;

fn can_set(app: &App, wanted: Range) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(wanted(app) != app.comp().map(|c| c.range), "already_there")
}

fn write(app: &mut App, step: &'static str, comp: CompId, range: Span) -> Result<(), EditError> {
    app.store.edit(step, app.place(), |e| {
        e.comp(comp)?.range = range;
        Ok(())
    })
}

fn set_range(app: &mut App, step: &'static str, wanted: Range) -> Result<(), EditError> {
    let Some((comp, range)) = app.session.comp.zip(wanted(app)) else { return Ok(()) };
    write(app, step, comp, range)
}

/// Start, End and Length as he counts them: End is the last frame that is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangePart {
    Start,
    End,
    Length,
}

impl RangePart {
    pub const ALL: [Self; 3] = [Self::Start, Self::End, Self::Length];

    pub fn read(self, range: Span) -> Frame {
        match self {
            Self::Start => range.start,
            Self::End => range.end - Frame(1),
            Self::Length => range.end - range.start,
        }
    }

    /// The range with this part so long, never less than one frame.
    fn write(self, range: Span, to: Frame) -> Span {
        match self {
            Self::Start => Span { start: to.clamp(Frame(0), range.end - Frame(1)), ..range },
            Self::End => Span { end: to.max(range.start) + Frame(1), ..range },
            Self::Length => Span { end: range.start + to.max(Frame(1)), ..range },
        }
    }

    /// The same, but an end that is put past the other one takes that one along: the comp is as long as it was.
    fn put(self, range: Span, to: Frame) -> Span {
        let (to, long) = (to.max(Frame(0)), range.end - range.start);
        match self {
            Self::Start if to >= range.end => Span { start: to, end: to + long },
            Self::End if to < range.start => {
                let end = to + Frame(1);
                Span { start: (end - long).max(Frame(0)), end }
            }
            _ => self.write(range, to),
        }
    }

    fn step(self) -> &'static str {
        match self {
            Self::Start => "time.set_start",
            Self::End => "time.set_end",
            Self::Length => "step.comp_length",
        }
    }
}

impl App {
    pub fn set_range(&mut self, part: RangePart, to: Frame) -> Result<(), EditError> {
        let Some((id, range)) = self.comp().map(|c| (c.id, part.put(c.range, to))) else { return Ok(()) };
        write(self, part.step(), id, range)
    }

    /// The same while he drags. It is a step first when the drag ends.
    pub fn drag_range(&mut self, part: RangePart, to: Frame) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag(part.step(), self.place())?;
        }
        let Some(id) = self.session.comp else { return Ok(()) };
        self.store.drag(|e| {
            let range = e.project().comp(id).ok_or(EditError::Missing("the comp"))?.range;
            e.comp(id)?.range = part.write(range, to);
            Ok(())
        })
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    #[test]
    fn the_range_follows_the_playhead_and_never_falls_together() {
        let (mut app, registry) = (App::default(), Registry::default());
        registry.run("layer.new_solid", &mut app).unwrap();
        let range = |app: &App| app.comp().map(|c| (c.range.start.0, c.range.end.0)).unwrap();
        for (id, frame, wanted) in [
            ("time.set_start", 10, (10, 250)),
            ("time.set_end", 20, (10, 21)),
            ("time.set_start", 90, (90, 101)),
            ("time.set_end", 95, (90, 96)),
            // The start goes out of the way, as far as there is room.
            ("time.set_end", 50, (45, 51)),
            ("time.set_end", 2, (0, 3)),
            ("time.set_start", 20, (20, 23)),
        ] {
            app.go_to(Frame(frame));
            registry.run(id, &mut app).unwrap();
            assert_eq!(range(&app), wanted);
        }
        app.go_to(Frame(3));
        registry.run("time.next_edge", &mut app).unwrap();
        assert_eq!(app.session.frame, Frame(20), "where the comp starts");
        registry.run("time.next_edge", &mut app).unwrap();
        assert_eq!(app.session.frame, Frame(250), "where the clip ends");
        assert!(registry.why_not("time.next_edge", &app).is_some());
    }
}
