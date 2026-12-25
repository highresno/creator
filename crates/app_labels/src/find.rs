//! How well what he types fits a name or one of its other names. The ONE matcher, for every search field.

use crate::get;

/// `None` = it does not fit. Higher is better. Every word he types must be found somewhere.
pub fn score(key: &str, typed: &str) -> Option<u32> {
    let label = get(key)?;
    score_words(&label.text, &label.aliases, typed)
}

/// The same for something that has no label of its own: a layer, an effect he renamed.
pub fn score_words(name: &str, others: &[impl AsRef<str>], typed: &str) -> Option<u32> {
    let name = plain(name);
    let others: Vec<String> = others.iter().map(|a| plain(a.as_ref())).collect();
    let whole = if is_whole(&name, typed) { WHOLE } else { 0 };
    plain(typed).split_whitespace().try_fold(whole, |sum, word| {
        let best = fit(&name, word).map(|n| n + 10);
        let other = others.iter().filter_map(|a| fit(a, word)).max();
        best.max(other).map(|n| sum + n)
    })
}

/// More than the words of a name can give together.
const WHOLE: u32 = 1000;

/// He has typed the whole name, letter for letter: then it is this one he means, whatever else fits.
pub fn is_whole(name: &str, typed: &str) -> bool {
    let words = |t: &str| plain(t).split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    !typed.trim().is_empty() && words(name) == words(typed)
}

/// The same for a name he wrote himself, which is in no table.
pub fn fits(name: &str, typed: &str) -> Option<u32> {
    let name = plain(name);
    let whole = if is_whole(&name, typed) { WHOLE } else { 0 };
    plain(typed).split_whitespace().try_fold(whole, |sum, word| fit(&name, word).map(|n| sum + n))
}

/// What fits of these names, the best first and else in the order they came. For every list he can search.
pub fn fitting<T>(all: impl IntoIterator<Item = (T, String)>, typed: &str) -> Vec<(T, String)> {
    let mut found: Vec<_> = all.into_iter().filter_map(|(t, name)| Some((fits(&name, typed)?, t, name))).collect();
    found.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    found.into_iter().map(|(_, t, name)| (t, name)).collect()
}

/// `blur 80` = `blur` and 80. A number alone is what he looks for, not how much of it.
pub fn with_number(typed: &str) -> (&str, Option<f64>) {
    let typed = typed.trim_end();
    let words = typed.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',' || c == '-');
    let number = typed.get(words.len()..).and_then(|n| n.replace(',', ".").parse().ok());
    if number.is_none() || words.trim().is_empty() { (typed, None) } else { (words.trim_end(), number) }
}

/// Small letters, and one way to spell what is spelled in two.
fn plain(words: &str) -> String {
    words.to_lowercase().replace("colour", "color").replace("centre", "center").replace("grey", "gray")
}

fn fit(text: &str, word: &str) -> Option<u32> {
    if text == word {
        return Some(5);
    }
    let starts = |t: &str| t.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(word));
    match text {
        t if t.starts_with(word) => Some(4),
        t if starts(t) => Some(3),
        t if t.contains(word) => Some(1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{fitting, score, with_number};

    #[test]
    fn both_ways_to_spell_a_word_are_found() {
        for typed in ["colour", "color", "Colo"] {
            assert!(
                super::fits("Fill colour", typed).is_some() && super::fits("fill color", typed).is_some(),
                "{typed}"
            );
        }
        assert!(super::is_whole("Centre", "center"));
    }

    #[test]
    fn a_number_at_the_end_is_how_much() {
        assert_eq!(with_number("blur 80"), ("blur", Some(80.0)));
        assert_eq!(with_number("exposure -1,5"), ("exposure", Some(-1.5)));
        assert_eq!(with_number("blur80"), ("blur", Some(80.0)));
        assert_eq!(with_number("s-log3-"), ("s-log3-", None));
        assert_eq!(with_number("23.976"), ("23.976", None));
        assert_eq!(with_number("blur"), ("blur", None));
    }

    #[test]
    fn a_list_shows_the_best_first_and_else_keeps_its_order() {
        let all = || [(1, "Big sky".to_owned()), (2, "Sky".to_owned()), (3, "Sea".to_owned())];
        let found = |typed| fitting(all(), typed).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        assert_eq!(found("sky"), [2, 1]);
        assert_eq!(found(""), [1, 2, 3]);
    }

    #[test]
    fn names_from_other_apps_are_found_too_and_a_whole_name_wins() {
        assert!(score("command.edit.undo", "nothing like it").is_none());
        let key = "effect.gaussian_blur";
        let own = crate::text(key).to_lowercase();
        assert!(score(key, &own) > score(key, "gaussian"));
        assert!(score(key, "soften").is_some());
        assert_eq!(score(key, ""), Some(0));
    }
}
