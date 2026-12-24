//! What the search field offers while he types: filters he may mean, or what he searched for before.

use super::{Entry, MediaPlace};
use crate::App;
use app_project::{Filter, Rule};

#[derive(Debug, Clone, PartialEq)]
pub enum Offered {
    /// A filter in the place of the word he is typing.
    Filter(Filter),
    /// Words he searched for before.
    Words(String),
}

/// So many filters at once.
const MOST: usize = 8;

impl App {
    /// Each with how many are found when he takes it. What would find nothing is not offered.
    pub fn media_offers(&self, entries: &[Entry]) -> Vec<(Offered, usize)> {
        let (search, media) = (self.media_search(), &self.session.media);
        let places = self.media_places();
        let count = |rule: &Rule, places: &[MediaPlace]| {
            entries.iter().filter(|e| self.is_media_found(&search, e, places, rule)).count()
        };
        let (before, word) = last_word(&media.rule.words);
        if before.trim().is_empty() && word.is_empty() {
            let old = media.view.searched.iter().map(|words| {
                let rule = Rule { words: words.clone(), filters: media.rule.filters.clone() };
                (Offered::Words(words.clone()), count(&rule, &places))
            });
            return old.collect();
        }
        let new = search.meant_by(word, entries).into_iter().filter(|f| !media.rule.filters.contains(f));
        let offers = new.map(|filter| {
            let others = media.rule.filters.iter().filter(|f| f.field() != filter.field());
            let filters = others.cloned().chain([filter.clone()]).collect();
            let rule = Rule { words: before.to_owned(), filters };
            let places = if self.leaves_place(&filter) { &[MediaPlace::All][..] } else { &places };
            let found = count(&rule, places);
            (Offered::Filter(filter), found)
        });
        offers.filter(|(_, found)| *found > 0).take(MOST).collect()
    }

    pub fn take_offer(&mut self, offered: Offered) {
        match offered {
            Offered::Words(words) => self.session.media.rule.words = words,
            Offered::Filter(filter) => {
                if self.leaves_place(&filter) {
                    self.session.media.places = Vec::new();
                }
                let rule = &mut self.session.media.rule;
                rule.words = last_word(&rule.words).0.to_owned();
                rule.filters.push(filter);
            }
        }
    }

    /// A bin as a filter is looked for everywhere, not inside the bin he stands in.
    fn leaves_place(&self, filter: &Filter) -> bool {
        filter.field() == Filter::NoBin.field() && self.searched_smart_bin().is_none()
    }
}

/// What he is typing now, and what stands before it.
fn last_word(words: &str) -> (&str, &str) {
    let parts = |c: char| c.is_whitespace() || c == '+';
    let words = words.trim_end_matches(parts);
    let start = words.rfind(parts).map_or(0, |i| i + words[i..].chars().next().map_or(0, char::len_utf8));
    words.split_at(start)
}

#[cfg(test)]
mod tests {
    use super::last_word;

    #[test]
    fn the_word_he_types_is_the_last_one() {
        assert_eq!(last_word("sky vid"), ("sky ", "vid"));
        assert_eq!(last_word("vid  "), ("", "vid"));
        assert_eq!(last_word("sky+vid"), ("sky+", "vid"));
        assert_eq!(last_word(" "), ("", ""));
    }
}
