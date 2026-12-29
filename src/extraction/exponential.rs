use super::{
    after_lead, ambiguous, check_answer_history, declaration, disclaims_answer, domain_intro,
    may_introduce_record, pos, sentence_starts, without_connector,
};
use crate::{Domain, Fault};

fn positive_power(text: &str) -> Option<u32> {
    let exponent = text
        .trim()
        .strip_prefix('e')?
        .trim_start()
        .strip_prefix('^')?
        .trim();
    let digits = if let Some(group) = exponent.strip_prefix('{') {
        group.strip_suffix('}')?.trim()
    } else {
        exponent
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&n| n > 0)
}

// Recognize a one-letter assignment in a display line or a delimited math span.
fn subject(lhs: &str) -> Option<(char, Option<&'static str>)> {
    let lhs = lhs.trim_end();
    let name = lhs.chars().next_back().filter(char::is_ascii_alphabetic)?;
    let intro = lhs[..lhs.len() - name.len_utf8()].trim_end();
    if intro.is_empty() {
        return Some((name, None));
    }
    [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]
        .into_iter()
        .find(|(open, _)| intro.ends_with(open))
        .map(|(_, close)| (name, Some(close)))
}

fn right_hand_side<'a>(rhs: &'a str, close: Option<&str>) -> Option<&'a str> {
    match close {
        Some(mark) => rhs
            .split_once(mark)
            .map(|(expression, _)| expression.trim()),
        None => Some(rhs.trim()),
    }
}

// The same letter could have been bound locally, used at a pole, or subject
// to a restriction. In visible work allow it only on the entire right-hand
// side of a stated result, with exactly the same power as the submission.
fn repeats_unbound_result(prior: &str, answer: &str) -> bool {
    let Some(power) = positive_power(answer) else {
        return false;
    };
    let mut result_name = None;
    for line in prior.lines() {
        for (at, _) in line.match_indices('e') {
            let (before, rhs) = line.split_at(at);
            if before.ends_with(char::is_alphabetic) || rhs[1..].starts_with(char::is_alphabetic) {
                continue;
            }
            let Some((name, close)) = before.trim_end().strip_suffix('=').and_then(subject) else {
                return false;
            };
            if right_hand_side(rhs, close).and_then(positive_power) != Some(power)
                || result_name.is_some_and(|previous| previous != name)
            {
                return false;
            }
            result_name = Some(name);
        }
    }
    let Some(result_name) = result_name else {
        return false;
    };
    // A separate assignment to this result can assert a competing value. A
    // definition by the indicated limit/integral can introduce the calculation.
    prior.lines().all(|line| {
        line.match_indices('=').all(|(at, _)| {
            let Some((name, close)) = subject(&line[..at]) else {
                return true;
            };
            name != result_name
                || right_hand_side(&line[at + 1..], close).is_some_and(|rhs| {
                    positive_power(rhs) == Some(power)
                        || [r"\lim", r"\int"].iter().any(|op| {
                            rhs.strip_prefix(op)
                                .is_some_and(|tail| tail.trim_start().starts_with('_'))
                        })
                })
        })
    })
}

fn sequence_label(line: &str) -> Option<(char, usize)> {
    let title = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let target = after_lead(
        title.strip_suffix(" is")?,
        &[
            "the general term of the sequence",
            "the general term formula for",
            "the general term",
            "the formula for",
            "the general formula for",
            "the sequence",
            "the sum",
        ],
    )?;
    crate::parser::definition::sequence_name(super::approximation::inline_math(target)?)
}

pub(crate) fn sequence_heading(
    source: super::AnswerSource<'_>,
    answer: &str,
) -> Option<(char, usize)> {
    let input = source.input;
    let at = pos(input, answer);
    if !input[input.ceil_char_boundary(at.saturating_sub(160))..at].contains('_') {
        return None;
    }
    sequence_label(source.prefix(answer).trim_end().lines().next_back()?)
}

pub(crate) fn check_sequence(
    source: super::AnswerSource<'_>,
    answer: &str,
    name: char,
    domain: &Domain,
) -> Result<(), Fault> {
    let input = source.input;
    let prefix = source.prefix(answer);
    let lead = prefix.trim_end();
    if lead.is_empty() {
        return Ok(());
    }
    let at = pos(input, answer);
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let label = without_connector(line.trim())
        .trim_end_matches(':')
        .trim_end();
    let named = sequence_label(line);
    let direct = declaration(line, domain) == Some("")
        || [
            "the general term is",
            "the general term of the sequence is",
            "the general term formula is",
            "the general formula for the sequence is",
            "the sequence is",
        ]
        .iter()
        .any(|title| label.eq_ignore_ascii_case(title));
    let history = if let Some((subject, _)) = named {
        if subject != name {
            return Err(ambiguous("conflicting sequence labels").at(at));
        }
        prior
    } else if direct {
        prior
    } else if prefix[lead.len()..].contains('\n') && lead.ends_with('.') {
        lead
    } else {
        return Err(ambiguous("expected an unconditional sequence rule").at(at));
    };
    // A branch or a recurrence is not the complete formula. Do not
    // silently override an earlier indexed assignment, even in a display.
    if domain_intro::uses_conditional_language(history, |w| w == "n")
        || history
            .lines()
            .any(|row| row.contains("n is ") || row.contains("n must be "))
        || history.contains('_') && history.contains('=')
        || history.match_indices('n').any(|(i, _)| {
            !history[..i].ends_with(char::is_alphabetic) && {
                let suffix = history[i + 1..].trim_start();
                suffix.starts_with('=')
                    || suffix.starts_with("is ")
                    || suffix.starts_with("equals ")
            }
        })
        || history.split(|c: char| !c.is_alphabetic()).any(|word| {
            [
                "odd",
                "even",
                "piecewise",
                "except",
                "initial",
                "alternative",
                "example",
                "only",
            ]
            .iter()
            .any(|w| word.eq_ignore_ascii_case(w))
        })
    {
        return Err(ambiguous("restricted or competing sequence rule").at(at));
    }
    super::binding::check_structured_history(history, domain, at)
}

pub(crate) fn check_indexed_power(
    source: super::AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let input = source.input;
    let lead = source.prefix(answer).trim_end();
    if lead.is_empty() {
        return Ok(());
    }
    let at = pos(input, answer);
    let (prior, line) = lead.rsplit_once('\n').unwrap_or(("", lead));
    let title = without_connector(line.trim()).to_ascii_lowercase();
    let count = title
        .strip_suffix(" is")
        .and_then(|s| {
            s.strip_prefix("the number of ")
                .or_else(|| s.strip_prefix("the total number of "))
        })
        .is_some_and(|s| {
            !s.is_empty()
                && s.len() <= 120
                && s.bytes().all(|b| b.is_ascii_lowercase() || b == b' ')
                && !s.split_ascii_whitespace().any(|w| {
                    super::disclaims_answer(w)
                        || super::option_review::qualified(w)
                        || super::binding::uncertain_result(w)
                        || matches!(
                            w,
                            "is" | "are" | "only" | "part" | "under" | "for" | "provided"
                        )
                })
        });
    if !(count
        || declaration(line, domain) == Some("")
        || super::affine::affine_record(line) == Some(""))
    {
        return Err(ambiguous("expected an explicit unconditional expression in n").at(at));
    }
    // Do not promote a local assignment of n or a case of a sequence to an identity.
    if prior.match_indices('n').any(|(i, _)| {
        let suffix = prior[i + 1..].trim_start();
        !prior[..i].ends_with(char::is_alphabetic)
            && (suffix.starts_with('=')
                || suffix.starts_with("is ")
                || suffix.starts_with("equals "))
    }) || prior
        .lines()
        .any(|row| super::affine::affine_record(row).is_some())
    {
        return Err(ambiguous("competing result or restricted index").at(at));
    }
    super::binding::check_result_history(prior, domain, at)
}

pub(crate) fn check_exponential(
    source: super::AnswerSource<'_>,
    answer: &str,
    domain: &Domain,
) -> Result<(), Fault> {
    let input = source.input;
    let prefix = source.prefix(answer).trim_end();
    if prefix.is_empty() {
        return Ok(());
    }
    let (prior, line) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let at = pos(input, answer);
    check_answer_history(prior, domain, at)?;
    const LIMITS: &[&str] = &["the limit is", "the limit of the sequence is"];
    const INTEGRALS: &[&str] = &[
        "the integral is",
        "the definite integral is",
        "the value of the integral is",
        "the value of the definite integral is",
    ];
    let title = without_connector(line.trim());
    let marked = declaration(line, domain) == Some("");
    let limit = after_lead(title, LIMITS) == Some("");
    let integral = after_lead(title, INTEGRALS) == Some("");
    if prior.is_empty() && (marked || limit || integral) {
        return Ok(());
    }
    let limit_work = prior.contains(r"\lim_") || prior.contains(r"\lim _");
    let integral_work = prior.contains(r"\int_") || prior.contains(r"\int _");
    let has_subject = (limit_work && (limit || marked)) || (integral_work && (integral || marked));
    let lower = prior.to_ascii_lowercase();
    let qualified = lower.split(|c: char| !c.is_alphabetic()).any(|w| {
        disclaims_answer(w)
            || matches!(
                w,
                "part"
                    | "parts"
                    | "case"
                    | "cases"
                    | "hypothetical"
                    | "wrote"
                    | "said"
                    | "claimed"
                    | "quote"
                    | "suppose"
                    | "assume"
                    | "assuming"
                    | "approximate"
                    | "approximately"
                    | "instead"
                    | "quoted"
                    | "ignore"
                    | "discard"
                    | "unless"
                    | "otherwise"
                    | "eccentricity"
                    | "respectively"
            )
    }) || [
        "first limit",
        "second limit",
        "first integral",
        "second integral",
        "\x60\x60\x60",
        "~~~",
        "only if",
        "do not submit",
    ]
    .iter()
    .any(|m| lower.contains(m));
    let is_subject =
        |line| after_lead(line, LIMITS).is_some() || after_lead(line, INTEGRALS).is_some();
    let prior_answer = prior.lines().any(|line| {
        let line = line.trim();
        let heading = without_connector(line);
        ["(1)", "(2)", "(a)", "(b)"]
            .iter()
            .any(|start| line.starts_with(start))
            || is_subject(heading)
            || sentence_starts(line).any(|(_, tail)| is_subject(without_connector(tail)))
    });
    if has_subject
        && repeats_unbound_result(prior, answer)
        && !prior_answer
        && !qualified
        && may_introduce_record(prior, domain, true)
        && !domain_intro::uses_conditional_language(prior, |w| w == "e")
    {
        Ok(())
    } else {
        Err(ambiguous("expected a complete unconditional exponential value").at(at))
    }
}
