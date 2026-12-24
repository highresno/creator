//! What stands in the search field of the Media panel, in words.

use crate::{get, name, text};
use app_project::{BinId, Filter, Project, Resolution, Rule};
use app_time::Fps;

/// `25`, `23.976`.
pub fn rate(fps: Fps) -> String {
    let text = format!("{:.3}", fps.per_second());
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The names of the bins it lies in and its own, from the outside in: `Shoot / Day 1`.
pub fn bin_path(project: &Project, bin: BinId) -> String {
    let names: Vec<String> = project.bin_path(bin).iter().map(|b| name(&b.name, None)).collect();
    names.join(" / ")
}

/// The code name of what a filter asks for, when it is a word and not a number or a name of his own.
fn word(filter: &Filter) -> Option<String> {
    Some(match filter {
        Filter::Kind(kind) => format!("media_kind.{}", kind.code()),
        Filter::Resolution(Resolution::Hd) => "resolution.hd".to_owned(),
        Filter::Resolution(Resolution::Uhd) => "resolution.uhd".to_owned(),
        Filter::Resolution(Resolution::SixK) => "resolution.six_k".to_owned(),
        Filter::Upright => "filter_value.upright".to_owned(),
        Filter::Used(true) => "filter_value.used".to_owned(),
        Filter::Used(false) => "media_place.unused".to_owned(),
        Filter::Favorite => "media_place.favorites".to_owned(),
        Filter::Missing => "media_place.missing".to_owned(),
        Filter::Alpha => "filter_value.alpha".to_owned(),
        Filter::AddedWithin(1) => "filter_value.today".to_owned(),
        Filter::AddedWithin(_) => "media_place.recent".to_owned(),
        Filter::Label(color) => format!("label_color.{color}"),
        Filter::NoBin => "media_place.no_bin".to_owned(),
        Filter::Rate(_) | Filter::LongerThan(_) | Filter::ShorterThan(_) | Filter::Bin(_) => return None,
    })
}

/// What it asks for: `Comp`, `>10s`, `25`.
pub fn filter_value(project: &Project, filter: &Filter) -> String {
    let long = |s: f64| if s >= 60.0 && s % 60.0 == 0.0 { format!("{}m", s / 60.0) } else { format!("{s}s") };
    match filter {
        Filter::Rate(fps) => rate(*fps),
        Filter::LongerThan(s) => format!(">{}", long(*s)),
        Filter::ShorterThan(s) => format!("<{}", long(*s)),
        Filter::Bin(bin) => bin_path(project, *bin),
        _ => word(filter).map(|w| text(&w).to_owned()).unwrap_or_default(),
    }
}

/// The same with what it is about: `Type: Comp`. Some say it all by themselves: `Favourites`.
pub fn filter(project: &Project, filter: &Filter) -> String {
    let value = filter_value(project, filter);
    match get(&format!("filter.{}", filter.field())) {
        Some(field) => format!("{}: {value}", field.text),
        None => value,
    }
}

/// Every word that leads to a filter when it is typed: what it is about, what it asks for, and other names for that.
pub fn filter_words(project: &Project, filter: &Filter) -> Vec<String> {
    let mut words = vec![filter_value(project, filter)];
    words.extend(get(&format!("filter.{}", filter.field())).map(|l| l.text.clone()));
    words.extend(word(filter).and_then(|w| get(&w)).into_iter().flat_map(|l| l.aliases.clone()));
    words.iter().flat_map(|w| w.split([' ', '/'])).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// What a search is called when it is saved.
pub fn rule(project: &Project, rule: &Rule) -> String {
    let filters = rule.filters.iter().map(|f| filter_value(project, f));
    let words = Some(rule.words.trim().to_owned()).filter(|w| !w.is_empty());
    filters.chain(words).collect::<Vec<_>>().join(" ")
}
