use super::{ambiguous, declaration, sentence_starts, without_connector};
use crate::{Domain, Fault};

// A condition attached to an introduction cannot be discarded when extracting
// the final expression. Conditions inside the answer are parsed with the formula.
pub(super) fn check_intro(prior: &str, domain: &Domain, at: usize) -> Result<(), Fault> {
    if !matches!(
        domain,
        Domain::RationalFunction(_) | Domain::Multivariate(_) | Domain::Periodic(_)
    ) {
        return Ok(());
    }
    let line = prior
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !without_connector(line).is_empty() && declaration(line, domain) != Some(""))
        .unwrap_or("");
    let sentence = sentence_starts(line)
        .rfind(|(before, tail)| !before.ends_with([';', '；']) && !tail.is_empty())
        .map_or(line, |(_, tail)| tail);
    let relation = has_domain_relation(sentence);
    let qualified = uses_conditional_language(sentence, |word| match domain {
        Domain::Multivariate(names) => names.contains_word(word),
        Domain::Periodic(_) => word.len() == 1 && word.as_bytes()[0].is_ascii_lowercase(),
        Domain::RationalFunction(variable) => {
            word.starts_with(*variable) && word.len() == variable.len_utf8()
                || crate::variable::greek(*variable).is_some_and(|g| &g.command[1..] == word)
        }
        _ => false,
    });
    let partial_family = || {
        let mut words = sentence
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .peekable();
        let mut previous = "";
        let index_name = |w: &str| w.len() == 1 && w.as_bytes()[0].is_ascii_lowercase();
        while let Some(word) = words.next() {
            if [
                "even",
                "odd",
                "positive",
                "negative",
                "nonzero",
                "nonnegative",
                "nonpositive",
                "natural",
                "prime",
            ]
            .iter()
            .any(|q| word.eq_ignore_ascii_case(q))
                && (index_name(previous) || words.peek().is_some_and(|w| index_name(w)))
            {
                return true;
            }
            if !word.eq_ignore_ascii_case("is") && !word.eq_ignore_ascii_case("being") {
                previous = word;
            }
            if ["some", "partial", "subset", "excluding", "except"]
                .iter()
                .any(|s| word.eq_ignore_ascii_case(s))
                || word.eq_ignore_ascii_case("one")
                    && words.peek().is_some_and(|w| {
                        ["family", "solution", "branch", "possible"]
                            .iter()
                            .any(|s| w.eq_ignore_ascii_case(s))
                    })
            {
                return true;
            }
        }
        false
    };
    if matches!(domain, Domain::Periodic(_)) && (relation || qualified || partial_family()) {
        return Err(ambiguous(
            "put index restrictions and all solution families inside the final periodic answer",
        )
        .at(at));
    }
    if matches!(domain, Domain::Multivariate(_))
        && (qualified || relation || sentence.contains('='))
    {
        return Err(ambiguous("expected an unconditional polynomial answer").at(at));
    }
    if relation || qualified {
        return Err(
            ambiguous("put domain restrictions inside the final rational-function answer").at(at),
        );
    }
    Ok(())
}

// Long TeX derivations are often entirely ASCII. Check that before
// decoding every character to search for Unicode mathematical operators.
pub(super) fn has_division_sign(text: &str) -> bool {
    text.contains('/') || (!text.is_ascii() && text.contains(['÷', '⁄', '∕']))
}

pub(super) fn has_domain_relation(sentence: &str) -> bool {
    memchr::memchr2(b'<', b'>', sentence.as_bytes()).is_some()
        || (!sentence.is_ascii() && sentence.contains(['≠', '≤', '≥', '⩽', '⩾', '∈', '∉']))
        || sentence.contains("!=")
        || sentence.split('\\').skip(1).any(|rest| {
            let end = rest
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(rest.len());
            matches!(
                &rest[..end],
                "ne" | "neq"
                    | "le"
                    | "leq"
                    | "leqslant"
                    | "ge"
                    | "geq"
                    | "geqslant"
                    | "in"
                    | "notin"
            )
        })
}

pub(super) fn uses_conditional_language(
    sentence: &str,
    is_variable: impl Fn(&str) -> bool,
) -> bool {
    let mut words = sentence
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .peekable();
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("for")
            && words.peek().is_some_and(|next| {
                is_variable(next)
                    || [
                        "positive",
                        "negative",
                        "all",
                        "any",
                        "every",
                        "real",
                        "nonnegative",
                        "nonpositive",
                    ]
                    .iter()
                    .any(|marker| next.eq_ignore_ascii_case(marker))
            })
        {
            return true;
        }
        // Most words are already lowercase. Avoid comparing each word
        // against the entire list of conditional markers.
        if conditional_marker(word)
            || (word.len() <= 10
                && word.bytes().any(|c| c.is_ascii_uppercase())
                && conditional_marker(&word.to_ascii_lowercase()))
        {
            return true;
        }
    }
    false
}

pub(super) fn conditional_marker(word: &str) -> bool {
    matches!(
        word,
        "if" | "unless"
            | "when"
            | "whenever"
            | "where"
            | "provided"
            | "assuming"
            | "except"
            | "excluding"
            | "restricted"
            | "domain"
            | "nonzero"
            | "otherwise"
    )
}
