//! How he has the window: layouts, open tabs, settings. In a file of its own in the app's folder, never in a project.

use app_panels::Kept;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FILE: &str = "view.json";
const EVERY: Duration = Duration::from_secs(1);

pub struct ViewFile {
    file: PathBuf,
    written: String,
    looked: Instant,
}

impl ViewFile {
    pub fn open(folder: &Path) -> (Self, Kept) {
        let file = folder.join(FILE);
        let text = fs::read_to_string(&file).unwrap_or_default();
        (Self { file, written: String::new(), looked: Instant::now() }, read(&text))
    }

    /// Now and then, and when the app closes. Nothing is written when nothing is new.
    pub fn keep(&mut self, now: impl FnOnce() -> Kept, at_once: bool) {
        if !at_once && self.looked.elapsed() < EVERY {
            return;
        }
        self.looked = Instant::now();
        let text = write(&now());
        if text == self.written {
            return;
        }
        // Whole or not at all: the old one stays until the new one is there.
        let new = self.file.with_extension("new");
        let done = fs::write(&new, &text).and_then(|()| fs::rename(&new, &self.file));
        if let Err(why) = done {
            log::error!("the layouts and settings could not be saved: {why}");
        }
        self.written = text;
    }
}

/// Each part by itself: one that can not be read is as new, and the others are kept.
fn read(text: &str) -> Kept {
    let mut parts: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
    Kept {
        layouts: part(&mut parts, "layouts"),
        open_comps: part(&mut parts, "open_comps"),
        comp: part(&mut parts, "comp"),
        preferences: part(&mut parts, "preferences"),
        media: part(&mut parts, "media"),
        settings_at: part(&mut parts, "settings_at"),
        shelf: part(&mut parts, "shelf"),
        export: part(&mut parts, "export"),
        export_at: part(&mut parts, "export_at"),
        view: part(&mut parts, "view"),
    }
    .sound()
}

fn write(kept: &Kept) -> String {
    let parts = [
        ("layouts", value(&kept.layouts)),
        ("open_comps", value(&kept.open_comps)),
        ("comp", value(&kept.comp)),
        ("preferences", value(&kept.preferences)),
        ("media", value(&kept.media)),
        ("settings_at", value(&kept.settings_at)),
        ("shelf", value(&kept.shelf)),
        ("export", value(&kept.export)),
        ("export_at", value(&kept.export_at)),
        ("view", value(&kept.view)),
    ];
    let parts: Map<String, Value> = parts.into_iter().map(|(name, v)| (name.to_owned(), v)).collect();
    serde_json::to_string_pretty(&parts).unwrap_or_default()
}

fn value(part: &impl Serialize) -> Value {
    serde_json::to_value(part).unwrap_or_default()
}

fn part<T: DeserializeOwned + Default>(parts: &mut Map<String, Value>, name: &str) -> T {
    let Some(value) = parts.remove(name) else { return T::default() };
    let read = serde_json::from_value(value);
    read.inspect_err(|why| log::error!("{name} in {FILE} can not be read: {why}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_did_is_there_the_next_time() {
        let mut kept = Kept::default();
        kept.layouts.save_as_new();
        (kept.view.rulers, kept.view.guide_opacity) = (true, 0.5);
        kept.view.guides.extend(app_commands::Guide::ALL);
        assert_eq!(read(&write(&kept)), kept);
    }

    #[test]
    fn one_part_that_can_not_be_read_does_not_take_the_others_with_it() {
        let mut kept = Kept::default();
        kept.layouts.save_as_new();
        let text = write(&kept).replacen("\"open_comps\": []", "\"open_comps\": \"?\"", 1);
        assert_eq!(read(&text), kept);
        assert_eq!(read("not a file"), Kept::default());
    }
}
