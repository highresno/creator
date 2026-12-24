//! From what he calls things to what they are, and back. The ONE place in expressions that knows display names.

use app_labels::text;
use app_project::schema::{self, ParamSpec};
use app_project::{Address, Comp, Family, Item, Name, Project, Thing};

/// Code name of a layer's value, and how After Effects writes it.
pub const LAYER_WORDS: &[(&str, &str)] = &[
    ("anchor", "transform.anchorPoint"),
    ("position", "transform.position"),
    ("scale", "transform.scale"),
    ("rotation", "transform.rotation"),
    ("opacity", "transform.opacity"),
    ("volume", "volume"),
    ("text", "text.sourceText"),
];

/// Something that can be named in code, among others of its sort.
pub struct Named<T> {
    pub what: T,
    pub text: String,
    /// The code name of the value, or of the kind of thing it is.
    pub word: Option<String>,
}

/// Before a code name or an id on its way to `find`, so it is never taken for a name he typed.
pub const WORD: char = '\u{1}';

/// The one he means. Two with the same name: "Box" is the first, "Box#2" the second.
pub fn find<'a, T>(list: &'a [Named<T>], wanted: &str) -> Option<&'a Named<T>> {
    if let Some(word) = wanted.strip_prefix(WORD) {
        return list.iter().find(|n| n.word.as_deref() == Some(word));
    }
    let exact = |wanted: &str, nth: usize| list.iter().filter(|n| n.text == wanted).nth(nth);
    let numbered = || {
        let (name, number) = wanted.rsplit_once('#')?;
        let nth = number.parse::<usize>().ok()?.checked_sub(1)?;
        // "Box##2" when another one is really called "Box#2".
        let name = if exact(name, 0).is_some() { name } else { name.trim_end_matches('#') };
        // One of two went away or got its own name: the number has no meaning any more.
        exact(name, nth).or_else(|| exact(name, 0))
    };
    let loose = || list.iter().find(|n| n.text.to_lowercase() == wanted.to_lowercase());
    exact(wanted, 0).or_else(numbered).or_else(loose)
}

/// What to write for one of them, so that `find` gives the same one back.
pub fn unique<T: PartialEq>(list: &[Named<T>], what: &T) -> Option<String> {
    let one = list.iter().find(|n| n.what == *what)?;
    let same = list.iter().filter(|n| n.text == one.text);
    let nth = same.take_while(|n| n.what != *what).count();
    if nth == 0 {
        return Some(one.text.clone());
    }
    let mut mark = "#".to_owned();
    loop {
        let name = format!("{}{mark}{}", one.text, nth + 1);
        if mark.len() > list.len() || find(list, &name).is_some_and(|n| n.what == *what) {
            return Some(name);
        }
        mark.push('#');
    }
}

fn things(project: &Project, list: impl Iterator<Item = Thing>) -> Vec<Named<Thing>> {
    list.map(|t| Named { what: t, text: app_labels::thing(project, t), word: None }).collect()
}

/// By age: that never changes, so "Box#2" stays the same one when he sorts them.
pub fn layers(project: &Project, comp: &Comp) -> Vec<Named<Thing>> {
    things(project, comp.layers().map(|l| Thing::Layer(l.id)))
}

pub fn masks(project: &Project, comp: &Comp) -> Vec<Named<Thing>> {
    things(project, comp.masks().map(|m| Thing::Mask(m.id)))
}

pub fn comps(project: &Project) -> Vec<Named<Thing>> {
    things(project, project.comps().map(|c| Thing::Comp(c.id)))
}

pub fn graphs(project: &Project) -> Vec<Named<Thing>> {
    things(project, project.graphs().map(|g| Thing::Graph(g.id)))
}

/// The parts of a layer, mask or graph, in their own order.
pub fn parts(project: &Project, holder: Thing, family: Family) -> Vec<Named<Thing>> {
    let list = project.items(holder).map_or(&[][..], |i| i.of(family));
    let one = |item: &Item| {
        let what = Thing::Item(item.id);
        let word = Some(kind_word(family, item.kind.as_str()));
        Named { what, text: app_labels::thing(project, what), word }
    };
    list.iter().map(one).collect()
}

/// Its name; with a number behind it when others beside it have the same one.
pub fn unique_name(project: &Project, thing: Thing) -> String {
    let list = match thing {
        Thing::Comp(_) => comps(project),
        Thing::Graph(_) => graphs(project),
        Thing::Layer(_) => project.comp_of(thing).map_or(Vec::new(), |c| layers(project, c)),
        Thing::Mask(_) => project.comp_of(thing).map_or(Vec::new(), |c| masks(project, c)),
        Thing::Item(id) => {
            let home = project.holder(id).and_then(|h| Some((h, project.items(h)?.get(id)?.0)));
            home.map_or(Vec::new(), |(holder, family)| parts(project, holder, family))
        }
        // Nothing in the code can name the others.
        _ => Vec::new(),
    };
    unique(&list, &thing).unwrap_or_else(|| app_labels::thing(project, thing))
}

/// The kinds a family has, for code that names a part before it is known which layer it is on.
pub fn kinds(family: Family) -> Vec<Named<&'static str>> {
    let word = |key| kind_word(family, key);
    schema::items(family)
        .iter()
        .map(|i| Named { what: i.key, text: text(&word(i.key)).to_owned(), word: Some(word(i.key)) })
        .collect()
}

/// The code name of the word for a kind: `effect.gaussian_blur`.
pub fn kind_word(family: Family, kind: &str) -> String {
    format!("{}.{kind}", family.code())
}

/// The values of a layer or a part, those he sees now first.
pub fn values(project: &Project, owner: Thing) -> Vec<Named<String>> {
    let mut specs = project.rows(owner);
    let all = project.specs(owner).into_iter().filter(|s| !s.hidden);
    let more: Vec<_> = all.filter(|s| specs.iter().all(|r| r.key != s.key)).collect();
    specs.extend(more);
    let mut out: Vec<_> = specs.iter().map(|s| value(s)).collect();
    if out.is_empty() {
        // Masks have no table yet; what is there can still be asked by its code name.
        let keys = project.params(owner).into_iter().flat_map(|p| p.iter()).map(|(k, _)| k.as_str().to_owned());
        out.extend(keys.map(|k| named_value(k, None)));
    }
    out
}

/// The values of a kind of part.
pub fn values_of_kind(family: Family, kind: &str) -> Vec<Named<String>> {
    let specs = schema::item(family, kind).map(|spec| schema::item_params(family, spec).filter(|s| !s.hidden));
    specs.into_iter().flatten().map(value).collect()
}

/// The values of all layers in a comp and of every kind of part, for a name of which it is not known what it is on.
pub fn every_value(project: &Project, comp: Option<&Comp>) -> Vec<Named<String>> {
    let kinds = Family::ALL.into_iter().flat_map(|f| schema::items(f).iter().map(move |i| (f, i.key)));
    let mut out: Vec<_> = kinds.flat_map(|(family, kind)| values_of_kind(family, kind)).collect();
    let layers = comp.into_iter().flat_map(|c| c.layers().map(|l| Thing::Layer(l.id)));
    out.extend(layers.flat_map(|layer| values(project, layer)));
    out
}

fn value(spec: &ParamSpec) -> Named<String> {
    named_value(spec.key.to_string(), spec.name.as_ref())
}

fn named_value(key: String, own: Option<&Name>) -> Named<String> {
    let word = match own {
        None => Some(format!("param.{key}")),
        Some(Name::Word(word)) => Some(word.to_string()),
        Some(_) => None,
    };
    let text = match (&word, own) {
        (Some(word), _) => text(word).to_owned(),
        (None, Some(own)) => app_labels::name(own, None),
        (None, None) => key.clone(),
    };
    Named { what: key, text, word }
}

/// The value with this name on something. A number counts those that are made of numbers, from 1.
pub fn find_value(project: &Project, owner: Thing, wanted: &str) -> Option<String> {
    let list = values(project, owner);
    // Its code name also finds a value that is hidden or that this version has no description for.
    let by_key = |key: &str| project.prop(&Address::new(owner, key)).map(|_| key.to_owned());
    let word = || by_key(wanted.strip_prefix(WORD)?.strip_prefix("param.")?);
    find(&list, wanted).map(|n| n.what.clone()).or_else(word).or_else(|| by_key(wanted))
}

pub fn nth_value(project: &Project, owner: Thing, nth: usize) -> Option<String> {
    let numbers = |key: &String| project.prop(&Address::new(owner, key)).is_some_and(|p| !p.base.numbers().is_empty());
    values(project, owner).into_iter().map(|n| n.what).filter(numbers).nth(nth.checked_sub(1)?)
}
