//! Finding media: the ONE rule for the search field and for smart bins. What he types is always looked for as words;
//! an exact filter comes only from picking a suggestion.

use super::{Column, Entry, MediaPlace, MediaView};
use app_labels::media as words;
use app_project::{EntryKind, Filter, Project, Resolution, Rule, Thing};
use app_time::Fps;
use std::collections::BTreeSet;

/// So many days "Recent" goes back.
pub const RECENT: u32 = 2;
const DAY: u64 = 24 * 3600;

/// The words that all must be found. A space or a plus is between them.
pub fn split(typed: &str) -> Vec<String> {
    let typed = plain(typed);
    typed.split(|c: char| c.is_whitespace() || c == '+').filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// Letters as they are compared. `1920×1080` is found by `1920x1080`. As many letters as before, so a place in the one
/// is a place in the other.
pub fn plain(text: &str) -> String {
    let small = |c: char| c.to_lowercase().next().filter(|_| c.to_lowercase().count() == 1).unwrap_or(c);
    text.chars().map(|c| if c == '×' { 'x' } else { small(c) }).collect()
}

/// Where in a text the searched words are, from left to right and never over each other.
pub fn places_of(words: &[String], text: &str) -> Vec<std::ops::Range<usize>> {
    let letters: Vec<(usize, char)> = text.char_indices().collect();
    let plain: Vec<char> = plain(text).chars().collect();
    let mut on = vec![false; letters.len()];
    if words.is_empty() || plain.len() != letters.len() {
        return Vec::new();
    }
    for word in words.iter().map(|w| w.chars().collect::<Vec<_>>()).filter(|w| !w.is_empty()) {
        for (start, _) in plain.windows(word.len()).enumerate().filter(|(_, w)| **w == word) {
            on.iter_mut().skip(start).take(word.len()).for_each(|l| *l = true);
        }
    }
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for ((start, letter), _) in letters.iter().zip(&on).filter(|(_, on)| **on) {
        let end = start + letter.len_utf8();
        match out.last_mut() {
            Some(last) if last.end == *start => last.end = end,
            _ => out.push(*start..end),
        }
    }
    out
}

/// Looks through entries of one project at one time.
pub struct Search<'a> {
    pub project: &'a Project,
    /// Seconds since 1970.
    pub now: u64,
}

impl Search<'_> {
    pub fn fits(&self, entry: &Entry, rule: &Rule) -> bool {
        let words = split(&rule.words);
        let all_words = words.is_empty() || {
            let text = self.text_of(entry);
            words.iter().all(|w| text.contains(w))
        };
        // Filters about the same thing: one is enough. About different things: all of them.
        all_words
            && rule.filters.iter().all(|filter| {
                let mut same = rule.filters.iter().filter(|f| f.field() == filter.field());
                same.any(|f| self.passes(entry, f))
            })
    }

    /// Everything about it that can be found by typing, whether its column is shown or not.
    fn text_of(&self, entry: &Entry) -> String {
        let view = MediaView::default();
        let shown = [Column::Name, Column::Kind, Column::Size, Column::Format, Column::Color];
        let mut text: Vec<String> = shown.iter().map(|c| entry.cell(*c, self.project, &view)).collect();
        text.push(entry.source_name().to_owned());
        text.extend(entry.filing.bin.map(|b| words::bin_path(self.project, b)));
        text.extend(entry.used_in.iter().map(|c| app_labels::thing(self.project, Thing::Comp(*c))));
        // Not a space between: a word never fits across two of them, as none has a line end in it.
        plain(&text.join("\n"))
    }

    pub fn passes(&self, entry: &Entry, filter: &Filter) -> bool {
        let [width, height] = entry.size;
        match filter {
            Filter::Kind(kind) => entry.kind == *kind,
            Filter::Resolution(Resolution::Hd) => width == 1920 || height == 1920,
            Filter::Resolution(Resolution::Uhd) => (3840..5000).contains(&width),
            Filter::Resolution(Resolution::SixK) => width >= 5000 && entry.kind != EntryKind::Image,
            Filter::Upright => height > width,
            Filter::Rate(fps) => entry.fps == Some(*fps),
            Filter::LongerThan(seconds) => entry.seconds > *seconds,
            Filter::ShorterThan(seconds) => entry.seconds > 0.0 && entry.seconds < *seconds,
            Filter::Used(true) => !entry.used_in.is_empty(),
            Filter::Used(false) => entry.used_in.is_empty() && entry.kind != EntryKind::Comp,
            Filter::Favorite => entry.filing.favorite,
            Filter::Missing => entry.missing,
            Filter::Alpha => entry.item.as_ref().is_some_and(|i| i.about.alpha),
            Filter::AddedWithin(days) => self.now.saturating_sub(entry.filing.added) < u64::from(*days) * DAY,
            Filter::Label(color) => entry.filing.label.as_ref() == Some(color),
            Filter::Bin(bin) => entry.filing.bin.is_some_and(|b| self.project.is_in_bin(b, *bin)),
            Filter::NoBin => entry.filing.bin.is_none(),
        }
    }

    pub fn is_in(&self, entry: &Entry, place: MediaPlace) -> bool {
        match place {
            MediaPlace::All => true,
            MediaPlace::SmartBin(id) => self.project.smart_bin(id).is_some_and(|s| self.fits(entry, &s.rule)),
            _ => place.filter().is_none_or(|f| self.passes(entry, &f)),
        }
    }

    /// The filters a word that is being typed may mean, those that say it best first. Never applied by themselves.
    pub fn meant_by(&self, word: &str, entries: &[Entry]) -> Vec<Filter> {
        let word = plain(word);
        if word.is_empty() {
            return Vec::new();
        }
        let mut meant: Vec<Filter> = number(&word, entries).into_iter().collect();
        for filter in every_filter(self.project, entries) {
            let starts = || words::filter_words(self.project, &filter).iter().any(|w| plain(w).starts_with(&word));
            if !meant.contains(&filter) && starts() {
                meant.push(filter);
            }
        }
        meant
    }
}

/// `>30s`, `<2m`, `24fps`.
fn number(word: &str, entries: &[Entry]) -> Option<Filter> {
    let length = |rest: &str| {
        let (digits, unit) =
            rest.strip_suffix('m').map_or((rest.strip_suffix('s').unwrap_or(rest), 1.0), |r| (r, 60.0));
        digits.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).map(|n| n * unit)
    };
    if let Some(rest) = word.strip_prefix('>') {
        return length(rest).map(Filter::LongerThan);
    }
    if let Some(rest) = word.strip_prefix('<') {
        return length(rest).map(Filter::ShorterThan);
    }
    let rate = word.strip_suffix("fps").or_else(|| word.strip_suffix('p'))?;
    rates(entries).into_iter().find(|fps| words::rate(*fps) == rate).map(Filter::Rate)
}

/// The rates there are, slowest first.
fn rates(entries: &[Entry]) -> Vec<Fps> {
    let mut rates: Vec<Fps> = Vec::new();
    for fps in entries.iter().filter_map(|e| e.fps) {
        if !rates.contains(&fps) {
            rates.push(fps);
        }
    }
    rates.sort_by(|a, b| a.per_second().total_cmp(&b.per_second()));
    rates
}

fn every_filter(project: &Project, entries: &[Entry]) -> Vec<Filter> {
    let mut all: Vec<Filter> = EntryKind::ALL.map(Filter::Kind).into();
    all.extend([Resolution::Uhd, Resolution::SixK, Resolution::Hd].map(Filter::Resolution));
    all.push(Filter::Upright);
    all.extend(rates(entries).into_iter().map(Filter::Rate));
    all.extend([Filter::LongerThan(10.0), Filter::ShorterThan(5.0), Filter::LongerThan(60.0)]);
    all.extend([Filter::Used(false), Filter::Used(true), Filter::Favorite, Filter::Missing, Filter::Alpha]);
    all.extend([Filter::AddedWithin(1), Filter::AddedWithin(RECENT), Filter::NoBin]);
    let labels: BTreeSet<_> = entries.iter().filter_map(|e| e.filing.label.clone()).collect();
    all.extend(labels.into_iter().map(Filter::Label));
    all.extend(project.bins().map(|b| Filter::Bin(b.id)));
    all
}
