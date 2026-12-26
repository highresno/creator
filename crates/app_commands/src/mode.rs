//! The two ways of working on the same project: cutting and composing. A mode changes nothing in the project. It only says
//! what he sees from the start: which tracks are open, which rows of values and the colour of what is on.

use crate::needs::when;
use crate::timeline::Folded;
use crate::{ActsOn, App, Command, Need, Reason};
use serde::{Deserialize, Serialize};

/// A track with more layers than this stays closed in Composite until he opens it.
pub const OPEN_MOST: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Tracks are closed and keyframes are not shown, as in Premiere.
    Edit,
    /// Tracks are open: a row for each layer, as in After Effects.
    #[default]
    Composite,
}

impl Mode {
    pub const ALL: [Self; 2] = [Self::Edit, Self::Composite];

    pub fn other(self) -> Self {
        match self {
            Self::Edit => Self::Composite,
            Self::Composite => Self::Edit,
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            Self::Edit => "mode.edit",
            Self::Composite => "mode.composite",
        }
    }
}

pub fn commands() -> Vec<Command> {
    let to = |mode: Mode, need| {
        Command::new(mode.command(), Need::Check(need), ActsOn::NotLayers, move |app| {
            app.set_mode(mode);
            Ok(())
        })
    };
    vec![
        to(Mode::Edit, |a| when(a.mode() != Mode::Edit, "in_this_mode")),
        to(Mode::Composite, |a| when(a.mode() != Mode::Composite, "in_this_mode")),
    ]
}

/// For what has to do with the keyframes in the timeline: while he cuts he sees only those of a volume.
pub(crate) fn in_composite(app: &App) -> Result<(), Reason> {
    when(app.mode() == Mode::Composite, "only_in_composite")
}

impl App {
    pub fn mode(&self) -> Mode {
        self.session.mode
    }

    /// What he opened and closed in the timeline is as he left it in that mode. The picked
    /// layers stay picked, and time stands still.
    pub fn set_mode(&mut self, mode: Mode) {
        if self.session.mode != mode {
            self.session.mode = mode;
            let timeline = &mut self.session.timeline;
            let Folded { open, rows } = &mut timeline.away;
            std::mem::swap(&mut timeline.open, open);
            std::mem::swap(&mut timeline.rows, rows);
            // No key may do something to keyframes he no longer sees: other rows are open now.
            self.session.keys.clear();
            self.session.timeline.times.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use app_project::{LayerKind, Name, Place, Span};
    use app_time::Frame;

    #[test]
    fn each_mode_has_its_own_open_tracks_and_rows() {
        let (mut app, commands) = (App::default(), Registry::default());
        commands.run("layer.new_solid", &mut app).unwrap();
        commands.run("key.position", &mut app).unwrap();
        let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
        let add = |app: &mut App, n: i64| {
            let span = Span { start: Frame(1000 + n), end: Frame(1001 + n) };
            let done = app
                .store
                .edit("t", Place::default(), |e| e.add_layer(comp, track, span, LayerKind::Solid, Name::Source));
            done.unwrap();
        };
        (1..12).for_each(|n| add(&mut app, n));
        assert!(app.is_open(track), "twelve");
        add(&mut app, 12);
        assert!(!app.is_open(track), "too many to open by itself");
        app.open_tracks(&[track], true);
        commands.run("km.show_keyed", &mut app).unwrap();
        let steps = app.store.steps();
        assert!(commands.why_not("mode.composite", &app).is_some());
        commands.run("mode.edit", &mut app).unwrap();
        assert!(!app.is_open(track) && app.session.timeline.rows.is_empty());
        commands.run("mode.composite", &mut app).unwrap();
        assert!(app.is_open(track) && !app.session.timeline.rows.is_empty());
        for _ in 0..2 {
            app.open_tracks(&[track], false);
            commands.run("km.show_keyed", &mut app).unwrap();
        }
        assert!(app.is_open(track), "the row of the layer is there to stand under");
        assert_eq!(app.store.steps(), steps);
    }

    #[test]
    fn a_new_project_keeps_the_mode_and_an_ai_has_every_track_closed() {
        let (mut app, commands) = (App::default(), Registry::default());
        commands.run("layer.new_solid", &mut app).unwrap();
        let track = app.comp().unwrap().tracks[0].id;
        assert!(app.is_open(track));
        let mut hands = app.new_hands();
        app.with_hands(&mut hands, |app| {
            assert!(!app.is_open(track));
            assert!(app.mode() == Mode::Composite, "it works with keyframes whatever he does");
        });
        assert!(app.is_open(track));
        app.set_mode(Mode::Edit);
        app.take_project(app_project::Store::default());
        assert_eq!(app.mode(), Mode::Edit);
    }
}
