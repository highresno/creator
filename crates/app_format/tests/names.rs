//! Code names are in the files he has, so they never change. `names.tsv` holds every one that has been in a file.

#![cfg(test)]

use app_format::FORMAT;
use app_project::graph::Flow;
use app_project::schema::{self, Choices, ParamSpec, Unit};
use app_project::{ColorView, EntryKind, Family, LayerKind, MediaKind, Resolution, ScenePass};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const LIST: &str = "tests/names.tsv";

/// Every name a project file can hold today: `effect.glow.radius`, `effect.glow.blend=screen`.
fn names() -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    let mut thing = |name: String, params: &mut dyn Iterator<Item = &'static ParamSpec>| {
        for spec in params {
            let param = format!("{name}.{}", spec.key);
            if let Choices::Fixed(choices) = spec.choices {
                all.extend(choices.iter().map(|c| format!("{param}={c}")));
            }
            all.insert(param);
        }
        all.insert(name);
    };
    for kind in LayerKind::plain().into_iter().chain([LayerKind::Trace, LayerKind::Survey]) {
        thing(format!("layer.{}", kind.code()), &mut schema::layer_params(&kind));
    }
    thing("layer.video".to_owned(), &mut schema::TRANSFORM.iter().chain(schema::VOLUME));
    for family in Family::ALL {
        for item in schema::items(family) {
            thing(format!("{}.{}", family.code(), item.key), &mut schema::item_params(family, item));
        }
    }
    all.extend(app_project::graph::saved_words());
    all.extend(saved("resolution", &[Resolution::Hd, Resolution::Uhd, Resolution::SixK]));
    all.extend(saved("flow", &FLOWS));
    all.extend(saved("unit", &UNITS));
    all.extend(saved("family", &Family::ALL));
    all.extend(saved("color_view", &ColorView::ALL));
    all.extend(saved("scene_pass", &ScenePass::ALL));
    all.extend(saved("entry_kind", &EntryKind::ALL));
    all.extend(saved("media_kind", &[MediaKind::Image, MediaKind::Video, MediaKind::Audio]));
    all
}

const FLOWS: [Flow; 12] = [
    Flow::Any,
    Flow::Picture,
    Flow::File,
    Flow::Number,
    Flow::Switch,
    Flow::Color,
    Flow::Choice,
    Flow::Curves,
    Flow::Gradient,
    Flow::Media,
    Flow::Text,
    Flow::Other,
];

const UNITS: [Unit; 11] = [
    Unit::None,
    Unit::Pixels,
    Unit::Percent,
    Unit::Degrees,
    Unit::Decibel,
    Unit::Frames,
    Unit::PerSecond,
    Unit::Millimeters,
    Unit::Nanometers,
    Unit::Megabits,
    Unit::Folder,
];

/// As they are written in a file, whatever they are called in the code.
fn saved(of: &str, all: &[impl Serialize]) -> Vec<String> {
    let word = |one| serde_json::to_value(one).unwrap().as_str().unwrap().to_owned();
    all.iter().map(|one| format!("{of}={}", word(one))).collect()
}

/// A line is a name, and after a tab `until N` when format N was the last one with it.
fn listed(text: &str) -> BTreeMap<String, Option<u64>> {
    let line = |l: &str| {
        let (name, until) = l.split_once('\t').map_or((l, None), |(n, u)| (n, Some(u)));
        let until = until.map(|u| u.strip_prefix("until ").and_then(|n| n.parse().ok()).expect("until <format>"));
        (name.to_owned(), until)
    };
    text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(line).collect()
}

fn gone(listed: &BTreeMap<String, Option<u64>>, now: &BTreeSet<String>, format: u64) -> Vec<String> {
    let lost = |(name, until): &(&String, &Option<u64>)| !now.contains(*name) && until.is_none_or(|u| u >= format);
    listed.iter().filter(lost).map(|(name, _)| name.clone()).collect()
}

#[test]
fn a_name_that_has_been_saved_never_changes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(LIST);
    let text = std::fs::read_to_string(&path).unwrap();
    let (known, now) = (listed(&text), names());
    let gone = gone(&known, &now, FORMAT);
    assert!(
        gone.is_empty(),
        "these names are in files he has, and are gone from the code: {gone:#?}\n\
        What he SEES is changed in labels.txt. Put the names back. If one really must go: raise FORMAT, add a step in \
        upgrade.rs that gives old files the new name, and write `until {FORMAT}` after a tab on its line in {LIST}."
    );
    let new: Vec<_> = now.iter().filter(|n| !known.contains_key(*n)).cloned().collect();
    if std::env::var_os("CREATE_NEW_NAMES").is_some() {
        std::fs::write(&path, text + &new.iter().map(|n| format!("{n}\n")).collect::<String>()).unwrap();
        return;
    }
    assert!(
        new.is_empty(),
        "new names: {new:#?}\nAre they generic, so that they fit whatever he calls the thing later? They can never be \
        changed. Then: CREATE_NEW_NAMES=1 cargo test -p app_format --test names"
    );
}

#[test]
fn a_name_may_only_go_with_a_new_format() {
    let known = listed("# a comment\neffect.glow\neffect.old\tuntil 1\n");
    let now = BTreeSet::from(["effect.glow".to_owned()]);
    assert_eq!(gone(&known, &now, 1), ["effect.old"], "the format was not raised");
    assert!(gone(&known, &now, 2).is_empty());
    assert_eq!(gone(&known, &BTreeSet::new(), 2), ["effect.glow"]);
}
