//! How things and values are pointed at in what an AI writes: `layer:12`, `layer:12/opacity`, and `$title` for what the
//! same list of changes has made.

use crate::Refusal;
use app_project::{Address, AnyId, LayerId, Project, Thing, ThingKind};
use std::collections::BTreeMap;

const KINDS: [(&str, ThingKind); 11] = [
    ("comp", ThingKind::Comp),
    ("track", ThingKind::Track),
    ("layer", ThingKind::Layer),
    ("part", ThingKind::Item),
    ("mask", ThingKind::Mask),
    ("graph", ThingKind::Graph),
    ("media", ThingKind::Media),
    ("marker", ThingKind::Marker),
    ("group", ThingKind::Group),
    ("bin", ThingKind::Bin),
    ("smart_bin", ThingKind::SmartBin),
];

fn word(kind: ThingKind) -> &'static str {
    KINDS.iter().find(|(_, k)| *k == kind).map_or("thing", |(word, _)| word)
}

fn made(kind: ThingKind, number: u64) -> Thing {
    match kind {
        ThingKind::Comp => Thing::Comp(AnyId::from_number(number)),
        ThingKind::Track => Thing::Track(AnyId::from_number(number)),
        ThingKind::Layer | ThingKind::Trace => Thing::Layer(AnyId::from_number(number)),
        ThingKind::Item => Thing::Item(AnyId::from_number(number)),
        ThingKind::Mask | ThingKind::Painting => Thing::Mask(AnyId::from_number(number)),
        ThingKind::Graph => Thing::Graph(AnyId::from_number(number)),
        ThingKind::Media => Thing::Media(AnyId::from_number(number)),
        ThingKind::Marker => Thing::Marker(AnyId::from_number(number)),
        ThingKind::Group => Thing::Group(AnyId::from_number(number)),
        ThingKind::Bin => Thing::Bin(AnyId::from_number(number)),
        ThingKind::SmartBin => Thing::SmartBin(AnyId::from_number(number)),
    }
}

pub fn written(thing: Thing) -> String {
    format!("{}:{}", word(thing.kind()), thing.number())
}

pub fn written_address(at: &Address) -> String {
    format!("{}/{}", written(at.owner), at.param.as_str())
}

fn is_there(project: &Project, thing: Thing) -> bool {
    match thing {
        Thing::Comp(id) => project.comp(id).is_some(),
        Thing::Track(id) => project.comp_of(thing).is_some_and(|c| c.track(id).is_some()),
        Thing::Layer(id) => project.layer(id).is_some(),
        Thing::Item(id) => project.item(id).is_some(),
        Thing::Mask(id) => project.mask(id).is_some(),
        Thing::Graph(id) => project.graph(id).is_some(),
        Thing::Media(id) => project.media_item(id).is_some(),
        Thing::Marker(id) => project.marker(id).is_some(),
        Thing::Group(id) => project.group(id).is_some(),
        Thing::Bin(id) => project.bin(id).is_some(),
        Thing::SmartBin(id) => project.smart_bin(id).is_some(),
    }
}

/// What has been given a name with `as`, without the `$`.
#[derive(Debug, Default)]
pub struct Names(BTreeMap<String, Thing>);

impl Names {
    pub fn give(&mut self, name: Option<&str>, thing: Thing) -> Result<(), Refusal> {
        let Some(name) = name.map(|n| n.trim_start_matches('$')) else { return Ok(()) };
        if name.is_empty() || name.contains(['/', ':']) {
            return Err(format!("\"{name}\" can not be a name: use letters, digits and _"));
        }
        match self.0.insert(name.to_owned(), thing) {
            Some(_) => Err(format!("two things are called \"${name}\"")),
            None => Ok(()),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = (&str, Thing)> {
        self.0.iter().map(|(name, thing)| (name.as_str(), *thing))
    }

    pub fn thing(&self, project: &Project, typed: &str) -> Result<Thing, Refusal> {
        let typed = typed.trim();
        let found = match typed.strip_prefix('$') {
            Some(name) => self.0.get(name).copied().ok_or_else(|| format!("nothing before this is called {typed}"))?,
            None => {
                let (kind, number) = typed.split_once(':').unwrap_or((typed, ""));
                let kind = KINDS.iter().find(|(word, _)| *word == kind).map(|(_, k)| *k);
                let made = kind.zip(number.parse().ok()).map(|(kind, number)| made(kind, number));
                made.ok_or_else(|| {
                    let kinds = KINDS.map(|(word, _)| word).join(", ");
                    format!(
                        "\"{typed}\" is not a reference. Write kind:number, such as layer:12. The kinds are {kinds}"
                    )
                })?
            }
        };
        if is_there(project, found) { Ok(found) } else { Err(format!("{typed} is not in the project")) }
    }

    pub fn layer(&self, project: &Project, typed: &str) -> Result<LayerId, Refusal> {
        match self.thing(project, typed)? {
            Thing::Layer(id) => Ok(id),
            other => Err(format!("{typed} is a {}, but a layer is needed", word(other.kind()))),
        }
    }

    pub fn address(&self, project: &Project, typed: &str) -> Result<Address, Refusal> {
        let (owner, param) = typed
            .split_once('/')
            .ok_or_else(|| format!("\"{typed}\" is not a value. Write the owner and the value: layer:12/opacity"))?;
        self.value_of(project, self.thing(project, owner)?, param)
    }

    /// A value of this thing, by its code name or by what it is called on screen.
    pub fn value_of(&self, project: &Project, owner: Thing, param: &str) -> Result<Address, Refusal> {
        let at = Address::new(owner, param);
        if project.spec(&at).is_some() {
            return Ok(at);
        }
        let all = project.specs(owner);
        let shown = all.iter().find(|s| app_labels::value(s).eq_ignore_ascii_case(param));
        shown.map(|s| Address::new(owner, &s.key)).ok_or_else(|| {
            let known: Vec<_> = all.iter().map(|s| &*s.key).collect();
            format!("{} has no value \"{param}\". It has: {}", written(owner), known.join(", "))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_can_be_written_and_read() {
        for (word, kind) in KINDS {
            let thing = made(kind, 7);
            assert_eq!((thing.kind(), written(thing)), (kind, format!("{word}:7")));
        }
    }

    #[test]
    fn what_is_not_a_reference_says_how_to_write_one() {
        let (names, project) = (Names::default(), Project::default());
        for (typed, says) in [("Title", "kind:number"), ("layer:x", "kind:number"), ("layer:3", "not in the project")] {
            assert!(names.thing(&project, typed).unwrap_err().contains(says), "{typed}");
        }
        assert!(names.thing(&project, "$a").unwrap_err().contains("nothing before"));
    }
}
