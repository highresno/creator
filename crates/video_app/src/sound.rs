//! Plays the open comp. What is heard decides the frame that is seen: the time is asked for, never counted.

use app_audio::{FileSounds, MixInput, Player, default_output};
use app_commands::{App, Notice};
use app_time::Frame;
use std::sync::Arc;
use std::time::Duration;

pub struct Sound {
    player: Player,
    /// What it plays, and the frame that was shown last.
    now: Option<(MixInput, Frame)>,
    /// The sound card has been complained about.
    told: bool,
}

impl Sound {
    pub fn new(files: Arc<FileSounds>) -> Self {
        Self { player: Player::new(files, default_output()), now: None, told: false }
    }

    /// Once for each frame, before anything is drawn. While it plays: how soon the next frame of the comp is due.
    pub fn run(&mut self, app: &mut App) -> Option<Duration> {
        let Some(input) = app.session.comp.filter(|_| app.session.playing).and_then(|c| input(app, c)) else {
            app.session.playing = false;
            if self.now.take().is_some() {
                self.player.stop();
            }
            return None;
        };
        let at = app.session.frame;
        match &mut self.now {
            // He has moved the playhead, or gone to another comp: from there on.
            Some((old, last)) if old.comp == input.comp && *last == at => {
                if !same(old, &input) {
                    self.player.change(input.clone());
                    *old = input;
                }
            }
            _ => {
                self.player.play(input.clone(), at);
                self.now = Some((input, at));
            }
        }
        if let (Some(frame), Some((_, last))) = (self.player.frame(), &mut self.now) {
            app.go_to(frame);
            *last = app.session.frame;
        }
        self.tell(app);
        self.player.next_in()
    }

    fn tell(&mut self, app: &mut App) {
        let fault = self.player.faults().output;
        if let (Some(why), false) = (&fault, self.told) {
            log::warn!("no sound: {}", why.0);
            app.notices.push(Notice::new("message.no_sound_card", ""));
        }
        self.told = fault.is_some();
    }
}

fn input(app: &App, comp: app_project::CompId) -> Option<MixInput> {
    let project = Arc::clone(app.store.project());
    project.comp(comp)?;
    Some(MixInput { project, expressions: app.expressions.clone(), comp, solo: app.solo_in_viewer().cloned() })
}

fn same(a: &MixInput, b: &MixInput) -> bool {
    Arc::ptr_eq(&a.project, &b.project) && a.solo == b.solo
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::Registry;
    use std::time::Instant;

    fn playing() -> (App, Sound) {
        let mut app = App::default();
        Registry::default().run("layer.new_solid", &mut app).unwrap();
        app.session.playing = true;
        (app, Sound::new(Arc::default()))
    }

    fn until(app: &mut App, sound: &mut Sound, there: impl Fn(&App) -> bool) {
        let began = Instant::now();
        while !there(app) {
            assert!(began.elapsed() < Duration::from_secs(5), "it does not get there");
            sound.run(app);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_playhead_goes_on_and_a_jump_goes_on_from_there() {
        let (mut app, mut sound) = playing();
        until(&mut app, &mut sound, |a| a.session.frame >= Frame(3));
        app.go_to(Frame(100));
        until(&mut app, &mut sound, |a| a.session.frame >= Frame(102));
        assert!(app.session.frame < Frame(125));
        app.session.playing = false;
        assert_eq!(sound.run(&mut app), None);
        let stopped = app.session.frame;
        sound.run(&mut app);
        assert_eq!(app.session.frame, stopped);
    }

    #[test]
    fn only_what_is_in_solo_is_heard() {
        let (mut app, _) = playing();
        let (comp, layer) = (app.session.comp.unwrap(), app.selected()[0].id);
        assert_eq!(input(&app, comp).unwrap().solo, None);
        app.session.timeline.solo.layers = [layer].into();
        assert_eq!(input(&app, comp).unwrap().solo, Some([layer].into()));
    }

    #[test]
    fn a_change_of_solo_or_of_the_project_is_heard_while_it_plays() {
        let (mut app, _) = playing();
        let (comp, layer) = (app.session.comp.unwrap(), app.selected()[0].id);
        let before = input(&app, comp).unwrap();
        assert!(same(&before, &input(&app, comp).unwrap()));
        app.session.timeline.solo.layers = [layer].into();
        assert!(!same(&before, &input(&app, comp).unwrap()));
        app.session.timeline.solo.layers.clear();
        Registry::default().run("layer.new_empty", &mut app).unwrap();
        assert!(!same(&before, &input(&app, comp).unwrap()));
    }

    #[test]
    fn it_starts_again_at_the_end() {
        let (mut app, mut sound) = playing();
        let end = app.comp().unwrap().range.end;
        app.go_to(end - Frame(2));
        until(&mut app, &mut sound, |a| a.session.frame < Frame(20));
    }

    #[test]
    fn without_a_comp_nothing_plays() {
        let (mut app, mut sound) = (App::default(), Sound::new(Arc::default()));
        app.session.playing = true;
        assert!(sound.run(&mut app).is_none() && !app.session.playing);
    }
}
