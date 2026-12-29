//! Mathematical modifiers in the statement before a declared choice.
//! The claim may describe two possible scalar values or opposite properties.
//! Only the following explicit selection identifies a submitted label.

use super::{complete_boundaries, letters, stated_result};
use crate::extraction;

// A qualified claim after work is a narrower form than a simple choice.
// Require an explicit premise with a marked relation and bounded mathematical
// prose. An unknown verb or object could change the scope of the selection.
pub(super) fn framed_work(prior: &str) -> bool {
    let text = prior.trim();
    if text.is_empty() {
        return true;
    }
    if text.len() > 16_384
        || !text.contains(['=', '<', '>', '≥', '≤'])
        || !text.contains(['\\', '$'])
        || !complete_boundaries(text)
        || !letters::mathematical_letters(text, (1 << 26) - 1)
    {
        return false;
    }

    let mut buf = [0; 256];
    let lower = extraction::lowercase(text, &mut buf);
    let leads = [
        "given",
        "to solve",
        "to compute",
        "to find",
        "to evaluate",
        "to calculate",
        "to determine",
        "to simplify",
        "we need to",
        "we want to",
    ];
    extraction::after_lead(&lower, &leads).is_some_and(|s| !s.is_empty())
        && lower.is_ascii()
        && lower.lines().all(|line| {
            let mut start = 0;
            for (before, _) in extraction::sentence_starts(line) {
                if !step(&line[start..before.len()], start == 0) {
                    return false;
                }
                start = before.len();
            }
            step(&line[start..], false)
        })
}

fn step(sentence: &str, first: bool) -> bool {
    let body = sentence
        .trim_matches([' ', '\t', '*', '#', '-'])
        .trim_end_matches(['.', ':']);
    if body.is_empty() || matches!(body, "therefore" | "thus" | "hence" | "so") {
        return true;
    }
    if first && body.len() <= 2 && body.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    let mut math = body.contains(['\\', '$', '=']);
    let unknown = extraction::any_word(body, true, |word| {
        if math && word.len() == 1 && word.as_bytes()[0].is_ascii_alphabetic() {
            return false;
        }
        if matches!(word, "if" | "not" | "cannot") {
            let (before, tail) = body.split_at(extraction::pos(body, word));
            let last = before[before.len().saturating_sub(32)..]
                .split_ascii_whitespace()
                .next_back();
            let tail = &tail[word.len()..tail.len().min(192)];
            return match word {
                "if" => {
                    !matches!(
                        last,
                        Some("check" | "checking" | "determine" | "determining")
                    ) || !tail.contains("even") && !tail.contains("odd")
                }
                "not" => {
                    !matches!(last, Some("is" | "are"))
                        || ![
                            " odd",
                            " even",
                            " the zero function",
                            " arithmetic",
                            " geometric",
                        ]
                        .iter()
                        .any(|s| tail.starts_with(s))
                }
                _ => !tail.starts_with(" be "),
            };
        }
        // Adjacent factors in a discriminant, e.g. 4ac.
        if math
            && word.len() == 2
            && body[..extraction::pos(body, word)].ends_with(|c: char| c.is_ascii_digit())
        {
            return false;
        }
        match vocabulary(word) {
            Work::Topic => math = true,
            Work::Prose => (),
            Work::Unknown => return true,
        }
        false
    });
    math && !unknown
}

// Each sentence needs mathematical notation or an explicit topic.
// Unknown prose is deliberately outside this narrow grammar.
enum Work {
    Topic,
    Prose,
    Unknown,
}

fn vocabulary(word: &str) -> Work {
    match word {
        "arithmetic" | "geometric" | "sequence" | "series" => Work::Topic,
        "ratio" | "ratios" | "term" | "terms" | "sum" | "product" => Work::Topic,
        "difference" | "differences" | "equation" | "quadratic" => Work::Topic,
        "linear" | "expression" | "formula" | "solutions" => Work::Topic,
        "roots" | "numerator" | "denominator" | "function" => Work::Topic,
        "parity" | "domain" | "even" | "odd" | "symmetric" => Work::Topic,
        "dividing" | "multiplying" | "adding" | "subtracting" => Work::Topic,
        "factoring" | "substituting" | "simplify" | "simplifying" => Work::Topic,
        "simplifies" | "rearranging" | "expanding" => Work::Topic,
        "given" | "solve" | "solving" | "compute" | "computing" => Work::Prose,
        "find" | "evaluate" | "calculate" | "calculated" => Work::Prose,
        "determine" | "determining" | "check" | "checking" => Work::Prose,
        "checks" | "compare" | "comparing" | "combine" | "divide" => Work::Prose,
        "multiply" | "add" | "subtract" | "factor" | "substitute" => Work::Prose,
        "let" | "letting" | "rearrange" | "transforms" | "expand" => Work::Prose,
        "obtain" | "get" | "gives" | "shows" | "implies" => Work::Prose,
        "satisfies" | "holds" | "indicating" | "denote" | "notice" => Work::Prose,
        "have" | "know" | "start" | "need" | "want" | "follows" => Work::Prose,
        "be" | "is" | "are" | "equal" | "common" | "first" => Work::Prose,
        "second" | "third" | "fourth" | "fifth" | "sixth" => Work::Prose,
        "three" | "last" | "constant" | "value" | "values" => Work::Prose,
        "number" | "numbers" | "solution" | "root" | "sides" => Work::Prose,
        "form" | "standard" | "positive" | "negative" | "zero" => Work::Prose,
        "real" | "integer" | "square" | "power" | "parentheses" => Work::Prose,
        "origin" | "true" | "valid" | "necessary" | "left" => Work::Prose,
        "right" | "frac" | "dfrac" | "sqrt" | "cdot" | "times" => Work::Prose,
        "neq" | "le" | "ge" | "leq" | "geq" | "in" | "pi" | "pm" => Work::Prose,
        "text" | "ldots" | "cdots" | "quad" | "qquad" | "sin" => Work::Prose,
        "cos" | "tan" | "log" | "ln" | "big" | "bigg" | "the" => Work::Prose,
        "a" | "an" | "of" | "to" | "and" | "or" | "we" | "it" => Work::Prose,
        "where" | "which" | "that" | "this" | "these" | "each" => Work::Prose,
        "by" | "since" | "all" | "for" | "with" | "as" | "from" => Work::Prose,
        "both" | "neither" | "only" | "so" | "then" | "back" => Work::Prose,
        "into" | "inside" | "out" | "using" | "therefore" | "thus" => Work::Prose,
        "hence" | "however" | "next" | "about" | "consideration" => Work::Prose,
        "should" => Work::Prose,
        _ => Work::Unknown,
    }
}

// A complete mathematical subject, preserving the original case of symbols.
// Bindings are allowed only for the separately recognized property statement.
fn marked_subject(text: &str, binding: bool) -> bool {
    let Some(body) = text
        .strip_prefix(r"\(")
        .and_then(|tail| tail.strip_suffix(r"\)"))
    else {
        return false;
    };
    let expression = |s: &str| {
        let s = s.trim();
        s.contains(char::is_alphabetic) && extraction::calculation::field(s)
    };
    stated_result(text)
        && (expression(body)
            || binding
                && body.split_once('=').is_some_and(|(left, right)| {
                    expression(left) && extraction::calculation::field(right.trim())
                }))
}

// A length has a mathematical object, not an arbitrary prose description.
// Permit either a complete marked subject or a bounded geometry noun phrase.
fn length_subject(lower: &str, written: &str) -> bool {
    if marked_subject(written, false) {
        return true;
    }
    let lower = lower.strip_prefix("the ").unwrap_or(lower);
    let lower = ["other ", "remaining ", "shorter ", "longer "]
        .iter()
        .find_map(|qualifier| lower.strip_prefix(qualifier))
        .unwrap_or(lower);
    let (noun, object) = lower.split_once(" of the ").unwrap_or((lower, ""));
    [
        "base",
        "side",
        "leg",
        "segment",
        "diagonal",
        "radius",
        "diameter",
        "height",
        "width",
        "hypotenuse",
    ]
    .contains(&noun)
        && (lower == noun
            || [
                "triangle",
                "rectangle",
                "square",
                "parallelogram",
                "rhombus",
                "circle",
                "sphere",
                "cylinder",
                "cone",
            ]
            .contains(&object))
}

// The disjunct is an entire independent finite scalar, not a variable,
// operator, interval, sequence of values or quoted expression.
fn finite_disjunct(text: &str) -> bool {
    let text = text.trim();
    if text.len() > 128 {
        return false;
    }
    let body = if let Some(inner) = text.strip_prefix(r"\(") {
        let Some(inner) = inner.strip_suffix(r"\)") else {
            return false;
        };
        if !stated_result(text) {
            return false;
        }
        inner.trim()
    } else {
        if text.contains('\\') {
            return false;
        }
        text
    };
    if extraction::calculation::closed_constant(body) {
        return true;
    }
    let integer = |s: &str| {
        let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
        !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())
    };
    body.split_once('/')
        .is_some_and(|(numerator, denominator)| {
            let denominator = denominator.trim();
            integer(numerator.trim())
                && integer(denominator)
                && denominator.bytes().any(|b| matches!(b, b'1'..=b'9'))
        })
}

// Only explicit plural mathematical possibilities license "or" in this
// conclusion. A singular result or an alternative answer stays ambiguous.
pub(super) fn possible_scalar_values(lower: &str, written: &str, prior: &str) -> bool {
    if lower.len() > 512 {
        return false;
    }
    let lower = extraction::without_connector(lower);
    let written = &written[written.len() - lower.len()..];
    let Some((subject, values)) = lower.split_once(" are ") else {
        return false;
    };
    let valid_subject = if let Some(object) = subject.strip_prefix("the possible values of ") {
        let atom = &written[subject.len() - object.len()..subject.len()];
        if !marked_subject(atom, false) || prior.len() > 16_384 {
            return false;
        }
        let name = atom[2..atom.len() - 2].trim();
        if matches!(name.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z']) && !prior.is_empty() {
            // Do not resolve a separate binding of the same scalar by
            // choosing one of the alternatives, in either equation order.
            let mut buf = [0; 256];
            let lower = extraction::lowercase(prior, &mut buf);
            if extraction::calculation::earlier_value(prior, &lower, name)
                || prior.split('=').skip(1).any(|rhs| {
                    rhs.trim_start().strip_prefix(name).is_some_and(|tail| {
                        let tail = tail.trim_start();
                        tail.is_empty()
                            || tail.starts_with([',', ';', '$'])
                            || tail.starts_with(r"\)")
                            || tail.starts_with(r"\]")
                    })
                })
            {
                return false;
            }
        }
        true
    } else if let Some(object) = subject.strip_prefix("the possible lengths of ") {
        length_subject(
            object,
            &written[subject.len() - object.len()..subject.len()],
        )
    } else {
        false
    };
    if !valid_subject {
        return false;
    }
    let Some((first, second)) = values.split_once(" or ") else {
        return false;
    };
    let written = &written[written.len() - values.len()..];
    finite_disjunct(&written[..first.len()])
        && finite_disjunct(&written[written.len() - second.len()..])
}

// Opposed mathematical properties have a grammatical subject and fixed
// predicates. "Not" outside a complete such statement keeps its veto.
pub(super) fn property_negation(lower: &str, written: &str) -> bool {
    if lower.len() > 512 {
        return false;
    }
    let lower = extraction::without_connector(lower);
    let written = &written[written.len() - lower.len()..];
    let Some((subject, property)) = lower.split_once(" is ") else {
        return false;
    };
    let named = |name: &str| {
        subject == name
            || subject.strip_prefix(name).is_some_and(|tail| {
                tail.starts_with(' ')
                    && marked_subject(
                        written[subject.len() - tail.len()..subject.len()].trim_start(),
                        true,
                    )
            })
    };
    named("the function")
        && matches!(
            property,
            "even but not odd"
                | "odd but not even"
                | "an even function but not an odd function"
                | "an odd function but not an even function"
        )
        || named("the sequence")
            && matches!(
                property,
                "an arithmetic sequence but not a geometric sequence"
                    | "a geometric sequence but not an arithmetic sequence"
            )
}
