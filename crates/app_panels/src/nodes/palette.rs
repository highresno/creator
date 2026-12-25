//! The list of what can be added to a graph: everything, or only what fits on a wire he let go of. It is sorted into
//! categories he can look through, and what he types is looked for in all of them. The same list opens to swap nodes for
//! something else.

use super::canvas::Dropped;
use app_commands::nodes::{Offer, OfferOf};
use app_labels::find::{mended, names_of, with_number};
use app_project::graph::kind;
use app_project::schema::{self, label_key};
use app_project::{Family, SwapTo, Thing};
use app_ui_kit::icons::of_part;
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2};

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
    /// The socket of it that the wire goes on, when there are several, or that it comes from the library.
    note: String,
    icon: String,
    /// It fits as it is. Those come first.
    near: bool,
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
        let rows = desk.app.offers(Some(&dropped.from)).into_iter().map(|o| offered(desk, o)).collect();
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
        let mut inside: Vec<_> = rows.iter().filter(|row| row.category == category).collect();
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

fn offered(desk: &Desk, offer: Offer) -> Entry {
    let (of, near, socket) = (offer.of.clone(), offer.near, offer.socket.clone());
    let plain = entry(desk, &of, Chosen::Add(Box::new(offer)));
    let note = socket.map_or(plain.note.clone(), |s| app_labels::name(&s, None));
    Entry { note, near, ..plain }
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
    let is_library = matches!(of, OfferOf::Library(_));
    let note = if is_library { app_labels::text("nodes.library").to_owned() } else { String::new() };
    let is_new = matches!(of, OfferOf::NewGroup | OfferOf::NewInput);
    let place = if is_new { 0 } else { 1 + schema::place_in_category(kind) };
    Entry { what, name, label, category, note, icon, near: true, place, kind }
}

/// When nothing is called what he typed he may have got a letter wrong.
fn hits<'a>(rows: &'a [Entry], typed: &str) -> Vec<(&'a Entry, String)> {
    let found = fitting(rows, typed);
    if !found.is_empty() {
        return found;
    }
    let names = |row: &Entry| {
        let others = row.label.iter().flat_map(|key| names_of(key));
        std::iter::once(row.name.clone()).chain(others).collect::<Vec<_>>()
    };
    mended(typed, rows.iter().flat_map(names)).map(|typed| fitting(rows, &typed)).unwrap_or_default()
}

/// The best fit first, else in the order they are offered. With where it belongs, or what the number he typed does.
fn fitting<'a>(rows: &'a [Entry], typed: &str) -> Vec<(&'a Entry, String)> {
    // What he swaps to keeps its own values.
    let is_new = |row: &Entry| matches!(row.what, Chosen::Add(_));
    let amount = |row: &Entry| is_new(row).then(|| crate::search::amount(row.kind, typed)).flatten();
    let one = |row: &Entry, typed: &str| {
        let own = app_labels::find::fits(&row.name, typed).map(|n| n + 10);
        own.max(row.label.as_ref().and_then(|key| app_labels::find::score(key, typed)))
    };
    let fit = |row: &Entry| one(row, typed).max(amount(row).and_then(|(words, _)| one(row, words)));
    let mut found: Vec<_> = rows.iter().filter_map(|row| Some((fit(row)?, row))).collect();
    found.sort_by_key(|(fit, _)| std::cmp::Reverse(*fit));
    let about = |row: &Entry| {
        let label = format!("category.{}", row.category);
        let category = app_labels::text(&label);
        match amount(row) {
            Some((_, says)) => says,
            None if row.note.is_empty() => category.to_owned(),
            None => format!("{category} \u{b7} {}", row.note),
        }
    };
    found.into_iter().map(|(_, row)| (row, about(row))).collect()
}
