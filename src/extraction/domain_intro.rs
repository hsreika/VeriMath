use super::{ambiguous, declaration, sentence_starts, without_connector};
use crate::{Domain, Fault};

// A condition attached to an introduction cannot be discarded when extracting
// the final expression. Conditions inside the answer are parsed with the formula.
pub(super) fn check_intro(prior: &str, domain: &Domain, at: usize) -> Result<(), Fault> {
    if !matches!(
        domain,
        Domain::RationalFunction(_) | Domain::Multivariate(_)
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
    let relation = sentence.contains(['<', '>', '≠', '≤', '≥', '⩽', '⩾', '∈', '∉'])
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
        });
    let qualified = uses_conditional_language(sentence, |word| match domain {
        Domain::Multivariate(names) => names.contains_word(word),
        Domain::RationalFunction(variable) => {
            word.starts_with(*variable) && word.len() == variable.len_utf8()
                || crate::variable::greek(*variable).is_some_and(|g| &g.command[1..] == word)
        }
        _ => false,
    });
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

fn uses_conditional_language(sentence: &str, is_variable: impl Fn(&str) -> bool) -> bool {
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
        if [
            "if",
            "unless",
            "when",
            "whenever",
            "where",
            "provided",
            "assuming",
            "except",
            "excluding",
            "restricted",
            "domain",
            "nonzero",
            "otherwise",
        ]
        .iter()
        .any(|marker| word.eq_ignore_ascii_case(marker))
        {
            return true;
        }
    }
    false
}
