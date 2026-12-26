//! How he has the window: layouts, open tabs, settings. In a file of its own in the app's folder, never in a project.

use app_panels::Kept;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FILE: &str = "view.json";
/// As it was at the last start that could read all of it.
const GOOD: &str = "view.good.json";
const EVERY: Duration = Duration::from_secs(1);
const AFTER_A_FAULT: Duration = Duration::from_secs(60);

pub struct ViewFile {
    file: PathBuf,
    written: String,
    looked: Instant,
    /// Something in it could not be read, and is as it was at the start before.
    pub was_damaged: bool,
}

impl ViewFile {
    pub fn open(folder: &Path) -> (Self, Kept) {
        let file = folder.join(FILE);
        // One wrong byte takes its own part with it, not all of them.
        let text_of = |file: &Path| fs::read(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let (text, good) = (text_of(&file), folder.join(GOOD));
        let there = text.is_ok();
        let (kept, whole) = read(&text.unwrap_or_default(), &text_of(&good).unwrap_or_default());
        let was_damaged = there && !whole;
        if was_damaged {
            // A newer version may have written it: it can be put back.
            let aside = folder.join("recovered").join(FILE);
            let done = fs::create_dir_all(folder.join("recovered")).and_then(|()| fs::copy(&file, aside));
            log::warn!("{FILE} was not whole, it is kept in the folder recovered: {}", done.is_ok());
        } else if there && let Err(why) = fs::copy(&file, &good) {
            log::error!("no copy of the layouts and settings: {why}");
        }
        (Self { file, written: String::new(), looked: Instant::now(), was_damaged }, kept)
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
        match app_format::write_whole(&self.file, &text) {
            Ok(()) => self.written = text,
            Err(why) => {
                log::error!("the layouts and settings could not be saved: {why}");
                self.looked += AFTER_A_FAULT;
            }
        }
    }
}

/// Each part by itself: one that can not be read is as in `good`, or else as new, and the others are kept. `false` =
/// something could not be read.
fn read(text: &str, good: &str) -> (Kept, bool) {
    let parts: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
    let mut whole = !parts.is_empty();
    let spare: Map<String, Value> =
        if text == good { Map::new() } else { serde_json::from_str(good).unwrap_or_default() };
    let mut parts = Parts { all_is_lost: !whole, now: parts, spare };
    mode_by_itself(&mut parts.now);
    mode_by_itself(&mut parts.spare);
    let kept = Kept {
        mode: part(&mut parts, &mut whole, "mode"),
        layouts: part(&mut parts, &mut whole, "layouts"),
        open_comps: part(&mut parts, &mut whole, "open_comps"),
        comp: part(&mut parts, &mut whole, "comp"),
        preferences: part(&mut parts, &mut whole, "preferences"),
        media: part(&mut parts, &mut whole, "media"),
        assets: part(&mut parts, &mut whole, "assets"),
        settings_at: part(&mut parts, &mut whole, "settings_at"),
        shelf: part(&mut parts, &mut whole, "shelf"),
        habits: part(&mut parts, &mut whole, "habits"),
        export: part(&mut parts, &mut whole, "export"),
        export_at: part(&mut parts, &mut whole, "export_at"),
        scenes_at: part(&mut parts, &mut whole, "scenes_at"),
        browse: part(&mut parts, &mut whole, "browse"),
        part_list: part(&mut parts, &mut whole, "part_list"),
        view: part(&mut parts, &mut whole, "view"),
        timeline: part(&mut parts, &mut whole, "timeline"),
    };
    (kept.sound(), whole)
}

/// It stood with the layouts for as long as each mode had its own.
fn mode_by_itself(parts: &mut Map<String, Value>) {
    let old = parts.get("layouts").and_then(|l| l.get("mode")).filter(|m| !m.is_null()).cloned();
    if let Some(mode) = old {
        parts.entry("mode").or_insert(mode);
    }
}

fn write(kept: &Kept) -> String {
    let parts = [
        ("mode", value(&kept.mode)),
        ("layouts", value(&kept.layouts)),
        ("open_comps", value(&kept.open_comps)),
        ("comp", value(&kept.comp)),
        ("preferences", value(&kept.preferences)),
        ("media", value(&kept.media)),
        ("assets", value(&kept.assets)),
        ("settings_at", value(&kept.settings_at)),
        ("shelf", value(&kept.shelf)),
        ("habits", value(&kept.habits)),
        ("export", value(&kept.export)),
        ("export_at", value(&kept.export_at)),
        ("scenes_at", value(&kept.scenes_at)),
        ("browse", value(&kept.browse)),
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

struct Parts {
    now: Map<String, Value>,
    spare: Map<String, Value>,
    /// Nothing of the file could be read.
    all_is_lost: bool,
}

fn part<T: DeserializeOwned + Default>(parts: &mut Parts, whole: &mut bool, name: &str) -> T {
    let read = |value: Value| serde_json::from_value(value).map_err(|e| log::error!("{name} in {FILE}: {e}"));
    let now = parts.now.remove(name).map(read);
    if let Some(Ok(part)) = now {
        return part;
    }
    *whole &= now.is_none();
    // One that is not there is new in this version, unless nothing at all could be read.
    let is_lost = now.is_some() || parts.all_is_lost;
    let spare = parts.spare.remove(name).filter(|_| is_lost);
    spare.and_then(|value| read(value).ok()).unwrap_or_default()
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
        assert_eq!(read(&write(&kept), ""), (kept, true));
    }

    #[test]
    fn one_part_that_can_not_be_read_does_not_take_the_others_with_it() {
        let mut kept = Kept::default();
        kept.layouts.save_as_new();
        let text = write(&kept).replacen("\"open_comps\": []", "\"open_comps\": \"?\"", 1);
        assert_eq!(read(&text, ""), (kept, false));
        assert_eq!(read("not a file", ""), (Kept::default(), false));
    }

    #[test]
    fn layouts_written_before_there_were_modes_are_read() {
        let mut parts: Value = serde_json::from_str(&write(&Kept::default())).unwrap();
        parts.as_object_mut().unwrap().remove("mode");
        parts["layouts"]["current"] = 0.into();
        let all = parts["layouts"]["all"].as_array_mut().unwrap();
        all.remove(0);
        for (layout, name) in all.iter_mut().zip(["layout.edit", "layout.panel_left", "layout.viewer_only"]) {
            layout["name"] = serde_json::to_value(app_project::Name::Word(name.into())).unwrap();
        }
        assert_eq!(read(&parts.to_string(), ""), (Kept::default(), true));
    }

    #[test]
    fn what_was_written_when_each_mode_had_its_own_layouts_is_read() {
        let kept = Kept { mode: app_commands::Mode::Edit, ..Kept::default() };
        let mut parts: Value = serde_json::from_str(&write(&kept)).unwrap();
        let mode = parts.as_object_mut().unwrap().remove("mode").unwrap();
        parts["layouts"]["mode"] = mode.clone();
        for layout in parts["layouts"]["all"].as_array_mut().unwrap() {
            layout["only_in"] = mode.clone();
            layout["left_in"] = Value::Array(vec![mode.clone()]);
        }
        assert_eq!(read(&parts.to_string(), ""), (kept, true));
    }

    #[test]
    fn a_wrong_byte_takes_nothing_from_him() {
        let folder = std::env::temp_dir().join(format!("view_file_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let mut kept = Kept::default();
        kept.layouts.save_as_new();
        kept.view.rulers = true;
        ViewFile::open(&folder).0.keep(|| kept.clone(), true);
        let (view, was) = ViewFile::open(&folder);
        assert!(was == kept && !view.was_damaged);
        let file = folder.join(FILE);
        let good = fs::read(&file).unwrap();
        for place in [0, good.len() / 3, good.len() / 2, good.len() - 2] {
            let mut bad = good.clone();
            bad[place] = 0xff;
            fs::write(&file, &bad).unwrap();
            let (view, now) = ViewFile::open(&folder);
            assert!(now == kept, "a wrong byte at {place}");
            assert!(view.was_damaged || place == good.len() / 3 || place == good.len() / 2);
        }
        fs::write(&file, "").unwrap();
        assert!(ViewFile::open(&folder).1 == kept);
        fs::remove_dir_all(&folder).unwrap();
    }
}
