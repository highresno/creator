//! From what he types to what is saved, and back. A name in his code becomes the id of what it names now, a word of the
//! app (`"Radius"`) becomes its code name, and the editor turns both into the names of the day.
//!
//! A name that is not in the brackets itself (`["Box", "Ball"].map(n => thisComp.layer(n))`) is saved as a text that is
//! always the name of the day. Only one that is put together while the code runs (`"Box " + i`) can not follow.

use crate::names::{self, Named};
use crate::parse::parsed;
use crate::tokens::{Piece, can_be_word, escaped, pieces};
use app_project::{Address, Eval, Expression, Family, Fault, LayerId, Project, Thing};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression as Js, VariableDeclarator};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;
use std::collections::HashMap;

/// What to save for code he typed on the value `at`. Code that can not be read is saved as it is.
pub fn written(eval: &Eval<'_>, at: &Address, typed: &str) -> Expression {
    let typed = typed.trim();
    let project = eval.project();
    let old = project.prop(at).and_then(|p| p.expression.as_ref()).map_or("", |e| &e.source);
    let (old, own, known) = (pieces(old), eval.layer_of(at.owner), HashMap::new());
    let found = parsed(typed, |program, scoping, code| {
        let (found, texts, open) = (Vec::new(), Vec::new(), Vec::new());
        let mut look = Look { project, own, at, scoping, old, known, found, texts, open };
        look.visit_program(program);
        look.say();
        look.found.sort_by_key(|(span, _)| span.start);
        let (mut source, mut refs, mut done) = (String::new(), Vec::new(), 0);
        for (span, found) in &look.found {
            source.push_str(&escaped(&code.typed(done..span.start as usize)));
            source.push_str(&token(found, &mut refs));
            done = span.end as usize;
        }
        source.push_str(&escaped(&code.typed(done..code.text.len())));
        (source, refs)
    });
    let (source, refs) = found.unwrap_or_else(|_| (escaped(typed), Vec::new()));
    Expression::new(source, refs)
}

/// What is saved in the place of a name.
fn token(found: &Found, refs: &mut Vec<Option<Thing>>) -> String {
    match found {
        Found::Thing(thing) => format!("@{}", place_of(*thing, refs)),
        Found::SaidThing(thing) => format!("@={}", place_of(*thing, refs)),
        Found::Said(word) => format!("@={word}"),
        Found::Kind(family, kind) => format!("@{}", names::kind_word(*family, kind)),
        Found::Value(word) => format!("@{word}"),
    }
}

fn place_of(thing: Thing, refs: &mut Vec<Option<Thing>>) -> usize {
    refs.iter().position(|r| *r == Some(thing)).unwrap_or_else(|| {
        refs.push(Some(thing));
        refs.len() - 1
    })
}

/// The code on the value `at` as he sees it, with the names things have now. A layer that is in another comp now
/// (pre-compose) is no longer in `thisComp`, so it says which: what he reads can always be written again.
pub fn shown(project: &Project, at: &Address, code: &Expression) -> String {
    let home = |thing: Thing| project.comp_of(thing).map(|c| c.id);
    let own = home(at.owner);
    let mut out = String::new();
    for piece in pieces(&code.source) {
        if let Piece::Ref(n) = piece
            && let Some(thing @ (Thing::Layer(_) | Thing::Mask(_))) = code.refs.get(n).copied().flatten()
            && let (Some(there), Some(own)) = (home(thing), own)
            && there != own
            && let Some((before, call)) = out.rsplit_once("thisComp")
            && matches!(call.split_whitespace().collect::<String>().as_str(), ".layer(" | ".mask(")
            && !before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
        {
            let comp = quoted(&names::unique_name(project, Thing::Comp(there)));
            out = format!("{before}comp({comp}){call}");
        }
        out.push_str(&seen(project, code, piece));
    }
    out
}

fn seen(project: &Project, code: &Expression, piece: Piece<'_>) -> String {
    let one = |piece: Piece<'_>| match piece {
        Piece::Code(code) => code.to_owned(),
        Piece::Word(word) | Piece::SaidWord(word) => quoted(app_labels::text(word)),
        Piece::Ref(n) | Piece::SaidRef(n) => match code.refs.get(n).copied().flatten() {
            Some(thing) => quoted(&names::unique_name(project, thing)),
            // It was deleted, and its name with it.
            None => "null".to_owned(),
        },
    };
    one(piece)
}

/// The code that reads `to`, for an expression on `at`: what he gets when he points at a value. `component` = the
/// number he pointed at. It is all that is read when `at` is a single number, and else when the code is `amid` other
/// code: by itself a pair follows a pair. `None` when code can not read it.
pub fn address(eval: &Eval<'_>, at: &Address, to: &Address, component: Option<usize>, amid: bool) -> Option<String> {
    let project = eval.project();
    let prop = project.prop(to)?;
    crate::host::sort_in_code(&prop.base)?;
    let key = to.param.as_str();
    let part = component.filter(|_| amid || project.prop(at).is_none_or(|p| p.base.numbers().len() < 2));
    let mut code = match to.owner {
        Thing::Item(id) => {
            let holder = project.holder(id)?;
            let (family, _) = project.items(holder)?.get(id)?;
            let own_graph = matches!(at.owner, Thing::Item(own) if project.holder(own) == Some(holder));
            let before = if own_graph { String::new() } else { place(eval, at, holder)? };
            format!("{before}{}({})", family.code(), quoted(&names::unique_name(project, to.owner)))
        }
        owner => {
            let before = place(eval, at, owner)?;
            match (owner, names::LAYER_WORDS.iter().find(|(k, _)| *k == key)) {
                (Thing::Layer(_), Some((_, word))) => {
                    return Some(with_part(format!("{before}{word}"), prop, part));
                }
                _ => format!("{before}param"),
            }
        }
    };
    let name = names::unique(&names::values(project, to.owner), &key.to_owned()).unwrap_or_else(|| key.to_owned());
    code.push_str(&format!("({})", quoted(&name)));
    Some(with_part(code, prop, part))
}

/// The code for a value that follows `to`, when he pulls a line from the one to the other. From a pair to one number of
/// another pair: only that number follows, and the other one stays his own.
pub fn following(eval: &Eval<'_>, at: &Address, to: &Address, component: Option<usize>) -> Option<String> {
    let parts = |at: &Address| eval.project().prop(at).map_or(0, |p| p.base.numbers().len());
    match (parts(at), parts(to), component) {
        (2, 2, Some(part)) => {
            let code = address(eval, at, to, component, true)?;
            Some(if part == 0 { format!("[{code}, value[1]]") } else { format!("[value[0], {code}]") })
        }
        (2, 1, _) => address(eval, at, to, None, true).map(|code| format!("[{code}, {code}]")),
        (1, 2, None) => address(eval, at, to, Some(0), true),
        _ => address(eval, at, to, component, false),
    }
}

fn with_part(code: String, to: &app_project::Prop, part: Option<usize>) -> String {
    match part {
        Some(n) if to.base.numbers().len() > 1 => format!("{code}[{n}]"),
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
    let name = quoted(&names::unique_name(project, holder));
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
        false => format!("comp({})", quoted(&names::unique_name(project, Thing::Comp(comp.id)))),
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

/// What a piece of code stands for, as far as it can be told without running it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Thing(Thing),
    /// A part of this kind, on a layer that is not known yet.
    Kind(Family, &'static str),
}

struct Look<'c> {
    project: &'c Project,
    /// The layer the code is about.
    own: Option<LayerId>,
    at: &'c Address,
    scoping: &'c Scoping,
    /// What was saved before.
    old: Vec<Piece<'c>>,
    /// `const box = thisComp.layer("Box")`, when it is never changed.
    known: HashMap<SymbolId, Place>,
    found: Vec<(Span, Found)>,
    /// Every text in the code.
    texts: Vec<(Span, String)>,
    /// What is asked for by a name that is only known while the code runs: `layer`, `effect`, `param`.
    open: Vec<String>,
}

impl Look<'_> {
    /// The layer or comp the code is about when it names none.
    fn own(&self, word: &str) -> Option<Place> {
        let layer = self.own.map(Thing::Layer);
        let thing = match word {
            "thisLayer" => layer,
            "thisComp" => self.project.comp_of(layer.unwrap_or(self.at.owner)).map(|c| Thing::Comp(c.id)),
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
                _ => None,
            },
            _ => None,
        }
    }

    /// What a call with one name in it asks for.
    fn named(&self, call: &CallExpression<'_>) -> Option<Found> {
        let [name] = call.arguments.as_slice() else { return None };
        self.called(call, &written_out(name.as_expression()?)?)
    }

    /// What this call asks for when `name` is in the brackets.
    fn called(&self, call: &CallExpression<'_>, name: &str) -> Option<Found> {
        let (from, word) = match call.callee.without_parentheses() {
            Js::Identifier(id) if self.place(&call.callee).is_none() => {
                let his = id.reference_id.get().and_then(|r| self.scoping.get_reference(r).symbol_id()).is_some();
                if his {
                    return None;
                }
                (None, id.name.as_str())
            }
            Js::StaticMemberExpression(it) => (Some(self.place(&it.object)), it.property.name.as_str()),
            Js::ComputedMemberExpression(it) if matches!(it.expression, Js::StringLiteral(_)) => {
                let Js::StringLiteral(word) = &it.expression else { return None };
                (Some(self.place(&it.object)), word.value.as_str()?)
            }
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
        let project = self.project;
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
                    || self.project.holder(if let Thing::Item(id) = self.at.owner { id } else { return None });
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
            Place::Thing(owner) => names::values(self.project, owner),
            Place::Kind(family, kind) => names::values_of_kind(family, kind),
        };
        let one = names::find(&list, name)?;
        // Two that show at different times can have the same name: it stays the one it was.
        let was = |n: &&Named<String>| n.word.as_deref().is_some_and(|w| self.old.contains(&Piece::Word(w)));
        let one = list.iter().filter(|n| n.text == one.text).find(was).unwrap_or(one);
        one.word.clone().filter(|w| can_be_word(w)).map(Found::Value)
    }

    /// A name goes into this call that is not written in its brackets, or it is not known on what.
    fn leave_open(&mut self, call: &CallExpression<'_>) {
        let word = match call.callee.without_parentheses() {
            Js::Identifier(id) => id.name.as_str(),
            Js::StaticMemberExpression(it) => it.property.name.as_str(),
            // effect(name)(name)
            _ => "param",
        };
        self.open.push(word.to_owned());
    }

    /// The texts that are names of what is left open: they stay the names of the day.
    fn say(&mut self) {
        if self.open.is_empty() {
            return;
        }
        let texts = std::mem::take(&mut self.texts);
        for (span, text) in texts {
            if self.found.iter().all(|(other, _)| other.start != span.start)
                && let Some(found) = self.open.iter().find_map(|word| self.said(word, &text))
            {
                self.found.push((span, found));
            }
        }
    }

    fn said(&self, word: &str, name: &str) -> Option<Found> {
        let project = self.project;
        let here = project.comp_of(self.own.map_or(self.at.owner, Thing::Layer));
        let comps = || here.into_iter().chain(project.comps());
        let thing = |list: Vec<Named<Thing>>| {
            let exact = list.iter().any(|n| n.text == name) || name.contains('#');
            names::find(&list, name).filter(|_| exact).map(|n| Found::SaidThing(n.what))
        };
        match word {
            "comp" => return thing(names::comps(project)),
            "nodes" => return thing(names::graphs(project)),
            "layer" => return comps().find_map(|c| thing(names::layers(project, c))),
            "mask" => return comps().find_map(|c| thing(names::masks(project, c))),
            _ => {}
        }
        if let Some(family) = Family::ALL.into_iter().find(|f| f.code() == word) {
            let holders = comps().flat_map(|c| {
                c.layers().map(|l| Thing::Layer(l.id)).chain(c.masks().map(|m| Thing::Mask(m.id))).collect::<Vec<_>>()
            });
            let own = |holder| {
                let list = names::parts(project, holder, family);
                // One without a name of its own is called what its kind is called.
                let own = |n: &Named<Thing>| matches!(n.what, Thing::Item(id) if project.item(id).is_some_and(|i| i.name.is_some()));
                thing(list.into_iter().filter(own).collect())
            };
            let kind = || names::kinds(family).into_iter().find(|k| k.text == name)?.word.map(Found::Said);
            return kind().or_else(|| holders.chain(project.graphs().map(|g| Thing::Graph(g.id))).find_map(own));
        }
        names::every_value(project, here.map(AsRef::as_ref)).into_iter().find(|v| v.text == name)?.word.map(Found::Said)
    }
}

enum Found {
    Thing(Thing),
    Kind(Family, &'static str),
    /// The word for a value.
    Value(String),
    /// The name itself, for a text that is used as one somewhere else.
    SaidThing(Thing),
    Said(String),
}

/// The text in the code, when all of it is there.
fn written_out(it: &Js<'_>) -> Option<String> {
    match it.without_parentheses() {
        Js::StringLiteral(text) => text.value.as_str().map(str::to_owned),
        Js::TemplateLiteral(text) if text.expressions.is_empty() => {
            text.quasis.first()?.value.cooked.as_ref()?.as_str().map(str::to_owned)
        }
        _ => None,
    }
}

impl<'a> Visit<'a> for Look<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        let found = self.named(it);
        match (found, it.arguments.first()) {
            (Some(found), Some(name)) => self.found.push((name.span(), found)),
            (None, Some(_)) => self.leave_open(it),
            _ => {}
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

    fn visit_expression(&mut self, it: &Js<'a>) {
        if let Some(text) = written_out(it)
            && !matches!(it, Js::ParenthesizedExpression(_))
        {
            self.texts.push((it.span(), text));
        }
        walk::walk_expression(self, it);
    }
}
