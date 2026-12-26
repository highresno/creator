//! More than one can work in the app: he himself, and an AI he has asked. Each has their own comp, playhead, picked layers
//! and clipboard, so nothing he looks at moves while an AI works.

use crate::copied_effects::CopiedEffects;
use crate::copied_keys::CopiedKeys;
use crate::keys::Panel;
use crate::timeline::{CopiedClips, Timeline};
use crate::{App, FileRequest, Notice, Session, Shelf, ViewRequest};
use app_project::Project;
use std::sync::Arc;

/// All in [`App`] that belongs to the one who works there, and not to the project or to how the app is set.
#[derive(Default)]
pub struct Hands {
    pub session: Session,
    /// What would have been shown on his screen.
    pub requests: Vec<ViewRequest>,
    pub file_requests: Vec<FileRequest>,
    pub notices: Vec<Notice>,
    pub panel: Option<Panel>,
    pub shelf: Shelf,
    pub typed_number: Option<f64>,
    held_key: Option<u64>,
    tried: Option<Arc<Project>>,
    copied_clips: Option<CopiedClips>,
    copied_keys: Option<CopiedKeys>,
    copied_effects: Option<CopiedEffects>,
}

impl App {
    /// New hands in the comp he is in, on the frame he is on and with the same picked, but with nothing under way.
    pub fn new_hands(&self) -> Hands {
        let his = &self.session;
        let session = Session {
            comp: his.comp,
            frame: his.frame,
            picked: his.picked.clone(),
            active: his.active,
            parts: his.parts.clone(),
            keys: his.keys.clone(),
            // Tracks are closed there: nothing comes to lie over anything else without him seeing it.
            timeline: Timeline { stay_closed: true, ..Timeline::default() },
            ..Session::default()
        };
        Hands { session, shelf: self.shelf.clone(), ..Hands::default() }
    }

    /// Everything done in `work` is done by these hands. His own are as they were afterwards.
    pub fn with_hands<T>(&mut self, hands: &mut Hands, work: impl FnOnce(&mut Self) -> T) -> T {
        self.swap_hands(hands);
        let done = work(self);
        // The clipboard of the computer is his alone.
        self.copied_names = None;
        self.swap_hands(hands);
        done
    }

    fn swap_hands(&mut self, hands: &mut Hands) {
        use std::mem::swap;
        swap(&mut self.session, &mut hands.session);
        swap(&mut self.requests, &mut hands.requests);
        swap(&mut self.file_requests, &mut hands.file_requests);
        swap(&mut self.notices, &mut hands.notices);
        swap(&mut self.panel, &mut hands.panel);
        swap(&mut self.shelf, &mut hands.shelf);
        swap(&mut self.typed_number, &mut hands.typed_number);
        swap(&mut self.held_key, &mut hands.held_key);
        swap(&mut self.tried, &mut hands.tried);
        self.swap_copied(hands);
    }

    fn swap_copied(&mut self, hands: &mut Hands) {
        std::mem::swap(&mut self.copied_clips, &mut hands.copied_clips);
        std::mem::swap(&mut self.copied_keys, &mut hands.copied_keys);
        std::mem::swap(&mut self.copied_effects, &mut hands.copied_effects);
    }
}
