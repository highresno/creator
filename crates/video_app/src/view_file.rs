//! How he has the window: layouts, open tabs, settings. In a file of its own in the app's folder, never in a project.

use app_panels::Kept;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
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
        let (kept, whole) = read(&text);
        if !whole && !text.is_empty() {
            // A newer version may have written it: it can be put back.
            let aside = folder.join("recovered").join(FILE);
            let done = fs::create_dir_all(folder.join("recovered")).and_then(|()| fs::copy(&file, aside));
            log::warn!("{FILE} was not whole, it is kept in the folder recovered: {}", done.is_ok());
        }
        (Self { file, written: String::new(), looked: Instant::now() }, kept)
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
        let write = || {
            let mut file = fs::File::create(&new)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()
        };
        let done = write().and_then(|()| fs::rename(&new, &self.file));
        if let Err(why) = done {
            log::error!("the layouts and settings could not be saved: {why}");
        }
        self.written = text;
    }
}

/// Each part by itself: one that can not be read is as new, and the others are kept. `false` = something was lost.
fn read(text: &str) -> (Kept, bool) {
    let mut parts: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
    let mut whole = !parts.is_empty();
    let kept = Kept {
        layouts: part(&mut parts, &mut whole, "layouts"),
        open_comps: part(&mut parts, &mut whole, "open_comps"),
        comp: part(&mut parts, &mut whole, "comp"),
        preferences: part(&mut parts, &mut whole, "preferences"),
        media: part(&mut parts, &mut whole, "media"),
        settings_at: part(&mut parts, &mut whole, "settings_at"),
        shelf: part(&mut parts, &mut whole, "shelf"),
        habits: part(&mut parts, &mut whole, "habits"),
        export: part(&mut parts, &mut whole, "export"),
        export_at: part(&mut parts, &mut whole, "export_at"),
        scenes_at: part(&mut parts, &mut whole, "scenes_at"),
        part_list: part(&mut parts, &mut whole, "part_list"),
        view: part(&mut parts, &mut whole, "view"),
        timeline: part(&mut parts, &mut whole, "timeline"),
    };
    (kept.sound(), whole)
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
        ("habits", value(&kept.habits)),
        ("export", value(&kept.export)),
        ("export_at", value(&kept.export_at)),
        ("scenes_at", value(&kept.scenes_at)),
        ("part_list", value(&kept.part_list)),
        ("view", value(&kept.view)),
        ("timeline", value(&kept.timeline)),
    ];
    let parts: Map<String, Value> = parts.into_iter().map(|(name, v)| (name.to_owned(), v)).collect();
    serde_json::to_string_pretty(&parts).unwrap_or_default()
}

fn value(part: &impl Serialize) -> Value {
    serde_json::to_value(part).unwrap_or_default()
}

fn part<T: DeserializeOwned + Default>(parts: &mut Map<String, Value>, whole: &mut bool, name: &str) -> T {
    let Some(value) = parts.remove(name) else { return T::default() };
    serde_json::from_value(value).unwrap_or_else(|why| {
        log::error!("{name} in {FILE} can not be read: {why}");
        *whole = false;
        T::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::value_search::{SavedSearch, Wanted};
    use app_project::ParamKey;

    #[test]
    fn what_he_did_is_there_the_next_time() {
        let mut kept = Kept::default();
        kept.layouts.save_as_new();
        (kept.view.rulers, kept.view.guide_opacity) = (true, 0.5);
        let wanted = Wanted { group: "section.transform".into(), value: Some(ParamKey::new("scale")) };
        kept.timeline.searches.push(SavedSearch { name: None, wanted: vec![wanted], typed: "blur".to_owned() });
        kept.timeline.names_width = 200.0;
        kept.view.guides.extend(app_commands::Guide::ALL);
        assert_eq!(read(&write(&kept)), (kept, true));
    }

    #[test]
    fn one_part_that_can_not_be_read_does_not_take_the_others_with_it() {
        let mut kept = Kept::default();
        kept.layouts.save_as_new();
        let text = write(&kept).replacen("\"open_comps\": []", "\"open_comps\": \"?\"", 1);
        assert_eq!(read(&text), (kept, false));
        assert_eq!(read("not a file"), (Kept::default(), false));
    }
}
