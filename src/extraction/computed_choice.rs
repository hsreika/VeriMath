//! Distinguish a multiple-choice label from an algebraic symbol. A quantity
//! heading alone is ambiguous. Require the submission to have already given
//! that very subject a closed numerical result in the preceding math span.
use super::{
    binding,
    calculation::{
        competing_value, computed_result, derived_equation, field, same_subject, terminal_math,
    },
    choice_subject, disclaims_answer, option_review,
};
use crate::Domain;

pub(super) fn confirms(prior: &str, line: &str, answer: &str, domain: &Domain) -> bool {
    let Domain::Choices(labels) = domain else {
        return false;
    };
    let [b @ b'A'..=b'Z'] = *answer.trim().as_bytes() else {
        return false;
    };
    if labels & (1 << (b - b'A')) == 0 || line.len() > 256 || prior.len() > 16_384 {
        return false;
    }
    let named = choice_subject::named(line);
    if named.is_none() && !line.contains("term") && !line.contains(" of ") {
        return false;
    }
    let Some((work, equation)) = terminal_math(prior) else {
        return false;
    };
    let Some(subject) = named
        .or_else(|| choice_subject::magnitude(line, equation))
        .or_else(|| choice_subject::indexed(line, equation, work))
        .or_else(|| choice_subject::described(line, equation, work))
    else {
        return false;
    };
    let Some((lhs, rhs)) = derived_equation(equation, subject) else {
        return false;
    };
    if !same_subject(lhs, subject)
        || !field(subject)
        || (lhs.trim() != subject && !field(lhs.trim()))
        || !subject.contains(|c: char| c.is_ascii_alphabetic())
        || !computed_result(subject, rhs)
        || (subject.contains('|') && !choice_subject::consistent_magnitude(subject, rhs, work))
    {
        return false;
    }
    // The label must not have a competing use as a variable, a point, a
    // choice discussed in the work or a selection in an earlier answer.
    !equation
        .bytes()
        .any(|c| c.is_ascii_uppercase() && labels & (1 << (c - b'A')) != 0)
        && clear_work(
            work,
            *labels,
            subject,
            rhs.rsplit('=').next().unwrap_or("").trim(),
        )
}

// "Next, we calculate ..." can open a step in the derivation. Keep
// directives about the next line, answer or example out of this grammar.
fn calculation_step(lower: &str, next: &str) -> bool {
    let (before, rest) = lower.split_at(super::pos(lower, next));
    // In synthetic division "next" can refer to a coefficient. Require
    // the operation, the object, and the start of a calculation.
    if before
        .strip_suffix("add the ")
        .is_some_and(|s| !s.ends_with(char::is_alphabetic))
        && let Some(after) = rest.strip_prefix("next coefficient:")
    {
        let math = after.trim_start();
        return math.is_empty() || math.starts_with(r"\(") || math.starts_with(r"\[");
    }
    let before = before.trim_end_matches([' ', '\t']);
    if !before.is_empty() && !before.ends_with('\n') {
        return false;
    }
    let Some(step) = rest.strip_prefix("next, ") else {
        return false;
    };
    if let Some(noun) = step.strip_prefix("we need the ") {
        return [
            "equation ",
            "interval ",
            "dot product ",
            "value of ",
            "coefficient of ",
            "sum of ",
            "slope of ",
            "area of ",
            "derivative of ",
        ]
        .iter()
        .any(|word| noun.starts_with(word));
    }
    let step = step
        .strip_prefix("we need to ")
        .or_else(|| step.strip_prefix("we "))
        .unwrap_or(step);
    let Some((verb, object)) = step.split_once(' ') else {
        return false;
    };
    !object.is_empty()
        && !object.starts_with(char::is_whitespace)
        && [
            "calculate",
            "compute",
            "compare",
            "distribute",
            "cross-multiply",
            "find",
            "solve",
            "evaluate",
            "expand",
            "simplify",
            "determine",
            "use",
            "substitute",
            "multiply",
            "divide",
            "express",
            "apply",
            "consider",
            "check",
            "convert",
            "square",
            "differentiate",
            "integrate",
            "factor",
            "combine",
            "subtract",
            "add",
            "equate",
            "rewrite",
            "rearrange",
            "recall",
            "isolate",
            "take",
            "complete",
            "verify",
            "recognize",
            "observe",
            "note",
        ]
        .contains(&verb)
}

// A complete rule about two vectors is local to its own sentence. Match
// both clauses, without interpreting an open condition on the submission
// as a step in the work. This does not check the derivation of the result.
fn vector_rule(before: &str, after: &str) -> bool {
    let boundary = |s: &str| {
        let lead = s.trim_end_matches([' ', '\t']);
        lead.is_empty()
            || lead.ends_with(['.', '\n'])
            || lead.ends_with("the fact that")
            || lead.ends_with("the property that")
    };
    let Some((clause, rest)) =
        after[..after.floor_char_boundary(after.len().min(128))].split_once('.')
    else {
        return false;
    };
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return false;
    }
    let condition = |relation: &str| {
        if before.strip_suffix(relation).is_some_and(boundary) {
            return Some(clause);
        }
        if !boundary(before) {
            return None;
        }
        let consequence = clause
            .strip_prefix(relation.trim_end())?
            .strip_prefix(", ")?;
        Some(consequence.strip_prefix("then ").unwrap_or(consequence))
    };
    [
        (
            "two vectors are perpendicular ",
            "their dot product is zero",
        ),
        ("two vectors are orthogonal ", "their dot product is zero"),
        (
            "two vectors are parallel ",
            "one is a scalar multiple of the other",
        ),
        (
            "two vectors are parallel ",
            "one must be a scalar multiple of the other",
        ),
    ]
    .iter()
    .any(|(a, b)| condition(a) == Some(*b))
}

// A method or the name of a mathematical object can contain a word that
// otherwise marks a different answer or subproblem. Match both sides of the
// phrase. In particular, "part II" and "the following answer" stay ambiguous.
fn calculation_phrase(lower: &str, word: &str) -> bool {
    if !matches!(
        word,
        "part" | "parts" | "other" | "following" | "result" | "when" | "if"
    ) {
        return false;
    }
    let (before, tail) = lower.split_at(super::pos(lower, word));
    let after = &tail[word.len()..];
    match word {
        "if" | "when" => after
            .strip_prefix(' ')
            .is_some_and(|tail| vector_rule(before, tail)),
        "part" | "parts" => {
            binding::mathematical_part(lower, word)
                && (after.starts_with(['.', ',', ':'])
                    || after.starts_with("**:")
                    || [
                        " of ",
                        " and ",
                        " equal to ",
                        " is ",
                        " are ",
                        " equation:",
                        " must be ",
                        " equals ",
                        r" \(",
                        " $",
                    ]
                    .iter()
                    .any(|s| after.starts_with(s)))
        }
        "other" => {
            [
                "perpendicular to each ",
                "parallel to each ",
                "equal to each ",
                "multiples of each ",
                "multiple of the ",
            ]
            .iter()
            .any(|s| before.ends_with(s))
                && after.starts_with(['.', ',', ':', ';'])
        }
        "following" => {
            before.ends_with("the ")
                && [
                    " equation:",
                    " equations:",
                    " system of equations:",
                    " properties:",
                    " sums:",
                    " formula:",
                    " relation:",
                    " identity:",
                ]
                .iter()
                .any(|s| after.starts_with(s))
        }
        "result" => {
            ((before.ends_with("substituting this ") || before.ends_with("substitute this "))
                && after.starts_with(" into "))
                || (before.ends_with("the ") && after.starts_with(" of the scalar multiplication"))
                || (before.ends_with("for the ")
                    && after.starts_with(" to be a real number, the imaginary part must be zero:"))
                || (matches!(before.strip_suffix("as a "),Some(s) if s.is_empty() || s.ends_with(['\n',' ']))
                    && after.starts_with(", "))
        }
        _ => false,
    }
}

fn calculation_word(before: &str, word: &str, after: &str) -> bool {
    if word != "By" {
        return super::choices::article(before.trim_end(), word, after);
    }
    let Some(tail) = after.strip_prefix(' ') else {
        return false;
    };
    tail.split_ascii_whitespace()
        .next()
        .is_some_and(|s| s.ends_with("ing"))
        || [
            "induction,",
            "definition,",
            "the definition of ",
            "the symmetry of ",
        ]
        .iter()
        .any(|phrase| tail.starts_with(phrase))
}

// Use byte boundaries only when every character is ASCII. In particular,
// a typographic apostrophe inside a contraction belongs to the word.
fn any_word(text: &str, mut test: impl FnMut(&str) -> bool) -> bool {
    if !text.is_ascii() {
        return text
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|word| !word.is_empty() && test(word));
    }
    let mut start = 0;
    for (i, b) in text.bytes().enumerate() {
        if !b.is_ascii_alphabetic() && b != b'\'' {
            if i > start && test(&text[start..i]) {
                return true;
            }
            start = i + 1;
        }
    }
    start < text.len() && test(&text[start..])
}

fn clear_work(work: &str, labels: u32, subject: &str, result: &str) -> bool {
    let end = work.trim_end();
    let intro = end.lines().next_back().unwrap_or("").trim();
    if (!intro.is_empty()
        && !end.ends_with([':', ',', '.', ']'])
        && !end.ends_with(":**")
        && ![", leading to", " leading to", ", so", ", and thus"]
            .iter()
            .any(|lead| {
                end.strip_suffix(lead)
                    .is_some_and(|s| s.ends_with(r"\)") || s.ends_with(r"\]") || s.ends_with('$'))
            })
        && intro != "-"
        && ![
            " find",
            " find that",
            " obtain",
            " get",
            " gives",
            " yields",
            " then",
            " have",
        ]
        .iter()
        .any(|s| end.ends_with(s)))
        || super::has_code_mark(work)
        || memchr::memchr2(b'?', b'"', work.as_bytes()).is_some()
        || (!work.is_ascii() && work.contains(['“', '”', '≈']))
        || work.lines().any(binding::part_heading)
    {
        return false;
    }
    let lower = work.to_ascii_lowercase();
    !competing_value(work, &lower, subject, Some(result))
        && ![
            "the value is",
            "the final value is",
            "the final result is",
            "the correct",
            "is correct",
            "is right",
            "the solution is",
            "given that:",
        ]
        .iter()
        .any(|s| lower.contains(s))
        && !any_word(&lower, |word| {
            let at = super::pos(&lower, word);
            let end = at + word.len();
            let source = &work.as_bytes()[at..end];
            let first = source[0];
            if source.len() == 1 && !first.is_ascii_uppercase() {
                return false;
            }
            if (word == "next" && calculation_step(&lower, word))
                || calculation_phrase(&lower, word)
            {
                return false;
            }
            let label = first.is_ascii_uppercase()
                && labels & (1 << (first - b'A')) != 0
                && (source.len() <= 2 || !source[1..].iter().all(u8::is_ascii_lowercase))
                && !calculation_word(&work[..at], &work[at..end], &work[end..]);
            label
                || source[1..]
                    .iter()
                    .any(|&c| c.is_ascii_uppercase() && labels & (1 << (c - b'A')) != 0)
                || disclaims_answer(word)
                || option_review::qualified(word)
                || binding::uncertain_result(word)
                || binding::disowns_calculation(&lower, word)
                || matches!(
                    word,
                    "case"
                        | "try"
                        | "trying"
                        | "under"
                        | "hypothesis"
                        | "assumption"
                        | "question"
                        | "sample"
                        | "think"
                        | "error"
                        | "bad"
                        | "unrelated"
                        | "incorrectly"
                        | "denied"
                        | "dismiss"
                        | "alternatively"
                        | "neither"
                        | "no"
                        | "ans"
                        | "possibilities"
                        | "other"
                        | "reply"
                        | "test"
                        | "result"
                        | "demonstration"
                        | "cases"
                        | "part"
                        | "parts"
                        | "answer"
                        | "answers"
                        | "option"
                        | "options"
                        | "choice"
                        | "choices"
                        | "select"
                        | "selected"
                        | "pick"
                        | "picked"
                        | "submit"
                        | "omit"
                        | "avoid"
                        | "conditional"
                        | "otherwise"
                        | "provided"
                        | "retracted"
                        | "approximately"
                        | "rounded"
                        | "likely"
                        | "would"
                        | "next"
                        | "following"
                        | "possible"
                )
        })
}
