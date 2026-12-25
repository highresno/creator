//! The list of what can be added to a graph: everything, or only what fits on a wire he let go of. The same list
//! opens to swap nodes for something else.

use super::canvas::Dropped;
use app_commands::nodes::{Offer, OfferOf};
use app_labels::find::{mended, names_of, with_number};
use app_project::SwapTo;
use app_project::graph::kind;
use app_project::schema::label_key;
use app_project::{Family, Name, Thing};
use app_ui_kit::icons::of_part;
use app_ui_kit::search_box::{Found, Hang, Hit, SearchBox};
use app_ui_kit::{Context, Desk, Pos2};

pub(super) struct Palette {
    search: SearchBox,
    rows: Vec<Entry>,
    /// Where on the canvas he was when it opened.
    at: Option<[f64; 2]>,
    /// What stands in the empty field.
    hint: &'static str,
}

struct Entry {
    what: Chosen,
    name: String,
    /// Where its other names are.
    label: Option<String>,
    about: String,
    icon: String,
    kind: Option<&'static str>,
}

enum Chosen {
    Add(Box<Offer>),
    Swap(SwapTo),
}

impl Palette {
    pub fn all(desk: &Desk, on_screen: Pos2) -> Self {
        let rows = desk.app.offers(None).into_iter().map(|o| entry(desk, o)).collect();
        Self {
            search: SearchBox::at(Hang::Icon(on_screen)),
            rows,
            at: desk.app.session.nodes.pointer,
            hint: "nodes.add",
        }
    }

    pub fn for_wire(desk: &Desk, on_screen: Pos2, dropped: &Dropped) -> Self {
        let rows = desk.app.offers(Some(&dropped.from)).into_iter().map(|o| entry(desk, o)).collect();
        Self { search: SearchBox::at(Hang::Icon(on_screen)), rows, at: Some(dropped.at), hint: "nodes.add_fitting" }
    }

    pub fn swap(desk: &Desk, on_screen: Pos2) -> Self {
        let rows = desk.app.swap_offers().into_iter().map(|(of, to)| {
            let (name, label, about, icon) = words(desk, &of, None);
            Entry { what: Chosen::Swap(to), name, label, about, icon, kind: None }
        });
        Self { search: SearchBox::at(Hang::Icon(on_screen)), rows: rows.collect(), at: None, hint: "nodes.swap_with" }
    }

    /// `false` = it is done.
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) -> bool {
        let rows = &self.rows;
        match self.search.show(ctx, app_labels::text(self.hint), |typed| hits(rows, typed)) {
            Found::Looking | Found::Again | Found::Marked(_) => return true,
            Found::Closed => {}
            Found::Chosen(code) => {
                if let Some(row) = code.parse().ok().and_then(|n: usize| self.rows.get(n)) {
                    self.choose(desk, &row.what);
                }
            }
        }
        false
    }

    fn choose(&self, desk: &mut Desk, what: &Chosen) {
        let done = match what {
            Chosen::Swap(to) => desk.app.swap_nodes(to),
            Chosen::Add(offer) => {
                let (what, pulled) = (offer.what.clone(), offer.pulled.clone());
                // Over the list the pointer is not on the canvas, but it was. What he adds hangs on it until he clicks.
                desk.app.session.nodes.pointer = self.at;
                desk.app.typed_number = with_number(&self.search.words).1;
                desk.app.add_to_graph(what, pulled)
            }
        };
        desk.check(done);
    }
}

fn entry(desk: &Desk, offer: Offer) -> Entry {
    let (name, label, about, icon) = words(desk, &offer.of, offer.socket.as_ref());
    let kind = if let OfferOf::Kind(kind) = offer.of { Some(kind) } else { None };
    Entry { what: Chosen::Add(Box::new(offer)), name, label, about, icon, kind }
}

/// What it is called, the label with its other names, what it is, and its icon.
fn words(desk: &Desk, of: &OfferOf, socket: Option<&Name>) -> (String, Option<String>, String, String) {
    let icon = |kind: &str| of_part(Family::Node, kind);
    let plain = |key: String, about: &str, icon: String| {
        (app_labels::text(&key).to_owned(), Some(key), app_labels::text(about).to_owned(), icon)
    };
    let (name, label, about, icon) = match of {
        OfferOf::Kind(kind) => {
            let command = format!("command.nodes.add_{kind}");
            let (name, about) = (app_labels::text(&label_key(Family::Node, kind)).to_owned(), "category.node");
            (name, Some(command), app_labels::text(about).to_owned(), icon(kind))
        }
        OfferOf::Repeat => {
            let name = app_labels::text("nodes.repeat").to_owned();
            let about = app_labels::text("category.node").to_owned();
            (name, Some("command.nodes.add_repeat".to_owned()), about, icon(kind::REPEAT_IN))
        }
        OfferOf::Group(graph) => {
            let project = desk.app.store.project();
            let is_group = project.graph(*graph).is_some_and(|g| g.is_group());
            let about = if is_group { "node.group" } else { "name.graph" };
            let name = app_labels::thing(project, Thing::Graph(*graph));
            (name, None, app_labels::text(about).to_owned(), icon(kind::GROUP))
        }
        OfferOf::Library(number) => {
            let name = desk.app.library.get(number).map(|k| k.name()).unwrap_or_default();
            (name, None, app_labels::text("nodes.library").to_owned(), icon(kind::GROUP))
        }
        OfferOf::NewGroup => plain("nodes.new_group".to_owned(), "node.group", icon(kind::GROUP)),
        OfferOf::Input(name) => {
            let about = app_labels::text("node.in").to_owned();
            (app_labels::name(name, None), None, about, icon(kind::IN))
        }
        OfferOf::NewInput => plain("nodes.new_input".to_owned(), "node.in", icon(kind::IN)),
        OfferOf::LayerPicture => plain("nodes.layer_picture".to_owned(), "category.node", icon(kind::IN)),
    };
    let about = match socket {
        Some(socket) => format!("{about} \u{b7} {}", app_labels::name(socket, None)),
        None => about,
    };
    (name, label, about, icon)
}

/// When nothing is called what he typed he may have got a letter wrong.
fn hits(rows: &[Entry], typed: &str) -> Vec<Hit> {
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

/// In the order they are offered, the best fit first.
fn fitting(rows: &[Entry], typed: &str) -> Vec<Hit> {
    let amount = |row: &Entry| row.kind.and_then(|kind| crate::search::amount(kind, typed));
    let one = |row: &Entry, typed: &str| {
        let own = app_labels::find::fits(&row.name, typed).map(|n| n + 10);
        own.max(row.label.as_ref().and_then(|key| app_labels::find::score(key, typed)))
    };
    let fit = |row: &Entry| one(row, typed).max(amount(row).and_then(|(words, _)| one(row, words)));
    let mut found: Vec<_> = rows.iter().enumerate().filter_map(|(n, row)| Some((fit(row)?, n, row))).collect();
    if !typed.trim().is_empty() {
        found.sort_by_key(|(fit, ..)| std::cmp::Reverse(*fit));
    }
    let hit = |(_, n, row): (u32, usize, &Entry)| Hit {
        code: n.to_string(),
        icon: row.icon.clone(),
        name: row.name.clone(),
        about: amount(row).map_or_else(|| row.about.clone(), |(_, says)| says),
        ..Hit::default()
    };
    found.into_iter().map(hit).collect()
}
