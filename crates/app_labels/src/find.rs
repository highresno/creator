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

/// He may have got one letter wrong: his words again, with each that is in none of these names changed to the nearest
/// one that is. For a search that found nothing. `None` = there is nothing near.
pub fn mended(typed: &str, names: impl IntoIterator<Item = String>) -> Option<String> {
    let names: Vec<String> = names.into_iter().map(|n| plain(&n)).collect();
    let typed = plain(typed);
    let mut is_changed = false;
    let words = typed.split_whitespace().map(|word| {
        // A short word with a letter wrong can be anything.
        if word.chars().count() < 5 || names.iter().any(|n| fit(n, word).is_some()) {
            return Some(word);
        }
        is_changed = true;
        let all = names.iter().flat_map(|n| n.split(|c: char| !c.is_alphanumeric()));
        let near = all.filter_map(|known| Some((nearness(word, known)?, known.len(), known)));
        near.min().map(|(.., known)| known)
    });
    let words = words.collect::<Option<Vec<_>>>()?.join(" ");
    is_changed.then_some(words)
}

/// 0 = one letter is wrong, missing, too many or has changed places with the next. 1 = the same, but he is not done with
/// the word yet.
fn nearness(typed: &str, known: &str) -> Option<u8> {
    let (typed, known): (Vec<char>, Vec<char>) = (typed.chars().collect(), known.chars().collect());
    if is_one_off(&typed, &known) {
        return Some(0);
    }
    let mut begun = (typed.len() - 1..=typed.len() + 1).filter_map(|long| known.get(..long));
    begun.any(|begun| is_one_off(&typed, begun)).then_some(1)
}

fn is_one_off(a: &[char], b: &[char]) -> bool {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (a.get(same..).unwrap_or(&[]), b.get(same..).unwrap_or(&[]));
    match (a, b) {
        ([x, y, a @ ..], [p, q, b @ ..]) if (x, y) == (q, p) && a == b => true,
        ([_, a @ ..], [_, b @ ..]) if a == b => true,
        ([_, rest @ ..], b) if rest == b => true,
        (a, [_, rest @ ..]) => a == rest,
        _ => false,
    }
}

/// All that this label can be found by.
pub fn names_of(key: &str) -> Vec<String> {
    get(key).map_or_else(Vec::new, |l| [std::slice::from_ref(&l.text), &l.aliases].concat())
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
    fn one_wrong_letter_is_put_right() {
        let mended = |typed| {
            let names = ["Gaussian Blur", "Curves", "Fill colour"].map(str::to_owned);
            super::mended(typed, names)
        };
        for typed in ["gausian", "gaussain", "gausssian", "gaussiam", "Gausi"] {
            assert_eq!(mended(typed).as_deref(), Some("gaussian"), "{typed}");
        }
        assert_eq!(mended("gausian blur 80").as_deref(), Some("gaussian blur 80"));
        for no in ["curves", "curvs blr2x", "sharpen", "", "blrr", "gassiam"] {
            assert_eq!(mended(no), None, "{no}");
        }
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
