//! How names are written inside a saved expression. `@0` = the thing at place 0 of `Expression::refs`, `@param.radius`
//! = a word of the app by its code name, `@@` = a real @. Nothing here knows what the names are.

/// A piece of a saved expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece<'a> {
    Code(&'a str),
    /// Place in `refs`.
    Ref(usize),
    /// Code name of a word in `app_labels`.
    Word(&'a str),
}

pub fn pieces(source: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find('@') {
        let (code, token) = rest.split_at(at);
        let name = token.get(1..).unwrap_or_default();
        if name.starts_with('@') {
            let (code, after) = rest.split_at(at + 1);
            out.push(Piece::Code(code));
            rest = after.get(1..).unwrap_or_default();
            continue;
        }
        out.push(Piece::Code(code));
        let end = name.find(|c: char| !is_word(c)).unwrap_or(name.len());
        let (name, after) = name.split_at(end);
        out.push(name.parse().map_or(Piece::Word(name), Piece::Ref));
        rest = after;
    }
    out.push(Piece::Code(rest));
    out
}

pub fn escaped(code: &str) -> String {
    code.replace('@', "@@")
}

pub fn can_be_word(name: &str) -> bool {
    !name.is_empty() && name.chars().all(is_word) && name.parse::<usize>().is_err()
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_at_sign_is_never_taken_for_a_name() {
        let typed = "'me@0.no' + `@param.radius` // @1";
        assert_eq!(pieces(&escaped(typed)).iter().map(code).collect::<String>(), typed);
        let saved = "layer(@0).effect(@12)(@param.radius) + '@@7'";
        let found: Vec<_> = pieces(saved).into_iter().filter(|p| !matches!(p, Piece::Code(_))).collect();
        assert_eq!(found, [Piece::Ref(0), Piece::Ref(12), Piece::Word("param.radius")]);
    }

    fn code<'a>(piece: &Piece<'a>) -> &'a str {
        if let Piece::Code(c) = piece { c } else { "?" }
    }
}
