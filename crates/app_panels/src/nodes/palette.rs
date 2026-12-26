//! The list of what can be added to a graph: everything, or only what fits on a wire he let go of. It is sorted into
//! categories he can look through, and what he types is looked for in all of them. The same list opens to swap nodes for
//! something else. For a wire each node is there once, on the socket it is most likely meant for; the others are found by
//! their names.

use super::canvas::Dropped;
use crate::assets::folder_path;
use app_commands::nodes::{Offer, OfferOf, Pulled};
use app_labels::find::{mended, names_of, with_number};
use app_project::graph::kind;
use app_project::schema::{self, label_key};
use app_project::{Family, SwapTo, Thing};
use app_ui_kit::icons::of_part;
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2};
use std::collections::BTreeSet;

pub(super) struct Palette {
    id: Id,
    rows: Vec<Entry>,
    /// Where on the canvas he was when it opened.
    at: Option<[f64; 2]>,
}

struct Entry {
    what: Chosen,
    name: String,
    /// Where its other names are.
    label: Option<String>,
    category: &'static str,
    /// The socket of it that the wire goes on, when there are several.
    socket: Option<String>,
    /// That it is for the socket the wire is most likely meant for. Only those are there to look through.
    is_natural: bool,
    /// What stands to the right: the socket, or that it comes from the library.
    note: String,
    icon: String,
    /// It fits as it is. Those come first.
    near: bool,
    /// The folder it lies in in his library. It stands there instead of in its category.
    folder: Option<String>,
    /// Where it stands in its category: the lowest first.
    place: usize,
    /// The kind of node it adds.
    kind: &'static str,
}

enum Chosen {
    Add(Box<Offer>),
    Swap(SwapTo),
}

impl Palette {
    fn open(
        ctx: &Context,
        desk: &Desk,
        (on_screen, hint): (Pos2, &'static str),
        at: Option<[f64; 2]>,
        rows: Vec<Entry>,
    ) -> Self {
        let id = super::floating_id(desk, "add_node");
        menu::open_to_add(ctx, id, on_screen, app_labels::text(hint));
        Self { id, rows, at }
    }

    pub fn all(ctx: &Context, desk: &Desk, on_screen: Pos2) -> Self {
        let rows = desk.app.offers(None).into_iter().map(|o| offered(desk, o)).collect();
        Self::open(ctx, desk, (on_screen, "nodes.add"), desk.app.session.nodes.pointer, rows)
    }

    pub fn for_wire(ctx: &Context, desk: &Desk, on_screen: Pos2, dropped: &Dropped) -> Self {
        let rows = one_of_a_name(desk.app.offers(Some(&dropped.from)));
        let rows = rows.into_iter().map(|o| offered(desk, o)).collect();
        Self::open(ctx, desk, (on_screen, "nodes.add_fitting"), Some(dropped.at), rows)
    }

    pub fn swap(ctx: &Context, desk: &Desk, on_screen: Pos2) -> Self {
        let rows = desk.app.swap_offers().into_iter().map(|(of, to)| entry(desk, &of, Chosen::Swap(to)));
        Self::open(ctx, desk, (on_screen, "nodes.swap_with"), None, rows.collect())
    }

    /// `false` = it is done.
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) -> bool {
        let (rows, mut chosen, mut number) = (&self.rows, None, None);
        menu::searched(ctx, self.id, |m, typed| {
            number = with_number(typed).1;
            chosen = if typed.trim().is_empty() { browse(m, rows) } else { found(m, rows, typed) };
        });
        let Some(row) = chosen else { return menu::is_open(ctx, self.id) };
        menu::close(ctx);
        self.choose(desk, &row.what, number);
        false
    }

    fn choose(&self, desk: &mut Desk, what: &Chosen, number: Option<f64>) {
        let done = match what {
            Chosen::Swap(to) => desk.app.swap_nodes(to),
            Chosen::Add(offer) => {
                let (what, pulled) = (offer.what.clone(), offer.pulled.clone());
                // Over the list the pointer is not on the canvas, but it was. What he adds hangs on it until he clicks.
                desk.app.session.nodes.pointer = self.at;
                desk.app.typed_number = number;
                desk.app.add_to_graph(what, pulled)
            }
        };
        desk.check(done);
    }
}

/// The categories that have something, each with its nodes beside it.
fn browse<'a>(m: &mut Menu<'_>, rows: &'a [Entry]) -> Option<&'a Entry> {
    let mut chosen = None;
    let mut has_nodes = false;
    for category in schema::categories() {
        let fits = |r: &&Entry| r.is_natural && r.folder.is_none() && r.category == category;
        let mut inside: Vec<_> = rows.iter().filter(fits).collect();
        if inside.is_empty() {
            continue;
        }
        inside.sort_by_key(|row| (!row.near, row.place));
        // What he made himself and what only keeps order stand apart from the nodes that do something.
        let is_apart = matches!(category, "group" | "layout");
        if is_apart && has_nodes {
            m.line();
        }
        has_nodes = !is_apart;
        let label = format!("category.{category}");
        m.submenu(&Row { words: app_labels::text(&label), icon: Some(&label), ..Row::default() }, |m| {
            for row in inside {
                let look = Row { words: &row.name, icon: Some(&row.icon), about: &row.note, ..Row::default() };
                if m.row(&look) == Pointed::Chosen {
                    chosen = Some(row);
                }
            }
        });
    }
    let folders: BTreeSet<&String> = rows.iter().filter(|r| r.is_natural).filter_map(|r| r.folder.as_ref()).collect();
    if !folders.is_empty() {
        m.line();
    }
    for folder in folders {
        let is_loose = folder.is_empty();
        let words = if is_loose { app_labels::text("editor.assets") } else { folder };
        let icon = if is_loose { "panel_assets" } else { "bin" };
        m.submenu(&Row { words, icon: Some(icon), ..Row::default() }, |m| {
            for row in rows.iter().filter(|r| r.is_natural && r.folder.as_ref() == Some(folder)) {
                let look = Row { words: &row.name, icon: Some(&row.icon), about: &row.note, ..Row::default() };
                if m.row(&look) == Pointed::Chosen {
                    chosen = Some(row);
                }
            }
        });
    }
    chosen
}

/// What he typed, in all categories.
fn found<'a>(m: &mut Menu<'_>, rows: &'a [Entry], typed: &str) -> Option<&'a Entry> {
    let hits = hits(rows, typed);
    if hits.is_empty() {
        m.row(&Row { words: app_labels::text("search.nothing"), grey: true, ..Row::default() });
    }
    let mut chosen = None;
    for (row, about) in hits {
        if m.row(&Row { words: &row.name, icon: Some(&row.icon), about: &about, ..Row::default() }) == Pointed::Chosen {
            chosen = Some(row);
        }
    }
    chosen
}

/// A Switch has a picture and a number that are both called Off. He could not tell them apart in a list, so only the
/// one that fits the wire best is there.
fn one_of_a_name(offers: Vec<Offer>) -> Vec<Offer> {
    let mut kept: Vec<Offer> = Vec::new();
    let name = |o: &Offer| o.socket.as_ref().map(|s| app_labels::name(s, None));
    // The nearest come first.
    for offer in offers {
        let is_same = |k: &Offer| k.of == offer.of && k.distance < offer.distance && name(k) == name(&offer);
        if offer.is_natural || !kept.iter().any(is_same) {
            kept.push(offer);
        }
    }
    kept
}

fn offered(desk: &Desk, offer: Offer) -> Entry {
    let (of, near, is_natural) = (offer.of.clone(), offer.distance < 2, offer.is_natural);
    let socket = offer.socket.as_ref().map(|s| app_labels::name(s, None));
    let plain = entry(desk, &of, Chosen::Add(Box::new(offer)));
    let note = socket.clone().unwrap_or(plain.note);
    Entry { socket, is_natural, note, near, ..plain }
}

fn entry(desk: &Desk, of: &OfferOf, what: Chosen) -> Entry {
    let text = |key: &str| (app_labels::text(key).to_owned(), Some(key.to_owned()));
    let (kind, (name, label)) = match of {
        OfferOf::Kind(kind) => {
            let name = app_labels::text(&label_key(Family::Node, kind)).to_owned();
            let command = if *kind == kind::IN { "inputs" } else { kind };
            (*kind, (name, Some(format!("command.nodes.add_{command}"))))
        }
        OfferOf::Repeat => {
            let name = app_labels::text("nodes.repeat").to_owned();
            (kind::REPEAT_IN, (name, Some("command.nodes.add_repeat".to_owned())))
        }
        OfferOf::Group(graph) => {
            (kind::GROUP, (app_labels::thing(desk.app.store.project(), Thing::Graph(*graph)), None))
        }
        OfferOf::Library(number) => {
            (kind::GROUP, (desk.app.library.get(number).map(|k| k.name()).unwrap_or_default(), None))
        }
        OfferOf::NewGroup => (kind::GROUP, text("nodes.new_group")),
        OfferOf::Input(name) => (kind::IN, (app_labels::name(name, None), None)),
        OfferOf::NewInput => (kind::IN, text("nodes.new_input")),
        OfferOf::LayerPicture => (kind::IN, text("nodes.layer_picture")),
    };
    let category = schema::item(Family::Node, kind).map_or("", |i| i.category);
    let icon = of_part(Family::Node, kind);
    let kept = if let OfferOf::Library(number) = of { desk.app.library.get(number) } else { None };
    let icon = kept.map_or(icon, |k| crate::assets::kind_icon(k.kind()).to_owned());
    let folder = kept.map(|k| k.about.folder.as_ref().map(|f| folder_path(desk, f)).unwrap_or_default());
    let is_linked = desk.app.session.assets.view.linked;
    let how = app_labels::text(if is_linked { "assets.linked" } else { "assets.own_copy" });
    let note = kept.map(|_| how.to_owned()).unwrap_or_default();
    let is_new = matches!(of, OfferOf::NewGroup | OfferOf::NewInput);
    let place = if is_new { 0 } else { 1 + schema::place_in_category(kind) };
    Entry { what, name, label, category, socket: None, is_natural: true, note, icon, near: true, folder, place, kind }
}

/// When nothing is called what he typed he may have got a letter wrong.
fn hits<'a>(rows: &'a [Entry], typed: &str) -> Vec<(&'a Entry, String)> {
    let found = fitting(rows, typed);
    if !found.is_empty() {
        return found;
    }
    let all = rows.iter().flat_map(|row| names(row).into_iter().chain(row.socket.clone()));
    mended(typed, all).map(|typed| fitting(rows, &typed)).unwrap_or_default()
}

/// The wire decides the value a number he types would go into.
fn sets_main(row: &Entry) -> bool {
    let Chosen::Add(offer) = &row.what else { return false };
    let main = schema::main_value(row.kind).map(|spec| &*spec.key);
    matches!(&offer.pulled, Some(Pulled::From(_, Some((key, _)))) if main == Some(key.as_str()))
}

/// All that it can be found by, but for its socket.
fn names(row: &Entry) -> Vec<String> {
    let others = row.label.iter().flat_map(|key| names_of(key));
    std::iter::once(row.name.clone()).chain(others).collect()
}

/// The best fit first, else in the order they are offered. With where it belongs, or what the number he typed does.
/// Sockets come after what is called that itself: `radius`, or `blur radius`.
fn fitting<'a>(rows: &'a [Entry], typed: &str) -> Vec<(&'a Entry, String)> {
    // What he swaps to keeps its own values.
    let is_new = |row: &Entry| matches!(row.what, Chosen::Add(_));
    let amount = |row: &Entry| is_new(row).then(|| crate::search::amount(row.kind, typed)).flatten();
    let one = |row: &Entry, typed: &str| {
        let own = app_labels::find::fits(&row.name, typed).map(|n| n + 10);
        own.max(row.label.as_ref().and_then(|key| app_labels::find::score(key, typed)))
    };
    let fit = |row: &Entry| one(row, typed).max(amount(row).and_then(|(words, _)| one(row, words)));
    // One of the words must be the socket's own, or the name of a node would list them all.
    let on_socket = |row: &Entry| {
        let socket = row.socket.as_ref()?;
        typed.split_whitespace().find_map(|word| app_labels::find::fits(socket, word))?;
        app_labels::find::score_words(socket, &names(row), typed)
    };
    let rank = |row: &Entry| {
        let own = fit(row).filter(|_| row.is_natural).map(|fit| (true, fit));
        own.or_else(|| on_socket(row).map(|fit| (false, fit)))
    };
    let mut found: Vec<_> = rows.iter().filter_map(|row| Some((rank(row)?, row))).collect();
    found.sort_by_key(|(rank, _)| std::cmp::Reverse(*rank));
    let about = |row: &Entry| {
        let label = format!("category.{}", row.category);
        let category = match row.folder.as_deref() {
            Some("") => app_labels::text("editor.assets").to_owned(),
            Some(folder) => format!("{} \u{b7} {folder}", app_labels::text("editor.assets")),
            None => app_labels::text(&label).to_owned(),
        };
        match amount(row) {
            Some((_, says)) if !sets_main(row) => says,
            _ if row.note.is_empty() => category,
            _ => format!("{category} \u{b7} {}", row.note),
        }
    };
    found.into_iter().map(|(_, row)| (row, about(row))).collect()
}
