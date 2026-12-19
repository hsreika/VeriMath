//! Distinguish a multiple-choice label from an algebraic symbol. A quantity
//! heading alone is ambiguous. Require the submission to have already given
//! that very subject a closed numerical result in the preceding math span.
use super::{binding, choices, disclaims_answer, option_review, without_connector};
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
    let Some(subject) = quantity(line) else {
        return false;
    };
    let Some((work, equation)) = terminal_math(prior) else {
        return false;
    };
    let Some((lhs, rhs)) = equation.split_once('=') else {
        return false;
    };
    if !same_subject(lhs, subject)
        || !field(subject)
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
        && clear_work(work, *labels)
        && !earlier_value(work, subject)
}

fn quantity(line: &str) -> Option<&str> {
    let line = without_connector(line.trim());
    let (head, tail) = line.split_at_checked("the value of ".len())?;
    if !head.eq_ignore_ascii_case("the value of ") {
        return None;
    }
    let body = tail.strip_suffix(" is")?.trim();
    body.strip_prefix(r"\(")
        .and_then(|s| s.strip_suffix(r"\)"))
        .or_else(|| body.strip_prefix('$')?.strip_suffix('$'))
        .map(str::trim)
}

fn terminal_math(prior: &str) -> Option<(&str, &str)> {
    let end = prior.trim_end();
    let end = end.strip_suffix('.').unwrap_or(end).trim_end();
    for (open, close) in [(r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")] {
        if let Some(body) = end.strip_suffix(close) {
            let (work, math) = body.rsplit_once(open)?;
            if math.len() > 512 || work.ends_with('$') || math.contains(close) {
                return None;
            }
            let math = math.trim();
            return Some((work, math.strip_suffix('.').unwrap_or(math).trim_end()));
        }
    }
    None
}

fn same_subject(left: &str, right: &str) -> bool {
    let unspaced = |c: &char| !c.is_whitespace();
    left.chars()
        .filter(unspaced)
        .eq(right.chars().filter(unspaced))
}

// An earlier closed assignment to the same quantity can be a competing
// result. Do not choose between them, even if the last result looks simpler.
fn earlier_value(work: &str, subject: &str) -> bool {
    for (count, (at, _)) in work.match_indices('=').enumerate() {
        if count >= 128 {
            return true;
        }
        let mut left = work[..at].chars().rev().filter(|c| !c.is_whitespace());
        if !subject
            .chars()
            .rev()
            .filter(|c| !c.is_whitespace())
            .all(|c| left.next() == Some(c))
        {
            continue;
        }
        let rhs = work[at + 1..].trim_start();
        let rhs = rhs.split(['=', ',', ';', '\n', '$']).next().unwrap_or("");
        let end = rhs.split_once(r"\)").map_or(rhs, |(n, _)| n);
        let end = end.split_once(r"\]").map_or(end, |(n, _)| n).trim();
        if literal(end.strip_suffix('.').unwrap_or(end).trim()) {
            return true;
        }
    }
    false
}

// Recognize the boundary of a calculation, without evaluating the derivation
// or mapping its numeric result to any option. No TeX prose or relation.
fn field(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with(['*', '/', '^', '_'])
        && !text.contains("/0")
        && !text.contains("}{0}")
        && !text.ends_with('\\')
        && choices::complete_boundaries(text)
        && text.bytes().all(|c| {
            c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || br"+-*/^_(){}\|.".contains(&c)
        })
        && text.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
            word.is_empty()
                || (word.len() == 1 && !text[..super::pos(text, word)].ends_with('\\'))
                || (text[..super::pos(text, word)].ends_with('\\')
                    && matches!(
                        word,
                        "frac"
                            | "dfrac"
                            | "tfrac"
                            | "sqrt"
                            | "pi"
                            | "cdot"
                            | "times"
                            | "left"
                            | "right"
                            | "sin"
                            | "cos"
                            | "tan"
                            | "alpha"
                            | "beta"
                            | "gamma"
                            | "delta"
                            | "theta"
                            | "lambda"
                            | "mu"
                            | "omega"
                            | "phi"
                            | "varphi"
                            | "sigma"
                    ))
        })
}

fn literal(value: &str) -> bool {
    let value = value.strip_prefix(['-', '+']).unwrap_or(value);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((n, d)) = [r"\frac{", r"\dfrac{", r"\tfrac{"]
        .iter()
        .find_map(|prefix| value.strip_prefix(prefix))
        .and_then(|s| s.strip_suffix('}'))
        .and_then(|s| s.split_once("}{"))
    {
        return digits(n.strip_prefix('-').unwrap_or(n))
            && digits(d)
            && d.bytes().any(|b| b != b'0');
    }
    value.split_once('.').map_or_else(
        || digits(value),
        |(whole, tail)| digits(whole) && digits(tail),
    )
}

fn numeric_result(rhs: &str) -> bool {
    let mut parts = rhs.rsplit('=');
    let value = parts.next().unwrap_or("").trim();
    literal(value)
        && parts.all(|step| {
            let step = step.trim();
            !literal(step) && field(step) && step.contains(|c: char| c.is_ascii_digit())
        })
}

fn clear_work(work: &str, labels: u32) -> bool {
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
    ![
        "the result is",
        "my result",
        "the value is",
        "my reply",
        "the correct",
        "is correct",
        "is right",
        "the solution is",
        "given that:",
        "do not",
        "do n't",
        "is not",
    ]
    .iter()
    .any(|s| lower.contains(s))
        && !lower
            .split(|c: char| !(c.is_alphabetic() || matches!(c, '\'' | '’')))
            .any(|word| {
                if word.is_empty() {
                    return false;
                }
                let source = &work.as_bytes()[super::pos(&lower, word)..][..word.len()];
                let first = source[0];
                let label = first.is_ascii_uppercase()
                    && labels & (1 << (first - b'A')) != 0
                    && (source.len() <= 2 || !source[1..].iter().all(u8::is_ascii_lowercase));
                label
                    || source[1..]
                        .iter()
                        .any(|&c| c.is_ascii_uppercase() && labels & (1 << (c - b'A')) != 0)
                    || disclaims_answer(word)
                    || option_review::qualified(word)
                    || binding::uncertain_result(word)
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
                            | "invalid"
                            | "error"
                            | "denied"
                            | "dismiss"
                            | "mistake"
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
