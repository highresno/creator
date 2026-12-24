use super::{Entry, MediaPlace};
use app_project::{LABEL_COLORS, Project};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// What the list can show about a file, and what it can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Label,
    Name,
    Kind,
    Length,
    Size,
    Rate,
    Format,
    Color,
    Sound,
    Bin,
    Used,
    Bytes,
    Added,
    File,
}

impl Column {
    pub const ALL: [Self; 14] = [
        Self::Label,
        Self::Name,
        Self::Kind,
        Self::Length,
        Self::Size,
        Self::Rate,
        Self::Format,
        Self::Color,
        Self::Sound,
        Self::Bin,
        Self::Used,
        Self::Bytes,
        Self::Added,
        Self::File,
    ];

    /// Its words are in `app_labels` under `media_column.`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Name => "name",
            Self::Kind => "kind",
            Self::Length => "length",
            Self::Size => "size",
            Self::Rate => "rate",
            Self::Format => "format",
            Self::Color => "color",
            Self::Sound => "sound",
            Self::Bin => "bin",
            Self::Used => "used",
            Self::Bytes => "bytes",
            Self::Added => "added",
            Self::File => "file",
        }
    }

    /// Numbers stand to the right.
    pub fn is_number(self) -> bool {
        matches!(self, Self::Length | Self::Size | Self::Rate | Self::Used | Self::Bytes | Self::Added)
    }

    /// The first click on these shows the newest, or the most used, on top.
    fn starts_down(self) -> bool {
        matches!(self, Self::Added | Self::Used)
    }
}

/// How he likes the Media panel. Kept with the app, never in the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaView {
    pub list: bool,
    /// How wide a small picture is at least; they are stretched to fill the row.
    pub tile: f32,
    pub sort: Column,
    pub down: bool,
    /// The names of the files instead of his own.
    pub source_names: bool,
    /// Which names it was sorted by. Going over to other names does not move anything until he sorts again.
    pub sorted_by_source: bool,
    pub columns: Vec<Column>,
    /// The side column with the bins, and the details of what is picked.
    pub bins: bool,
    pub details: bool,
    /// Which of them N brings back.
    pub brought_back: (bool, bool),
    pub bins_width: f32,
    pub details_width: f32,
    /// The built-in places that are shown besides All.
    pub places: Vec<MediaPlace>,
    /// Rows have the colour of what they are.
    pub row_colors: bool,
    pub info_line: bool,
    /// What he searched for, newest first.
    pub searched: Vec<String>,
}

/// So many searches are remembered.
const SEARCHES: usize = 6;

impl Default for MediaView {
    fn default() -> Self {
        Self {
            list: false,
            tile: 168.0,
            sort: Column::Name,
            down: false,
            source_names: false,
            sorted_by_source: false,
            columns: Self::USUAL.to_vec(),
            bins: true,
            details: true,
            brought_back: (true, true),
            bins_width: 200.0,
            details_width: 280.0,
            places: Vec::new(),
            row_colors: true,
            info_line: false,
            searched: Vec::new(),
        }
    }
}

impl MediaView {
    pub const USUAL: [Column; 10] = [
        Column::Label,
        Column::Name,
        Column::Kind,
        Column::Length,
        Column::Size,
        Column::Rate,
        Column::Format,
        Column::Bin,
        Column::Used,
        Column::Added,
    ];

    /// The columns in his order. The name is always among them.
    pub fn shown_columns(&self) -> Vec<Column> {
        let mut columns = self.columns.clone();
        if !columns.contains(&Column::Name) {
            columns.insert(0, Column::Name);
        }
        columns
    }

    /// A click on the head of a column: sorts by it, or turns it around.
    pub fn sort_by(&mut self, column: Column) {
        self.down = if self.sort == column { !self.down } else { column.starts_down() };
        (self.sort, self.sorted_by_source) = (column, self.source_names);
    }

    /// N: hides both, and brings back those that were there.
    pub fn turn_sides(&mut self) {
        if self.bins || self.details {
            self.brought_back = (self.bins, self.details);
            (self.bins, self.details) = (false, false);
        } else {
            (self.bins, self.details) = self.brought_back;
        }
    }

    pub fn remember_search(&mut self, words: &str) {
        let words = words.trim();
        if words.is_empty() {
            return;
        }
        self.searched.retain(|s| s != words);
        self.searched.insert(0, words.to_owned());
        self.searched.truncate(SEARCHES);
    }

    pub(super) fn sort(&self, entries: Vec<Entry>, project: &Project) -> Vec<Entry> {
        let has_words = |c| matches!(c, Column::Format | Column::Color | Column::Sound | Column::Bin | Column::File);
        // What is compared is worked out once for each, not once for each comparison.
        let sorted = |entry: Entry| Sorted {
            name: super::plain(entry.shown_name(self.sorted_by_source)),
            words: if has_words(self.sort) {
                super::plain(&entry.cell(self.sort, project, self))
            } else {
                String::new()
            },
            entry,
        };
        let mut all: Vec<Sorted> = entries.into_iter().map(sorted).collect();
        all.sort_by(|a, b| {
            let order = self.compare(&a.entry, &b.entry).then_with(|| as_read(&a.words, &b.words));
            let order = order.then_with(|| as_read(&a.name, &b.name));
            if self.down { order.reverse() } else { order }
        });
        all.into_iter().map(|s| s.entry).collect()
    }

    /// By numbers and kinds. What is sorted by its words or its name is alike here.
    fn compare(&self, a: &Entry, b: &Entry) -> Ordering {
        let bytes = |e: &Entry| e.item.as_ref().map_or(0, |i| i.about.bytes);
        let rate = |e: &Entry| e.fps.map_or(0.0, |f| f.per_second());
        let area = |e: &Entry| e.size.iter().map(|n| u64::from(*n)).product::<u64>();
        // Those without a label come last.
        let label = |e: &Entry| e.filing.label.as_ref().map_or(usize::MAX, |l| place_of_label(l));
        match self.sort {
            Column::Label => label(a).cmp(&label(b)),
            Column::Kind => a.kind.cmp(&b.kind),
            Column::Length => a.seconds.total_cmp(&b.seconds),
            Column::Size => area(a).cmp(&area(b)),
            Column::Rate => rate(a).total_cmp(&rate(b)),
            Column::Used => a.used_in.len().cmp(&b.used_in.len()),
            Column::Bytes => bytes(a).cmp(&bytes(b)),
            Column::Added => a.filing.added.cmp(&b.filing.added),
            Column::Name | Column::Format | Column::Color | Column::Sound | Column::Bin | Column::File => {
                Ordering::Equal
            }
        }
    }
}

struct Sorted {
    name: String,
    words: String,
    entry: Entry,
}

/// `clip 2` comes before `clip 10`, as in Explorer.
fn as_read(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (left, right) = (number_first(a), number_first(b));
        if let (Some((n, rest_a)), Some((m, rest_b))) = (left, right) {
            // Longer numbers are bigger when nothing but nulls in front makes them long.
            let order = (n.len(), n).cmp(&(m.len(), m));
            if order.is_ne() {
                return order;
            }
            (a, b) = (rest_a, rest_b);
            continue;
        }
        let (mut x, mut y) = (a.chars(), b.chars());
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (one, other) if one != other => return one.cmp(&other),
            _ => (a, b) = (x.as_str(), y.as_str()),
        }
    }
}

/// The digits a text begins with, without the nulls in front, and what comes after.
fn number_first(text: &str) -> Option<(&str, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let (digits, rest) = text.split_at_checked(end).filter(|(d, _)| !d.is_empty())?;
    Some((digits.trim_start_matches('0'), rest))
}

fn place_of_label(label: &str) -> usize {
    LABEL_COLORS.iter().position(|l| *l == label).unwrap_or(LABEL_COLORS.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_names_count_as_numbers() {
        let mut names = ["clip 10", "clip 2", "a", "clip 02b", "clip"];
        names.sort_by(|a, b| as_read(a, b));
        assert_eq!(names, ["a", "clip", "clip 2", "clip 02b", "clip 10"]);
    }

    #[test]
    fn n_brings_back_the_sides_that_were_there() {
        let mut view = MediaView { details: false, ..MediaView::default() };
        view.turn_sides();
        assert!(!view.bins && !view.details);
        view.turn_sides();
        assert!(view.bins && !view.details);
    }

    #[test]
    fn a_second_click_turns_the_order_around_and_the_newest_come_first() {
        let mut view = MediaView::default();
        view.sort_by(Column::Added);
        assert!(view.down);
        view.sort_by(Column::Length);
        assert!(!view.down);
        view.sort_by(Column::Length);
        assert!(view.down);
    }
}
