//! What Grade has beside its rows: a histogram to pull at, wheels, the mixer with its three pages, and the tools that
//! take a colour from the picture. `rows` puts them in their place, so they are the same wherever the effect is shown.

mod histogram;
mod mixer;
mod pick;
mod wheels;

use crate::Desk;
use crate::tokens;
use app_project::schema::{self, ParamSpec};
use app_project::{ItemId, Thing};
use egui::{Color32, Rect, Ui};
use histogram::Histogram;
pub(crate) use mixer::button as tool_button;
pub use pick::{After, Before, use_tool};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// What he takes from the picture with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Something that should be grey.
    White,
    /// The colour of the haze.
    Haze,
    /// Up or down on a colour changes that colour.
    Mixer,
}

/// What the window is to find out about an effect while its picture is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub effect: ItemId,
    /// The picture that goes into it, to take colours from.
    pub before: bool,
    /// What has become black, and what has become white, is marked in the picture.
    pub clipped: [bool; 2],
}

/// The part of the desk for effects that work with light and colour.
#[derive(Default)]
pub struct Grading {
    /// Those whose histogram was drawn in this picture of the window, and in the one before.
    wanted: RefCell<BTreeSet<ItemId>>,
    drawn: BTreeSet<ItemId>,
    histograms: BTreeMap<ItemId, Histogram>,
    before: BTreeMap<ItemId, Before>,
    after: BTreeMap<ItemId, After>,
    clipped: BTreeMap<ItemId, [bool; 2]>,
    pub tool: Option<(ItemId, Tool)>,
    /// The pointer has taken a colour, and the button is not up yet.
    is_spent: bool,
    /// Where in the comp the pointer is, while it is over the viewer.
    under: Option<[f64; 2]>,
    /// The page of the mixer.
    page: usize,
}

impl Grading {
    /// Before the panels are drawn.
    pub fn begin(&mut self) {
        self.drawn = self.wanted.take();
        self.tool = self.tool.filter(|(effect, _)| self.drawn.contains(effect));
    }

    pub fn asked(&self) -> Vec<Asked> {
        let of = |effect: &ItemId| Asked {
            effect: *effect,
            before: self.tool.is_some_and(|(of, _)| of == *effect),
            clipped: self.clipped.get(effect).copied().unwrap_or_default(),
        };
        self.wanted.borrow().iter().map(of).collect()
    }

    /// Until something new is known the last stands.
    pub fn put(&mut self, effect: ItemId, after: After, before: Option<Before>) {
        let is_there = |of: &ItemId| self.drawn.contains(of) || self.wanted.borrow().contains(of);
        self.histograms.retain(|of, _| is_there(of));
        self.after.retain(|of, _| is_there(of));
        self.before.retain(|of, _| self.tool.is_some_and(|(tool, _)| tool == *of));
        self.histograms.insert(effect, Histogram::count(&after.rgba));
        self.after.insert(effect, after);
        self.before.extend(before.map(|b| (effect, b)));
    }
}

/// The effect, when it is a Grade.
pub(crate) fn of(desk: &Desk, owner: Thing) -> Option<ItemId> {
    let Thing::Item(id) = owner else { return None };
    let project = desk.app.store.project();
    let (_, item) = project.items(project.holder(id)?)?.get(id)?;
    (item.kind.as_str() == schema::GRADE).then_some(id)
}

/// Over all its sections. Gives the height it took.
pub(crate) fn on_top(ui: &mut Ui, desk: &mut Desk, effect: ItemId, place: Rect) -> f32 {
    histogram::histogram(ui, desk, effect, place)
}

/// Under the line of a section that is open.
pub(crate) fn under_heading(ui: &mut Ui, desk: &mut Desk, effect: ItemId, section: &str, place: Rect) -> f32 {
    match section {
        schema::MIXER => mixer::pages(ui, desk, effect, place),
        schema::WHEELS => wheels::wheels(ui, desk, effect, place),
        _ => 0.0,
    }
}

/// These have no row of their own: they stand in a wheel, or on another page of the mixer.
pub(crate) fn is_drawn_apart(desk: &Desk, spec: &ParamSpec) -> bool {
    match spec.section {
        Some(schema::MIXER) => mixer::parts(spec).is_some_and(|(page, _)| page != desk.grading.page),
        Some(schema::WHEELS) => wheels::is_of_wheel(spec),
        _ => false,
    }
}

/// What it is called where the rest of its name stands over it.
pub(crate) fn short_name(spec: &ParamSpec) -> Option<&'static str> {
    match spec.section? {
        schema::MIXER => app_labels::key("grade", mixer::parts(spec)?.1).map(app_labels::text),
        schema::WHEELS if wheels::is_of_wheel(spec) => Some(app_labels::text("grade.luminance")),
        _ => None,
    }
}

/// The tool that sets this value from the picture.
pub(crate) fn tool_of(spec: &ParamSpec) -> Option<Tool> {
    match (spec.section?, &*spec.key) {
        ("color", "temperature") => Some(Tool::White),
        ("detail", "haze_color") => Some(Tool::Haze),
        _ => None,
    }
}

/// The colour a value is about, as a dot before its name.
pub(crate) fn dot(spec: &ParamSpec) -> Option<Color32> {
    mixer::hue(spec).map(|hue| tokens::tone(hue, 0.7, 0.55))
}

/// The colours a slider goes between, when that is what it is about.
pub(crate) fn track(spec: &ParamSpec) -> Option<Vec<Color32>> {
    match (spec.section?, &*spec.key) {
        ("color", "temperature") => Some(tokens::COLD_TO_WARM.to_vec()),
        ("color", "tint") => Some(tokens::GREEN_TO_PINK.to_vec()),
        ("color", _) => Some((0..=6).map(|n| tokens::tone(f64::from(n) * 50.0, f64::from(n) / 7.0, 0.55)).collect()),
        (schema::MIXER, _) => mixer::track(spec),
        _ => None,
    }
}
