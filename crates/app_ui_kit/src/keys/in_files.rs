//! The keys of the window where files are chosen.

use super::{as_key, no_menu_now, use_escape, written};
use crate::menu;
use app_commands::keys::{FILE_KEYS, FileKey};
use egui::{Context, Event};

/// Works also while he writes in the field for the search.
const WHILE_SEARCHING: [FileKey; 3] = [FileKey::Path, FileKey::Search, FileKey::Close];

/// What was pressed, in the order it came, and the letters that begin a search. They are used up. `writes` = he writes
/// in a field of the window: most keys are for that one then.
pub fn in_files(ctx: &Context, writes: bool) -> (Vec<FileKey>, String) {
    if menu::any_open(ctx) || menu::was_open(ctx) {
        return Default::default();
    }
    let (mut keys, mut letters) = (Vec::new(), String::new());
    ctx.input_mut(|i| {
        let held = i.modifiers;
        i.events.retain(|event| {
            if let Event::Text(words) = event {
                // Space has a meaning of its own, until there are letters before it.
                let is_letters = !writes && !(letters.is_empty() && words.trim().is_empty());
                if is_letters {
                    letters.push_str(words);
                }
                return writes;
            }
            let key = as_key(event, held).and_then(|(key, held)| written(key, held));
            let does = FILE_KEYS.iter().find(|(k, ..)| Some(*k) == key.as_deref()).map(|(_, does, _)| *does);
            let Some(does) = does.filter(|does| !writes || is_free(*does)) else { return true };
            keys.push(does);
            false
        });
    });
    if keys.contains(&FileKey::Close) {
        use_escape(ctx);
        no_menu_now(ctx);
    }
    (keys, letters)
}

/// In a field for one line these mean nothing else.
fn is_free(key: FileKey) -> bool {
    WHILE_SEARCHING.contains(&key) || matches!(key, FileKey::Walk(0, _) | FileKey::Open | FileKey::NewFolder)
}
