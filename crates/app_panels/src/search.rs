//! Search over every command. The ONLY way to add effects.

use crate::media::kind_icon;
use app_commands::assets::AssetPlace;
use app_commands::keys::Panel;
use app_commands::media::{Entry, short_time};
use app_commands::{Command, Notice, ViewRequest};
use app_labels::find::{is_whole, mended, names_of, score, score_words, with_number};
use app_project::schema;
use app_ui_kit::icons::of_command;
use app_ui_kit::search_box::{Found, Hang, Hit, SearchBox};
use app_ui_kit::{Desk, Ui, carry, numbers};
use std::cmp::Ordering;
use std::sync::Arc;

#[derive(Default)]
pub struct Search {
    open: Option<SearchBox>,
    /// The one the pointer was over when it was opened.
    panel: Option<Panel>,
    tried: Tried,
}

impl Search {
    /// The panel it is about, while it is open.
    pub fn about(&self) -> Option<Panel> {
        self.panel.filter(|_| self.open.is_some())
    }

    pub fn open(&mut self, ui: &Ui, desk: &Desk) {
        self.panel = desk.app.panel;
        let at = ui.ctx().pointer_latest_pos().unwrap_or(ui.max_rect().center());
        self.open = Some(SearchBox::at(Hang::Middle(at)));
    }

    pub fn show(&mut self, ui: &Ui, desk: &mut Desk) {
        let Some(open) = &mut self.open else { return };
        // What he finds is about the panel he was in, wherever the list lies.
        desk.app.enter_panel(self.panel);
        let hint = if desk.app.targets().is_empty() { "search.no_layer" } else { "search.all" };
        let found = open.show(ui.ctx(), app_labels::text(hint), |words| hits(desk, self.panel, words));
        self.tried.look(desk, open, found == Found::Looking);
        match found {
            Found::Looking => {}
            Found::Closed => self.open = None,
            Found::Again => {
                // The values are searched in the timeline, which has none of them in Edit.
                self.panel =
                    self.panel.filter(|p| *p != Panel::Properties || desk.why_not("timeline.search_values").is_none());
                self.open = self.open.take().filter(|_| !matches!(self.panel, Some(Panel::Media | Panel::Properties)));
                match self.panel.take() {
                    Some(Panel::Media) => desk.app.requests.push(ViewRequest::SearchMedia),
                    Some(Panel::Properties) => desk.run("timeline.search_values"),
                    _ => {}
                }
            }
            Found::Chosen(code) if code.starts_with(MEDIA) => {
                self.open = None;
                // It hangs at the pointer, and a click puts it down in the timeline, the viewer or a graph.
                if let Some(entry) = desk.app.media_entries().into_iter().find(|e| media_code(e) == code) {
                    carry::hang(ui.ctx(), vec![entry.thing], kind_icon(entry.kind).to_owned(), entry.name);
                }
            }
            Found::Chosen(code) if code.starts_with(ASSET) => {
                self.open = None;
                let number = code.strip_prefix(ASSET).and_then(|n| desk.app.library.entry(n));
                let number = number.map(|(number, _)| Arc::clone(number));
                let done = desk.app.insert_assets(number.as_slice());
                desk.check(done);
            }
            Found::Marked(code) if code.starts_with(MEDIA) || code.starts_with(ASSET) => {}
            Found::Chosen(command) => {
                desk.app.typed_number = with_number(&open.words).1;
                self.open = None;
                desk.app.habits.used(self.panel, &command);
                desk.run(&command);
                desk.app.typed_number = None;
            }
            Found::Marked(command) => {
                desk.app.habits.pin_or_unpin(self.panel, &command);
                let is_pinned = desk.app.habits.pinned(self.panel).contains(&command);
                let label = if is_pinned { "message.pinned" } else { "message.unpinned" };
                let panel = self.panel.map_or("app.name".into(), |p| format!("editor.{}", p.code()));
                desk.app.notices.push(Notice::done(label, app_labels::text(&panel).to_owned()));
            }
        }
    }
}

/// The effect he is on in the list is seen on the picked layers before he chooses it.
#[derive(Default)]
struct Tried(Option<(String, u64)>);

impl Tried {
    fn look(&mut self, desk: &mut Desk, open: &SearchBox, is_open: bool) {
        let effect = open.lit().filter(|_| is_open).and_then(|id| id.strip_prefix("effect."));
        // The words belong to it: they may hold a number.
        let now = effect.map(|kind| (format!("{kind} {}", open.words), desk.app.store.revision()));
        if self.0 != now {
            desk.app.try_effect(effect, with_number(&open.words).1);
            self.0 = now;
        }
    }
}

/// `blur 80`: the words before the number, and what the number does: "Radius 80 px". `None` = it has no such value.
pub fn amount<'a>(kind: &str, typed: &'a str) -> Option<(&'a str, String)> {
    let (words, number) = with_number(typed);
    let spec = schema::main_value(kind)?;
    let number = spec.held(number?);
    let (number, unit) = (numbers::shown(number, spec.decimals), numbers::unit(spec.unit));
    let gap = if unit == "\u{b0}" || unit.is_empty() { "" } else { " " };
    Some((words, format!("{} {number}{gap}{unit}", app_labels::text(&format!("param.{}", spec.key)))))
}

/// What the code of media begins with. Everything else in the list is a command.
const MEDIA: &str = "media/";

fn media_code(entry: &Entry) -> String {
    format!("{MEDIA}{:?}", entry.thing)
}

/// The files and comps of the project, by their names and by where they lie. A little behind a command that fits as well.
fn media_hits(desk: &Desk, words: &str) -> Vec<(u32, Hit)> {
    let project = desk.app.store.project();
    let of = |entry: Entry| {
        let kind = app_labels::of("media_kind", entry.kind.code());
        let media = app_labels::text("editor.media");
        let bin =
            entry.filing.bin.and_then(|b| project.bin(b)).map_or_else(String::new, |b| app_labels::name(&b.name, None));
        let score = score_words(&entry.name, &[media, kind, entry.source_name(), &bin], words)?;
        let long = short_time(entry.seconds);
        let about = [media, kind, &long].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>();
        let (code, icon, about) = (media_code(&entry), kind_icon(entry.kind).to_owned(), about.join(" · "));
        Some((score.saturating_sub(1), Hit { code, icon, name: entry.name, about, key: None, grey: false }))
    };
    desk.app.media_entries().into_iter().filter(|e| !e.missing).filter_map(of).collect()
}

/// The same for what is in his library.
const ASSET: &str = "asset/";

/// What he has in his library that can be put in where he is.
fn asset_hits(desk: &Desk, words: &str) -> Vec<(u32, Hit)> {
    let of = |number: Arc<str>| {
        let kept = desk.app.library.get(&number)?;
        let score = desk.app.asset_score(&number, words)?;
        desk.app.may_insert(&number).ok()?;
        let folder = kept.about.folder.as_ref().map(|f| crate::assets::folder_path(desk, f)).unwrap_or_default();
        let kind = app_labels::of("asset_kind", kept.kind().code());
        let about = [app_labels::text("search.asset"), kind, &folder];
        let about = about.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        let icon = crate::assets::kind_icon(kept.kind()).to_owned();
        let code = format!("{ASSET}{number}");
        Some((score, Hit { code, icon, name: kept.name(), about, key: None, grey: false }))
    };
    desk.app.assets_in(&AssetPlace::All).into_iter().filter_map(of).collect()
}

/// The effects that come first before he types.
const COMMON: [&str; 4] = ["gaussian_blur", "effect_nodes", "curves", "gradient_map"];
/// How many stand there before he types.
const FIRST: usize = 14;

/// They change where he works, not what he works on. Undo does not bring that back, so they come last, behind what is
/// grey, until he names what they are about.
fn is_far(command: &str, words: &str) -> bool {
    let about = match command {
        "file.new_project" => "search.is_project",
        "layout.undo" | "layout.redo" | "layout.revert" | "layout.save_as_new" | "layout.delete" => "search.is_layout",
        _ => return false,
    };
    // "lay" can still become "layer".
    !words.split_whitespace().any(|w| w.chars().count() > 3 && score(about, w).is_some())
}

/// When nothing is called what he typed he may have got a letter wrong.
fn hits(desk: &Desk, panel: Option<Panel>, words: &str) -> Vec<Hit> {
    let found = fitting(desk, panel, words);
    if !found.is_empty() {
        return found;
    }
    let commands = desk.commands.iter().filter(|c| c.listed).flat_map(|c| names_of(&c.label_key()));
    let media = desk.app.media_entries().into_iter().map(|e| e.name);
    let kept = desk.app.library.iter().map(|(_, k)| k.name());
    mended(words, commands.chain(media).chain(kept)).map(|words| fitting(desk, panel, &words)).unwrap_or_default()
}

/// What this command does is done in this panel.
fn is_of(panel: Option<Panel>, command: &Command) -> bool {
    let family = match panel {
        Some(Panel::Media) => "media.",
        Some(Panel::Nodes) => "nodes.",
        Some(Panel::Render) => "render.",
        Some(Panel::Timeline) => "timeline.",
        Some(Panel::Properties) => "properties.",
        Some(Panel::Viewer) => "view.",
        Some(Panel::Easing) => "ease.",
        Some(Panel::Assets) => "asset.",
        None => return false,
    };
    command.id.starts_with(family)
        || command.panel == panel
        || panel == Some(Panel::Media) && command.id == "file.import"
}

/// What can be done now first, then the best fit, and of two that fit as well the one of this panel. Before he types:
/// what he used last here, what he pinned, what else can be done in the panel, and effects.
fn fitting(desk: &Desk, panel: Option<Panel>, words: &str) -> Vec<Hit> {
    let habits = &desk.app.habits;
    let place = |list: &[String], id: &str| list.iter().position(|c| c == id);
    let mut found = if words.trim().is_empty() { Vec::new() } else { media_hits(desk, words) };
    if !words.trim().is_empty() {
        found.extend(asset_hits(desk, words));
    }
    let in_graph = panel == Some(Panel::Nodes) && desk.app.shown_graph().is_some();
    // Over a graph an effect is a node: the row that would put it on the layer steps back.
    let is_node = |id: &str| {
        let kind = id.strip_prefix("effect.").filter(|_| in_graph);
        kind.is_some_and(|kind| desk.commands.get(&format!("nodes.add_{kind}")).is_some())
    };
    for command in desk.commands.iter().filter(|c| c.listed && c.id != "app.search" && !is_node(&c.id)) {
        let effect = command.id.strip_prefix("effect.");
        let amount = effect.and_then(|kind| amount(kind, words));
        // "Glow 2" can also be a name with a number in it.
        let of_name = amount.as_ref().and_then(|(name, _)| score(&command.label_key(), name));
        let Some(score) = score(&command.label_key(), words).max(of_name) else { continue };
        let first = match (place(habits.recent(panel), &command.id), place(habits.pinned(panel), &command.id)) {
            _ if !words.is_empty() => None,
            (Some(i), _) => Some(("search.recent", i)),
            (None, Some(i)) => Some(("search.pinned", i + 100)),
            (None, None) => None,
        };
        let is_own = is_of(panel, command);
        if words.is_empty() && first.is_none() && effect.is_none() && !is_own {
            continue;
        }
        let why_not = desk.why_not(&command.id);
        if words.is_empty() && first.is_none() && is_own && why_not.is_some() {
            continue;
        }
        let about = match (&why_not, effect) {
            (Some(why), _) => app_labels::text(&format!("reason.{}", why.0)).to_owned(),
            (None, Some(_)) if amount.is_some() => amount.map(|(_, says)| says).unwrap_or_default(),
            (None, Some(kind)) => {
                let group = schema::item(app_project::Family::Effect, kind).map_or("", |i| i.category);
                let of = app_labels::text("search.effect");
                format!("{of} \u{b7} {}", app_labels::text(&format!("category.{group}")))
            }
            _ => String::new(),
        };
        let about = match first.map(|(label, _)| app_labels::text(label)) {
            Some(first) if why_not.is_some() => format!("{first} · {about}"),
            Some(first) => first.to_owned(),
            None => about,
        };
        let common = effect.filter(|_| words.is_empty()).and_then(|kind| COMMON.iter().position(|c| *c == kind));
        // Effects are for layers, so where the layers are they come before the rest of what the panel can do.
        let has_layers = matches!(panel, Some(Panel::Viewer | Panel::Timeline | Panel::Properties));
        let score = match (first, common) {
            (Some((_, i)), _) => u32::MAX - i as u32,
            (None, Some(i)) => u32::MAX / 2 - i as u32,
            (None, None) if words.is_empty() && is_own && !has_layers => u32::MAX / 2 + 1,
            (None, None) if words.is_empty() && !is_own => score + 1,
            (None, None) => score,
        };
        let grey = why_not.is_some();
        let (icon, name) = (of_command(&command.id), desk.name_of(&command.id));
        let key = app_commands::keys::key_of(&command.id);
        found.push((score, Hit { code: command.id.clone(), icon, name, about, key, grey }));
    }
    // Before he types effects stand in their own order, with those most used first.
    let by_name = |x: &Hit, y: &Hit| {
        // Of two that fit as well the one with least else in its name is nearest to what he typed.
        let long = |hit: &Hit| hit.name.chars().count();
        if words.is_empty() { Ordering::Equal } else { long(x).cmp(&long(y)).then_with(|| x.name.cmp(&y.name)) }
    };
    // Also when it is grey: then Enter does nothing, rather than something else.
    let other = |hit: &Hit| !is_whole(&hit.name, words);
    let is_here = |hit: &Hit| desk.commands.get(&hit.code).is_some_and(|c| is_of(panel, c));
    let far = |hit: &Hit| !words.is_empty() && is_far(&hit.code, words);
    found.sort_by(|(a, x), (b, y)| {
        other(x)
            .cmp(&other(y))
            .then(far(x).cmp(&far(y)))
            .then(x.grey.cmp(&y.grey))
            .then(b.cmp(a))
            .then(is_here(y).cmp(&is_here(x)))
            .then_with(|| by_name(x, y))
    });
    if words.is_empty() {
        found.truncate(FIRST);
    }
    found.into_iter().map(|(_, hit)| hit).collect()
}
