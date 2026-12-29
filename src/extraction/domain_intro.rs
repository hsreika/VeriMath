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
            if variable.is_ascii() {
                return word.as_bytes() == [*variable as u8];
            }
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
    let check =
        |clause: &str| restricted_clause(clause, domain) || periodic && partial_family(clause);
    let restricted = if prior.is_ascii() {
        // Exactly three separators are possible here. Check every clause
        // in source order, including the one after the final separator.
        let mut start = 0;
        memchr::memchr3_iter(b'.', b';', b',', prior.as_bytes())
            .chain(std::iter::once(prior.len()))
            .any(|end| {
                let clause = &prior[start..end];
                start = end + 1;
                check(clause)
            })
    } else {
        prior.split(['.', ';', '。', '；', ',', '，']).any(check)
    };
    if restricted
        || matches!(domain,Domain::Math(name,kind) if super::real_history::exceptional_claim(prior, *name,*kind==crate::AnswerType::Interval))
    {
        return Err(ambiguous(if periodic {
            "put index restrictions and all solution families inside the final periodic answer"
        } else {
            "cannot discard a domain restriction before the submitted expression"
        })
        .at(at));
    }
    Ok(())
}

fn sign_predicate(word: &str) -> bool {
    matches!(
        word,
        "positive"
            | "negative"
            | "nonnegative"
            | "nonpositive"
            | "nonzero"
            | "even"
            | "odd"
            | "natural"
            | "integer"
            | "integral"
            | "prime"
            | "rational"
            | "irrational"
    )
}

// Check that the variable is the subject of the predicate. A statement
// about "the coefficient of x" or "the slope at x" does not constrain x.
// Looking back at most one short phrase keeps repeated checks linear.
fn variable_subject(before: &str) -> bool {
    let window = &before[before.ceil_char_boundary(before.len().saturating_sub(96))..];
    let lead = window.rsplit(['\r', '\n']).next().unwrap_or("").trim();
    let lead = lead.strip_suffix('\\').unwrap_or(lead);
    let lead = lead
        .strip_suffix(r"\(")
        .or_else(|| lead.strip_suffix(r"\["))
        .unwrap_or(lead)
        .trim_end_matches('$')
        .trim_end();
    if lead.is_empty() || lead.ends_with([':', '<', '>', '≤', '≥']) {
        return true;
    }
    let mut buf = [0; 96];
    let intro = super::lowercase(lead, &mut buf);
    matches!(
        intro.as_ref(),
        "let"
            | "take"
            | "the variable"
            | "the parameter"
            | "we require"
            | "we require that"
            | "we know"
            | "we know that"
            | "given"
            | "given that"
            | "since"
            | "here"
            | "because"
    )
}

// Look only at a short predicate immediately attached to the variable.
// In particular the ')' in f(x) and the '^' in x^2 cannot be skipped.
// TeX closing delimiters are allowed directly after a single symbol.
pub(super) fn variable_predicate(tail: &str, scoped: bool) -> bool {
    let tail = tail
        .strip_prefix(r"\)")
        .or_else(|| tail.strip_prefix(r"\]"))
        .or_else(|| tail.strip_prefix("$$"))
        .or_else(|| tail.strip_prefix('$'))
        .unwrap_or(tail)
        .trim_start();
    let Some(&first) = tail.as_bytes().first() else {
        return false;
    };
    if !predicate_start(first) {
        return false;
    }
    let boundary = tail.floor_char_boundary(128.min(tail.len()));
    let line = tail[..boundary].lines().next().unwrap_or("");
    if line.starts_with(['=', '<', '>', '≤', '≥', '⩽', '⩾'])
        || line.strip_prefix('\\').is_some_and(|cmd| {
            matches!(
                cmd.split(|c: char| !c.is_ascii_alphabetic()).next(),
                Some("le" | "leq" | "leqslant" | "ge" | "geq" | "geqslant")
            )
        })
    {
        if scoped && !line.starts_with('=') {
            return true;
        }
        // In a substitution only an explicit requirement can narrow the
        // domain. Check the last word before normalizing any other text.
        let end = line.trim_end_matches(|c: char| !c.is_alphabetic());
        let last = end
            .rsplit(|c: char| !c.is_alphabetic())
            .next()
            .unwrap_or("");
        return ["required", "mandatory", "necessary", "only"]
            .iter()
            .any(|word| last.eq_ignore_ascii_case(word));
    }
    let mut buf = [0; 128];
    let fragment = super::lowercase(line, &mut buf);
    let s = fragment.as_ref();
    if let Some(set) = s
        .strip_prefix('∈')
        .or_else(|| {
            s.strip_prefix(r"\in")
                .filter(|r| !r.starts_with(char::is_alphabetic))
        })
        .or_else(|| s.strip_prefix("in "))
    {
        let set = set.trim_start();
        return set.starts_with(['(', '[', '{', 'ℕ', 'ℤ', 'ℚ'])
            || set.starts_with(r"\{")
            || set.strip_prefix(r"\mathbb").is_some_and(|r| {
                ["{n}", "{q}", "{z}"]
                    .iter()
                    .any(|k| r.trim_start().starts_with(k))
            })
            || set.starts_with(r"\left")
            || matches!(set.split_whitespace().next(), Some("z" | "n" | "q"));
    }
    if super::after_lead(s, &["must satisfy"]).is_some_and(|rest| !rest.is_empty()) {
        return true;
    }
    if s.starts_with('∉')
        || s.strip_prefix(r"\notin")
            .is_some_and(|r| !r.starts_with(char::is_alphabetic))
        || super::after_lead(
            s,
            &[
                "is never",
                "cannot be",
                "cannot equal",
                "is required",
                "may not be",
                "belongs to",
                "must not",
                "is not equal to",
            ],
        )
        .is_some()
    {
        return true;
    }
    if let Some(rest) = super::after_lead(s, &["is", "must be", "can only be", "be", "to be"]) {
        let mut words = rest
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty());
        let noun = words.find(|w| {
            !matches!(
                *w,
                "strictly" | "an" | "a" | "always" | "not" | "non" | "be" | "only"
            )
        });
        return noun.is_some_and(|w| {
            sign_predicate(w) || matches!(w, "greater" | "less" | "above" | "below")
        }) || rest.starts_with("not zero")
            || rest.starts_with("not 0");
    }
    false
}

// Only the words immediately introducing a variable can bind it. Keep an
// assumption distinct from a numerical substitution ("for x = 2").
#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Intro {
    #[default]
    None,
    Solving,
    SolveFor,
    Condition,
    Assumption,
    Signed,
}

impl Intro {
    fn conditional(self) -> bool {
        matches!(self, Self::Condition | Self::Assumption | Self::SolveFor)
    }
}

fn restricted_clause(clause: &str, domain: &Domain) -> bool {
    let mut intro = Intro::None;
    let mut quantified = false;
    let mut qualified = false;
    let explicit = super::any_word(clause, false, |word| {
        if variable(domain, word) {
            let start = super::pos(clause, word);
            let tail = clause[start + word.len()..].trim_start();
            // A worked example ("for x=2 ...") is distinct from a restriction.
            // A bare exclusion can also occur without an introductory word.
            // "Solve for x: ..." introduces a calculation. A restriction
            // on the variable itself ("solve for x > 0") still applies.
            let marker = std::mem::take(&mut intro);
            let subject = marker == Intro::SolveFor && {
                let rest = tail
                    .strip_prefix(r"\)")
                    .or_else(|| tail.strip_prefix('$'))
                    .unwrap_or(tail)
                    .trim_start();
                rest.starts_with(':') || rest.starts_with("by ")
            };
            let scoped = marker.conditional() && !subject;
            // A theorem valid "for every real x" may contain a comparison
            // elsewhere in the same sentence. A quantifier needs a predicate
            // on the variable itself to narrow the domain.
            qualified |= scoped && !quantified && !tail.starts_with('=');
            quantified = false;
            return marker == Intro::Signed
                || (marker == Intro::Assumption && tail.starts_with('='))
                || (variable_predicate(tail, scoped)
                    && (scoped || variable_subject(&clause[..start])))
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
        // Carry a condition across a quantifier. "For all real x" alone
        // imposes no new restriction.
        let sign = (qualified || intro.conditional()) && sign_predicate(word);
        intro = match word {
            "solve" | "solving" | "solved" => Intro::Solving,
            "for" if intro == Intro::Solving => Intro::SolveFor,
            "for" | "allow" | "when" | "require" | "if" if intro == Intro::Assumption => {
                return false;
            }
            "real" if intro == Intro::Signed => return false,
            "that" | "strictly" | "a" | "an" if intro.conditional() => return false,
            "all" | "every" | "any" | "each" | "real" if intro.conditional() => {
                quantified = true;
                return false;
            }
            "assume" | "suppose" | "assuming" | "provided" | "unless" | "only" => Intro::Assumption,
            "if" | "for" | "when" | "where" | "whenever" | "except" | "excluding" => {
                Intro::Condition
            }
            _ if intro.conditional() && sign => Intro::Signed,
            _ => Intro::None,
        };
        quantified = false;
        // "A rational function" or "the integral" in a later step is not
        // a sign condition. Read these terms only in a direct predicate.
        if sign && qualified && !matches!(word, "integral" | "rational" | "irrational") {
            return true;
        }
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

pub(super) fn predicate_start(first: u8) -> bool {
    !first.is_ascii()
        || matches!(
            first.to_ascii_lowercase(),
            b'i' | b'm' | b'c' | b'b' | b't' | b'=' | b'<' | b'>' | b'\\'
        )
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
