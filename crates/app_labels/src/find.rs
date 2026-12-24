//! How well what he types fits a name or one of its other names. The ONE matcher, for every search field.

use crate::get;

/// `None` = it does not fit. Higher is better. Every word he types must be found somewhere.
pub fn score(key: &str, typed: &str) -> Option<u32> {
    let label = get(key)?;
    let name = label.text.to_lowercase();
    let others: Vec<String> = label.aliases.iter().map(|a| a.to_lowercase()).collect();
    typed.to_lowercase().split_whitespace().try_fold(0, |sum, word| {
        let best = fit(&name, word).map(|n| n + 10);
        let other = others.iter().filter_map(|a| fit(a, word)).max();
        best.max(other).map(|n| sum + n)
    })
}

/// The same for a name he wrote himself, which is in no table.
pub fn fits(name: &str, typed: &str) -> Option<u32> {
    let name = name.to_lowercase();
    typed.to_lowercase().split_whitespace().try_fold(0, |sum, word| fit(&name, word).map(|n| sum + n))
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
    use super::score;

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
