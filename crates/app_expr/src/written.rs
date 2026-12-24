//! From what he types to what is saved, and back. A name in his code becomes the id of what it names now, a word of the
//! app (`"Radius"`) becomes its code name, and the editor turns both into the names of the day.
//!
//! Only a name that is written out can follow. One that is put together while the code runs (`"Box " + i`) is looked up
//! by the names of that moment.

use crate::names::{self, Named};
use crate::parse::parsed;
use crate::tokens::{Piece, can_be_word, escaped, pieces};
use app_project::{Address, Eval, Expression, Family, Fault, Project, Thing};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression as Js, VariableDeclarator};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_span::Span;
use oxc_syntax::symbol::SymbolId;
use std::collections::HashMap;

/// What to save for code he typed on the value `at`. Code that can not be read is saved as it is.
pub fn written(eval: &Eval<'_>, at: &Address, typed: &str) -> Expression {
    let typed = typed.trim();
    let found = parsed(typed, |program, scoping, code| {
        let old = eval.project().prop(at).and_then(|p| p.expression.as_ref()).map_or("", |e| &e.source);
        let mut look = Look { eval, at, scoping, old: pieces(old), known: HashMap::new(), found: Vec::new() };
        look.visit_program(program);
        look.found.sort_by_key(|(span, _)| span.start);
        let (mut source, mut refs, mut done) = (String::new(), Vec::new(), 0);
        for (span, found) in &look.found {
            source.push_str(&escaped(code.get(done..span.start as usize).unwrap_or_default()));
            source.push_str(&token(found, &mut refs));
            done = span.end as usize;
        }
        source.push_str(&escaped(code.get(done..).unwrap_or_default()));
        (source, refs)
    });
    let (source, refs) = found.unwrap_or_else(|_| (escaped(typed), Vec::new()));
    Expression { source, refs, enabled: true }
}

/// What is saved in the place of a name.
fn token(found: &Found, refs: &mut Vec<Option<Thing>>) -> String {
    match found {
        Found::Thing(thing) => {
            let place = refs.iter().position(|r| *r == Some(*thing)).unwrap_or(refs.len());
            if place == refs.len() {
                refs.push(Some(*thing));
            }
            format!("@{place}")
        }
        Found::Kind(family, kind) => format!("@{}", names::kind_word(*family, kind)),
        Found::Value(word) => format!("@{word}"),
    }
}

/// The code as he sees it, with the names things have now.
pub fn shown(project: &Project, code: &Expression) -> String {
    let one = |piece: Piece<'_>| match piece {
        Piece::Code(code) => code.to_owned(),
        Piece::Word(word) => quoted(app_labels::text(word)),
        Piece::Ref(n) => match code.refs.get(n).copied().flatten() {
            Some(thing) => quoted(&unique_name(project, thing)),
            // It was deleted, and its name with it.
            None => "null".to_owned(),
        },
    };
    pieces(&code.source).into_iter().map(one).collect()
}

/// The code that reads `to`, for an expression on `at`: what he gets when he points at a value. `component` = the
/// number he pointed at, used when `at` is a single number. `None` when code can not read it.
pub fn address(eval: &Eval<'_>, at: &Address, to: &Address, component: Option<usize>) -> Option<String> {
    let project = eval.project();
    let prop = project.prop(to)?;
    crate::host::sort_in_code(&prop.base)?;
    let key = to.param.as_str();
    let mut code = match to.owner {
        Thing::Item(id) => {
            let holder = project.holder(id)?;
            let (family, _) = project.items(holder)?.get(id)?;
            let own_graph = matches!(at.owner, Thing::Item(own) if project.holder(own) == Some(holder));
            let before = if own_graph { String::new() } else { place(eval, at, holder)? };
            format!("{before}{}({})", family.code(), quoted(&unique_name(project, to.owner)))
        }
        owner => {
            let before = place(eval, at, owner)?;
            match (owner, AE_WORDS.iter().find(|(k, _)| *k == key)) {
                (Thing::Layer(_), Some((_, word))) => {
                    return Some(with_part(format!("{before}{word}"), at, prop, eval, component));
                }
                _ => format!("{before}param"),
            }
        }
    };
    let name = names::unique(&names::values(project, to.owner), &key.to_owned()).unwrap_or_else(|| key.to_owned());
    code.push_str(&format!("({})", quoted(&name)));
    Some(with_part(code, at, prop, eval, component))
}

/// Code name of a layer's value, and how After Effects writes it.
const AE_WORDS: &[(&str, &str)] = &[
    ("anchor", "transform.anchorPoint"),
    ("position", "transform.position"),
    ("scale", "transform.scale"),
    ("rotation", "transform.rotation"),
    ("opacity", "transform.opacity"),
    ("volume", "volume"),
    ("text", "text.sourceText"),
];

fn with_part(code: String, at: &Address, to: &app_project::Prop, eval: &Eval<'_>, component: Option<usize>) -> String {
    let own = eval.project().prop(at).map_or(1, |p| p.base.numbers().len());
    match component {
        Some(n) if to.base.numbers().len() > 1 && own < 2 => format!("{code}[{n}]"),
        _ => code,
    }
}

/// `thisComp.layer("Box").` or nothing when it is where the code is.
fn place(eval: &Eval<'_>, at: &Address, holder: Thing) -> Option<String> {
    let project = eval.project();
    let own = eval.layer_of(at.owner);
    if matches!((holder, own), (Thing::Layer(a), Some(b)) if a == b) {
        return Some(String::new());
    }
    let name = quoted(&unique_name(project, holder));
    let word = match holder {
        Thing::Layer(_) => "layer",
        Thing::Mask(_) => "mask",
        Thing::Graph(_) => return Some(format!("nodes({name}).")),
        _ => return None,
    };
    let comp = project.comp_of(holder)?;
    let here = project.comp_of(own.map_or(at.owner, Thing::Layer));
    let comp = match here.is_some_and(|h| h.id == comp.id) {
        true => "thisComp".to_owned(),
        false => format!("comp({})", quoted(&unique_name(project, Thing::Comp(comp.id)))),
    };
    Some(format!("{comp}.{word}({name})."))
}

/// A fault in his words.
pub fn fault_text(fault: &Fault) -> String {
    let key = format!("fault.{}", fault.name());
    let text = app_labels::text(&key);
    let Fault::Code { detail, line, .. } = fault else { return text.to_owned() };
    let text = text.replace("{}", detail);
    match line {
        Some(line) if *line > 1 => {
            format!("{text} ({})", app_labels::text("fault.line").replace("{}", &line.to_string()))
        }
        _ => text,
    }
}

fn quoted(name: &str) -> String {
    serde_json::Value::from(name).to_string()
}

/// Its name; with a number behind it when others beside it have the same one.
fn unique_name(project: &Project, thing: Thing) -> String {
    let list = match thing {
        Thing::Comp(_) => names::comps(project),
        Thing::Graph(_) => names::graphs(project),
        Thing::Layer(_) => project.comp_of(thing).map_or(Vec::new(), |c| names::layers(project, c)),
        Thing::Mask(_) => project.comp_of(thing).map_or(Vec::new(), |c| names::masks(project, c)),
        Thing::Item(id) => {
            let home = project.holder(id).and_then(|h| Some((h, project.items(h)?.get(id)?.0)));
            home.map_or(Vec::new(), |(holder, family)| names::parts(project, holder, family))
        }
        Thing::Track(_) | Thing::Media(_) | Thing::Marker(_) | Thing::Group(_) | Thing::Bin(_) | Thing::SmartBin(_) => {
            Vec::new()
        }
    };
    names::unique(&list, &thing).unwrap_or_else(|| app_labels::thing(project, thing))
}

/// What a piece of code stands for, as far as it can be told without running it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Thing(Thing),
    /// A part of this kind, on a layer that is not known yet.
    Kind(Family, &'static str),
}

struct Look<'c> {
    eval: &'c Eval<'c>,
    at: &'c Address,
    scoping: &'c Scoping,
    /// What was saved before.
    old: Vec<Piece<'c>>,
    /// `const box = thisComp.layer("Box")`, when it is never changed.
    known: HashMap<SymbolId, Place>,
    found: Vec<(Span, Found)>,
}

impl Look<'_> {
    fn project(&self) -> &Project {
        self.eval.project()
    }

    /// The layer or comp the code is about when it names none.
    fn own(&self, word: &str) -> Option<Place> {
        let layer = self.eval.layer_of(self.at.owner).map(Thing::Layer);
        let thing = match word {
            "thisLayer" => layer,
            "thisComp" => self.project().comp_of(layer.unwrap_or(self.at.owner)).map(|c| Thing::Comp(c.id)),
            _ => None,
        };
        thing.map(Place::Thing)
    }

    fn place(&self, it: &Js<'_>) -> Option<Place> {
        match it.without_parentheses() {
            Js::Identifier(id) => {
                let symbol = id.reference_id.get().and_then(|r| self.scoping.get_reference(r).symbol_id());
                match symbol {
                    Some(symbol) => self.known.get(&symbol).copied(),
                    None => self.own(id.name.as_str()),
                }
            }
            Js::StaticMemberExpression(it) if it.property.name == "transform" => self.place(&it.object),
            Js::CallExpression(call) => match self.named(call)? {
                Found::Thing(thing) => Some(Place::Thing(thing)),
                Found::Kind(family, kind) => Some(Place::Kind(family, kind)),
                Found::Value(_) => None,
            },
            _ => None,
        }
    }

    /// What a call with one name in it asks for.
    fn named(&self, call: &CallExpression<'_>) -> Option<Found> {
        let [Argument::StringLiteral(name)] = call.arguments.as_slice() else { return None };
        let name = name.value.as_str()?;
        let (from, word) = match call.callee.without_parentheses() {
            Js::Identifier(id) if self.place(&call.callee).is_none() => {
                let his = id.reference_id.get().and_then(|r| self.scoping.get_reference(r).symbol_id()).is_some();
                if his {
                    return None;
                }
                (None, id.name.as_str())
            }
            Js::StaticMemberExpression(it) => (Some(self.place(&it.object)), it.property.name.as_str()),
            // effect("Blur")("Radius")
            callee => return self.value(self.place(callee)?, name),
        };
        if word == "param" {
            let from = from.unwrap_or_else(|| self.own("thisLayer"));
            return self.value(from?, name);
        }
        let holder = |own: &str| match from.unwrap_or_else(|| self.own(own)) {
            Some(Place::Thing(thing)) => Some(thing),
            _ => None,
        };
        let project = self.project();
        let list = match (word, from) {
            ("comp", None) => names::comps(project),
            ("nodes", None) => names::graphs(project),
            ("layer" | "mask", Some(_)) => {
                let Some(Thing::Comp(comp)) = holder("") else { return None };
                let comp = project.comp(comp)?;
                if word == "layer" { names::layers(project, comp) } else { names::masks(project, comp) }
            }
            _ => {
                let family = Family::ALL.into_iter().find(|f| f.code() == word)?;
                let own_graph =
                    || self.project().holder(if let Thing::Item(id) = self.at.owner { id } else { return None });
                let holder = if word == "node" && from.is_none() { own_graph() } else { holder("thisLayer") };
                let Some(holder) = holder else {
                    // On a layer that is only known when it runs: the first of this kind there.
                    return names::find(&names::kinds(family), name).map(|k| Found::Kind(family, k.what));
                };
                names::parts(project, holder, family)
            }
        };
        names::find(&list, name).map(|n: &Named<Thing>| Found::Thing(n.what))
    }

    fn value(&self, of: Place, name: &str) -> Option<Found> {
        let list = match of {
            Place::Thing(owner) => names::values(self.project(), owner),
            Place::Kind(family, kind) => names::values_of_kind(family, kind),
        };
        let one = names::find(&list, name)?;
        // Two that show at different times can have the same name: it stays the one it was.
        let was = |n: &&Named<String>| n.word.as_deref().is_some_and(|w| self.old.contains(&Piece::Word(w)));
        let one = list.iter().filter(|n| n.text == one.text).find(was).unwrap_or(one);
        one.word.clone().filter(|w| can_be_word(w)).map(Found::Value)
    }
}

enum Found {
    Thing(Thing),
    Kind(Family, &'static str),
    /// The word for a value.
    Value(String),
}

impl<'a> Visit<'a> for Look<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let (Some(found), Some(Argument::StringLiteral(name))) = (self.named(it), it.arguments.first()) {
            self.found.push((name.span, found));
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(id), Some(value)) = (&it.id, &it.init)
            && let (Some(symbol), Some(place)) = (id.symbol_id.get(), self.place(value))
            && !self.scoping.symbol_is_mutated(symbol)
        {
            self.known.insert(symbol, place);
        }
        walk::walk_variable_declarator(self, it);
    }
}
