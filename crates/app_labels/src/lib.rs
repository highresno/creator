//! Every word Magnus sees, by code name. The words are in `labels.txt` and nowhere else, so he can rename anything
//! without a line of code, a project file or a test noticing.
//!
//! `CREATE_RENAME_TEST=1` gives every word another text. The whole test suite must pass that way too
//! (`cargo xtask check` runs it): anything that leans on a display name breaks there.

use app_project::Name;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    /// What other apps call it, for search.
    pub aliases: Vec<String>,
}

/// The text for a code name. A missing one shows the code name itself, so it is seen and reported, never a crash.
pub fn text(key: &str) -> &str {
    get(key).map_or(key, |l| &l.text)
}

pub fn get(key: &str) -> Option<&'static Label> {
    table().get(key)
}

pub fn all() -> impl Iterator<Item = (&'static str, &'static Label)> {
    table().iter().map(|(k, l)| (*k, l))
}

/// What something is called on screen. `source` = the name of what it shows: the file, the comp, the text.
pub fn name(name: &Name, source: Option<&str>) -> String {
    match name {
        Name::Own(own) => own.clone(),
        Name::Numbered { kind, number } => format!("{} {number}", text(&format!("name.{kind}"))),
        Name::Word(key) => text(key).to_owned(),
        Name::Source => source.unwrap_or_default().to_owned(),
    }
}

fn table() -> &'static BTreeMap<&'static str, Label> {
    static TABLE: OnceLock<BTreeMap<&'static str, Label>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let renamed = cfg!(debug_assertions) && std::env::var_os("CREATE_RENAME_TEST").is_some();
        let lines = include_str!("labels.txt").lines().filter_map(parse_line);
        lines.map(|(key, label)| (key, if renamed { rename(key, label) } else { label })).collect()
    })
}

fn rename(key: &str, label: Label) -> Label {
    Label { text: format!("Renamed {}", key.chars().rev().collect::<String>()), ..label }
}

fn parse_line(line: &'static str) -> Option<(&'static str, Label)> {
    if line.starts_with('#') {
        return None;
    }
    let (key, rest) = line.split_once(" = ")?;
    let (text, aliases) = rest.split_once(" | ").unwrap_or((rest, ""));
    let aliases = aliases.split(", ").filter(|a| !a.is_empty()).map(str::to_owned).collect();
    Some((key, Label { text: text.to_owned(), aliases }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::schema::{self, Choices};
    use app_project::{Family, LayerKind};
    use std::collections::BTreeSet;

    #[test]
    fn every_line_can_be_read_and_no_code_name_is_there_twice() {
        let mut seen = BTreeSet::new();
        for line in include_str!("labels.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (key, label) = parse_line(line).unwrap_or_else(|| panic!("can not read: {line}"));
            assert!(seen.insert(key), "{key} is there twice");
            assert!(!label.text.trim().is_empty(), "{key} has no text");
        }
    }

    #[test]
    fn everything_described_in_the_schema_has_a_name() {
        let layer = LayerKind::plain().into_iter().flat_map(|k| schema::layer_params(&k)).chain(schema::VOLUME);
        let mut wanted = BTreeSet::new();
        wanted.extend(schema::KNOWN_AXES.iter().map(|a| format!("axis.{a}")));
        wanted.extend(LayerKind::plain().iter().map(|k| format!("name.{}", k.code())));
        for spec in layer
            .chain(
                Family::ALL
                    .into_iter()
                    .flat_map(|f| schema::items(f).iter().flat_map(move |i| schema::item_params(f, i))),
            )
            .filter(|s| !s.hidden)
        {
            wanted.insert(format!("param.{}", spec.key));
            if let Choices::Fixed(choices) = spec.choices {
                wanted.extend(choices.iter().map(|c| format!("enum.{}.{c}", spec.key)));
            }
        }
        for (family, item) in Family::ALL.into_iter().flat_map(|f| schema::items(f).iter().map(move |i| (f, i))) {
            wanted.insert(format!("{}.{}", family.code(), item.key));
            wanted.insert(format!("category.{}", item.category));
        }
        let missing: Vec<_> = wanted.iter().filter(|k| get(k).is_none()).collect();
        assert!(missing.is_empty(), "add to labels.txt: {missing:?}");
    }
}
