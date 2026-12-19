//! Distinguish a multiple-choice label from an algebraic symbol. A quantity
//! heading alone is ambiguous. Require the submission to have already given
//! that very subject a closed numerical result in the preceding math span.
use super::{
    binding,
    calculation::{
        competing_value, derived_equation, field, numeric_result, same_subject, terminal_math,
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
    if named.is_none() && !line.contains("term") && !line.contains(" of the ") {
        return false;
    }
    let Some((work, equation)) = terminal_math(prior) else {
        return false;
    };
    let Some(subject) = named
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
        || !numeric_result(rhs)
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
    let before = before.trim_end_matches([' ', '\t']);
    if !before.is_empty() && !before.ends_with('\n') {
        return false;
    }
    let Some(step) = rest.strip_prefix("next, ") else {
        return false;
    };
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
        ]
        .contains(&verb)
}

// A method or the name of a mathematical object can contain a word that
// otherwise marks a different answer or subproblem. Match both sides of the
// phrase. In particular, "part II" and "the following answer" stay ambiguous.
fn calculation_phrase(lower: &str, word: &str) -> bool {
    if !matches!(word, "part" | "parts" | "other" | "following" | "result") {
        return false;
    }
    let (before, tail) = lower.split_at(super::pos(lower, word));
    let after = &tail[word.len()..];
    match word {
        "part" | "parts" => {
            binding::mathematical_part(lower, word)
                && (after.starts_with(['.', ','])
                    || [
                        " of ",
                        " and ",
                        " is ",
                        " are ",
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
                    " formula:",
                    " relation:",
                    " identity:",
                ]
                .iter()
                .any(|s| after.starts_with(s))
        }
        "result" => {
            (before.ends_with("substituting this ") && after.starts_with(" into "))
                || (matches!(before.strip_suffix("as a "),Some(s) if s.is_empty() || s.ends_with(['\n',' ']))
                    && after.starts_with(", "))
        }
        _ => false,
    }
}

fn clear_work(work: &str, labels: u32, subject: &str, result: &str) -> bool {
    let end = work.trim_end();
    let intro = end.lines().next_back().unwrap_or("").trim();
    if (!intro.is_empty()
        && !end.ends_with([':', ',', '.', ']'])
        && !end.ends_with(":**")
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
        || work.contains(['~', '?', '"', '“', '”', '≈', '\u{60}'])
        || work.lines().any(binding::part_heading)
    {
        return false;
    }
    let lower = work.to_ascii_lowercase();
    !competing_value(work, &lower, subject, Some(result))
        && ![
            "the value is",
            "the correct",
            "is correct",
            "is right",
            "the solution is",
            "given that:",
        ]
        .iter()
        .any(|s| lower.contains(s))
        && !lower
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|word| {
                if word.is_empty()
                    || (word == "next" && calculation_step(&lower, word))
                    || calculation_phrase(&lower, word)
                {
                    return false;
                }
                let source = &work.as_bytes()[super::pos(&lower, word)..][..word.len()];
                let first = source[0];
                let label = first.is_ascii_uppercase()
                    && labels & (1 << (first - b'A')) != 0
                    && (source.len() <= 2 || !source[1..].iter().all(u8::is_ascii_lowercase))
                    && !(source == b"By"
                        && lower[super::pos(&lower, word) + 2..]
                            .strip_prefix(' ')
                            .and_then(|tail| tail.split_ascii_whitespace().next())
                            .is_some_and(|s| s.ends_with("ing")));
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
