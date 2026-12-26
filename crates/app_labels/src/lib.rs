//! Every word Magnus sees, by code name. The words are in `labels.txt` and nowhere else, so he can rename anything
//! without a line of code, a project file or a test noticing.
//!
//! `CREATE_RENAME_TEST=1` gives every word another text. The whole test suite must pass that way too
//! (`cargo xtask check` runs it): anything that leans on a display name breaks there.

pub mod find;
pub mod media;

use app_project::schema::{self, ParamSpec};
use app_project::{Family, LayerKind, MediaItem, Name, Project, ScenePass, Thing, Value};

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

/// The text for a code name with something of his in it, where `{}` stands.
pub fn filled(key: &str, about: &str) -> String {
    text(key).replacen("{}", about, 1)
}

/// What a step in the history is called: as the command that made it, when it has the name of one.
pub fn step(name: &'static str) -> &'static str {
    let found = get(name).or_else(|| get(&format!("command.{name}"))).or_else(|| get(&format!("step.{name}")));
    found.map_or(name, |l| &l.text)
}

/// Words that begin with a large letter, as they are in the middle of a line.
pub fn inside(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_lowercase().chain(letters).collect()).unwrap_or_default()
}

/// The same for one of a group: `media_kind` and `video`.
pub fn of(group: &str, code: &'static str) -> &'static str {
    get(&format!("{group}.{code}")).map_or(code, |l| &l.text)
}

pub fn get(key: &str) -> Option<&'static Label> {
    table().get(key)
}

/// The whole name of one of a group, for what keeps it to show it later.
pub fn key(group: &str, code: &str) -> Option<&'static str> {
    table().get_key_value(format!("{group}.{code}").as_str()).map(|(k, _)| *k)
}

pub fn all() -> impl Iterator<Item = (&'static str, &'static Label)> {
    table().iter().map(|(k, l)| (*k, l))
}

/// What something is called on screen. `source` = the name of what it shows: the file, the comp, the text.
pub fn name(name: &Name, source: Option<&str>) -> String {
    match name {
        Name::Own(text) | Name::Renamed { text, .. } => text.clone(),
        Name::Numbered { kind, number } => format!("{} {number}", text(&format!("name.{kind}"))),
        Name::Word(key) => text(key).to_owned(),
        Name::Source => source.unwrap_or_default().to_owned(),
    }
}

/// What anything in the project is called on screen, by its own name or by what it shows. Empty when it is gone.
pub fn thing(project: &Project, thing: Thing) -> String {
    let named = |n: &Name| name(n, source(project, thing).as_deref());
    let found = match thing {
        Thing::Comp(id) => project.comp(id).map(|c| named(&c.name)),
        Thing::Layer(id) => project.layer(id).map(|l| named(&l.name)),
        Thing::Mask(id) => project.mask(id).map(|m| named(&m.name)),
        Thing::Graph(id) => project.graph(id).map(|g| named(&g.name)),
        Thing::Media(id) => project.media_item(id).map(|m| with_pass(m, named(&m.name))),
        Thing::Group(id) => project.group(id).map(|g| named(&g.name)),
        Thing::Marker(id) => {
            project.marker(id).map(|(m, _)| m.name.as_ref().map_or_else(|| text("name.marker").to_owned(), named))
        }
        Thing::Bin(id) => project.bin(id).map(|b| named(&b.name)),
        Thing::SmartBin(id) => project.smart_bin(id).map(|b| named(&b.name)),
        Thing::Track(id) => project.comp_of(thing).and_then(|c| {
            let place = c.tracks.iter().position(|t| t.id == id)?;
            Some(
                c.tracks
                    .get(place)?
                    .name
                    .as_ref()
                    .map_or_else(|| format!("{}{}", text("name.track"), place + 1), named),
            )
        }),
        Thing::Item(id) => project.holder(id).and_then(|h| project.items(h)?.get(id)).map(|(family, item)| {
            // A group is called what the graph it stands for is called.
            if let Some(graph) = project.graph_of(item).filter(|_| family == Family::Node) {
                return self::thing(project, Thing::Graph(graph));
            }
            let kind = || {
                let (family, kind) = project.shown_as(family, item);
                text(&schema::label_key(family, kind)).to_owned()
            };
            item.name.as_ref().map_or_else(kind, named)
        }),
    };
    found.unwrap_or_default()
}

/// Two passes of a scene have the same name, so it is said which one this is, until he renames it.
fn with_pass(item: &MediaItem, name: String) -> String {
    match &item.scene {
        Some(scene) if scene.pass != ScenePass::Picture && !item.name.is_renamed() => {
            format!("{name} {}", of("scene_pass", scene.pass.code()))
        }
        _ => name,
    }
}

/// What a value is called.
pub fn value(spec: &ParamSpec) -> String {
    match &spec.name {
        Some(name) => self::name(name, None),
        None => text(&format!("param.{}", spec.key)).to_owned(),
    }
}

/// So many letters of a text name its layer.
const LONGEST: usize = 40;

/// The name of what a layer shows, for `Name::Source`.
fn source(project: &Project, thing: Thing) -> Option<String> {
    let id = match thing {
        Thing::Layer(id) => id,
        Thing::SmartBin(id) => return project.smart_bin(id).map(|s| media::rule(project, &s.rule)),
        _ => return None,
    };
    let layer = project.layer(id)?;
    if let LayerKind::Comp { comp } = layer.kind {
        return Some(self::thing(project, Thing::Comp(comp)));
    }
    if let Some(media) = layer.kind.media() {
        return Some(self::thing(project, Thing::Media(media)));
    }
    match &layer.params.get("text")?.base {
        Value::StyledText(styled) => {
            let line: String = styled.text.trim().lines().next().unwrap_or_default().chars().take(LONGEST).collect();
            Some(if line.is_empty() { text("name.text").to_owned() } else { line })
        }
        _ => None,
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
    use app_project::ScenePass;
    use app_project::schema::Choices;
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
    fn every_value_of_every_node_is_called_something() {
        let mut store = app_project::Store::default();
        let made = store.edit("test", app_project::Place::default(), |e| {
            let (name, fps) = (app_project::Name::own("All"), app_time::Fps::FPS_25);
            let graphs = [e.new_graph(name.clone(), fps)?, e.new_file_graph(name, fps)?];
            for kind in schema::items(Family::Node).iter().filter(|k| !k.key.starts_with("repeat")) {
                let made = graphs.map(|g| e.add_node(g, kind.key, [0.0, 0.0]).is_ok());
                assert!(made.contains(&true), "{}", kind.key);
            }
            Ok(graphs)
        });
        let project = store.project();
        for node in made.unwrap().iter().flat_map(|g| project.graph(*g).unwrap().nodes()) {
            for spec in project.rows(app_project::Thing::Item(node.id)) {
                assert!(!value(&spec).starts_with("param."), "{} of {}", spec.key, node.kind.as_str());
            }
        }
    }

    #[test]
    fn everything_described_in_the_schema_has_a_name() {
        let kinds = || LayerKind::plain().into_iter().chain([LayerKind::Trace, LayerKind::Survey]);
        let layer = kinds().flat_map(|k| schema::layer_params(&k)).chain(schema::VOLUME);
        let (mut wanted, mut hidden) = (BTreeSet::new(), BTreeSet::new());
        wanted.extend(schema::KNOWN_AXES.iter().map(|a| format!("axis.{a}")));
        wanted.extend(ScenePass::ALL.iter().map(|p| format!("scene_pass.{}", p.code())));
        wanted.extend(app_project::graph::rule_labels());
        wanted.extend(kinds().map(|k| format!("name.{}", k.code())));
        for spec in layer.chain(
            Family::ALL.into_iter().flat_map(|f| schema::items(f).iter().flat_map(move |i| schema::item_params(f, i))),
        ) {
            // A hidden one shows nowhere by itself, but code may say its name.
            let wanted = if spec.hidden { &mut hidden } else { &mut wanted };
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
        // Fields in Properties that are no value in the schema.
        hidden.extend(
            ["comp_size", "fps", "mask_parent", "painting_parent", "point_feather"]
                .map(|field| format!("param.{field}")),
        );
        // Made while the app runs, for nodes.
        hidden.extend(["menu_item", "range_value"].map(|made| format!("param.{made}")));
        let described = ["param.", "enum.", "category."];
        let left_over: Vec<_> = all()
            .map(|(key, _)| key)
            .filter(|key| {
                described.iter().any(|d| key.starts_with(d)) && !wanted.contains(*key) && !hidden.contains(*key)
            })
            .collect();
        assert!(left_over.is_empty(), "nothing is called this any more, take it out of labels.txt: {left_over:?}");
    }
}
