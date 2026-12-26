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
    let qualified = uses_conditional_language(sentence, |word| variable(domain, word));
    if matches!(domain, Domain::Periodic(_)) && (relation || qualified || partial_family(sentence))
    {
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

fn variable(domain: &Domain, word: &str) -> bool {
    match domain {
        Domain::Multivariate(names) => names.contains_word(word),
        Domain::Periodic(_) => word.len() == 1 && word.as_bytes()[0].is_ascii_lowercase(),
        Domain::RationalFunction(variable) | Domain::Math(variable, _) => {
            word.starts_with(*variable) && word.len() == variable.len_utf8()
                || crate::variable::greek(*variable).is_some_and(|g| &g.command[1..] == word)
        }
        _ => false,
    }
}

fn partial_family(sentence: &str) -> bool {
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
}

// A new sentence or heading doesn't restore a function's discarded domain.
// Only examine the visible prefix. The parser owns exclusions in the answer,
// including guards retained when a fraction simplifies to a constant.
pub(crate) fn check_domain_history(
    visible: &str,
    answer: &str,
    domain: &Domain,
    at: usize,
) -> Result<(), Fault> {
    let prior = super::visible_prefix(visible, answer).trim();
    if prior.is_empty() {
        return Ok(());
    }
    let periodic = matches!(domain, Domain::Periodic(_));
    // Work in clauses to avoid joining a subject in one equation to a
    // comparison or conditional explanation in an unrelated step.
    let restricted = prior
        .split(['.', ';', '。', '；', ',', '，'])
        .any(|clause| restricted_clause(clause, domain) || periodic && partial_family(clause));
    if restricted {
        return Err(ambiguous(if periodic {
            "put index restrictions and all solution families inside the final periodic answer"
        } else {
            "cannot discard a domain restriction before the submitted expression"
        })
        .at(at));
    }
    Ok(())
}

fn restricted_clause(clause: &str, domain: &Domain) -> bool {
    let mut conditional = false;
    let mut solving = false;
    let mut solving_for = false;
    let mut signed = false;
    let mut qualified = false;
    let explicit = super::any_word(clause, false, |word| {
        if variable(domain, word) {
            let tail = clause[super::pos(clause, word) + word.len()..].trim_start();
            // A worked example ("for x=2 ...") is distinct from a restriction.
            // A bare exclusion can also occur without an introductory word.
            // "Solve for x: ..." introduces a calculation. A restriction
            // on the variable itself ("solve for x > 0") still applies.
            let subject = solving_for && {
                let rest = tail
                    .strip_prefix(r"\)")
                    .or_else(|| tail.strip_prefix('$'))
                    .unwrap_or(tail)
                    .trim_start();
                rest.starts_with(':') || rest.starts_with("by ")
            };
            qualified |= conditional && !subject && !tail.starts_with('=');
            solving = false;
            solving_for = false;
            conditional = false;
            return signed
                || tail.starts_with("!=")
                || tail.starts_with('≠')
                || tail.strip_prefix(r"\ne").is_some_and(|s| {
                    !s.strip_prefix('q')
                        .unwrap_or(s)
                        .starts_with(|c: char| c.is_ascii_alphabetic())
                });
        }
        let mut buf = [0; 13];
        let lower;
        let word = if word.len() <= buf.len() {
            lower = super::lowercase(word, &mut buf);
            lower.as_ref()
        } else {
            word
        };
        let sign = matches!(
            word,
            "positive"
                | "negative"
                | "nonnegative"
                | "nonpositive"
                | "even"
                | "odd"
                | "natural"
                | "integer"
                | "prime"
        );
        // "For positive x" and "when x is positive" both qualify the
        // argument. "f(x) is even" only describes a function.
        solving_for = solving && word == "for";
        solving = matches!(word, "solve" | "solving" | "solved");
        signed = conditional && sign;
        if sign && qualified {
            return true;
        }
        conditional = matches!(
            word,
            "for"
                | "assume"
                | "suppose"
                | "when"
                | "where"
                | "if"
                | "whenever"
                | "unless"
                | "provided"
                | "assuming"
                | "except"
                | "excluding"
                | "only"
        );
        matches!(
            word,
            "undefined"
                | "domain"
                | "restrict"
                | "restricted"
                | "excluded"
                | "excluding"
                | "restriction"
                | "restrictions"
                | "nonzero"
                | "singularity"
                | "singularities"
        )
    });
    explicit || qualified && has_domain_relation(clause)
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

pub(super) fn quantifier(word: &str) -> bool {
    [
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
    .any(|marker| word.eq_ignore_ascii_case(marker))
}

pub(super) fn uses_conditional_language(
    sentence: &str,
    is_variable: impl Fn(&str) -> bool,
) -> bool {
    // "For" qualifies the following word, even across punctuation.
    let mut after_for = false;
    super::any_word(sentence, false, |word| {
        if after_for && (is_variable(word) || quantifier(word)) {
            return true;
        }
        // Most words are already lowercase. Avoid comparing each word
        // against the entire list of conditional markers.
        after_for = word.eq_ignore_ascii_case("for");
        conditional_marker(word)
            || (word.len() <= 10
                && word.bytes().any(|c| c.is_ascii_uppercase())
                && conditional_marker(&super::lowercase(word, &mut [0; 10])))
    })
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
